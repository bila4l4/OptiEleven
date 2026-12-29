//! What can be deleted without losing anything: what it is, where it is, how much there is, and deleting it.
//!
//! The person's own things are deleted by the window, which has no administrator rights. The ones of Windows, by the
//! administrator program, which looks for the folders by itself.

pub mod places;
pub mod remove;
pub mod walk;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::UpdateAgent::{
    ISystemInformation, IUpdateInstaller, SystemInformation, UpdateInstaller,
};
use windows::Win32::UI::Shell::{
    SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO,
    SHQueryRecycleBinW,
};
use windows::core::PCWSTR;

use crate::system::{Error, Result, why};
use places::{Place, Places};
use remove::Root;
use walk::{Unit, units};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Junk {
    Temp,
    WindowsTemp,
    Updates,
    /// The copies of updates that Windows keeps to share with other PCs.
    Delivery,
    /// What is written when a program or Windows fails.
    Dumps,
    Shaders,
    Browsers,
    /// Discord and Steam.
    Apps,
    Logs,
    Thumbnails,
    Bin,
}

/// Who deletes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Person,
    Windows,
}

const PREFIX: &str = "clean|";

impl Junk {
    pub const ALL: [Self; 11] = [
        Self::Temp,
        Self::WindowsTemp,
        Self::Updates,
        Self::Delivery,
        Self::Shaders,
        Self::Browsers,
        Self::Apps,
        Self::Thumbnails,
        Self::Dumps,
        Self::Logs,
        Self::Bin,
    ];

    pub fn id(self) -> String {
        let name = match self {
            Self::Temp => "temp",
            Self::WindowsTemp => "windows-temp",
            Self::Updates => "updates",
            Self::Delivery => "delivery",
            Self::Dumps => "dumps",
            Self::Shaders => "shaders",
            Self::Browsers => "browsers",
            Self::Apps => "apps",
            Self::Logs => "logs",
            Self::Thumbnails => "thumbnails",
            Self::Bin => "bin",
        };
        format!("{PREFIX}{name}")
    }

    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|junk| junk.id() == id)
    }

    /// Nobody misses it, so it starts chosen.
    pub fn is_usual(self) -> bool {
        matches!(self, Self::Temp | Self::WindowsTemp | Self::Updates | Self::Delivery)
    }

    /// What is from the last 24 hours stays: someone may be using it.
    pub fn keeps_recent(self) -> bool {
        matches!(self, Self::Temp | Self::WindowsTemp | Self::Updates | Self::Dumps)
    }

    pub fn is_of(self, side: Side) -> bool {
        match self {
            Self::Dumps => true,
            Self::WindowsTemp | Self::Updates | Self::Delivery | Self::Logs => {
                side == Side::Windows
            }
            _ => side == Side::Person,
        }
    }
}

/// How much would be deleted now. `None`: Windows does not let this account look. It changes nothing.
pub fn measure(junk: Junk, side: Side, places: &Places) -> Option<u64> {
    if junk == Junk::Bin {
        return in_bin();
    }
    let mut all = Some(0);
    for place in places.of(junk, side) {
        match found(junk, &place) {
            Ok(found) => all = all.map(|all| all + size(&found)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => all = None,
        }
    }
    all
}

/// Deletes it, and says how many bytes are gone each time that there are more. What is being used stays.
pub fn clean(junk: Junk, side: Side, places: &Places, gone: &mut dyn FnMut(u64)) -> Result<u64> {
    if junk == Junk::Bin {
        let before = in_bin().unwrap_or(0);
        empty_bin()?;
        let freed = before.saturating_sub(in_bin().unwrap_or(0));
        gone(freed);
        return Ok(freed);
    }
    let mut freed = 0;
    for place in places.of(junk, side) {
        let Ok(found) = found(junk, &place) else { continue };
        let Some(root) = Root::open(place.folder(), &places.never) else { continue };
        for unit in found {
            for (file, bytes) in &unit.files {
                if root.remove(file) {
                    freed += bytes;
                    gone(freed);
                }
            }
            // the deepest first, and only the ones that are left empty
            for folder in unit.folders.iter().rev() {
                root.remove(folder);
            }
        }
    }
    Ok(freed)
}

fn found(junk: Junk, place: &Place) -> std::io::Result<Vec<Unit>> {
    let limit = junk.keeps_recent().then(walk::a_day_ago);
    match place {
        Place::Folder(folder) => units(folder, limit, &|_| true),
        Place::Files { folder, starts, ends } => units(folder, limit, &|name| {
            let name = name.to_lowercase();
            name.starts_with(starts) && name.ends_with(ends)
        }),
    }
}

fn size(units: &[Unit]) -> u64 {
    units.iter().flat_map(|unit| &unit.files).map(|(_, bytes)| bytes).sum()
}

/// An update is being installed, or waits for a restart. No answer counts as yes: what is not deleted today can be deleted
/// tomorrow.
pub fn is_updating() -> bool {
    // SAFETY: plain COM calls.
    let asked = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let busy = || -> windows::core::Result<bool> {
            let system: ISystemInformation =
                CoCreateInstance(&SystemInformation, None, CLSCTX_INPROC_SERVER)?;
            let installer: IUpdateInstaller =
                CoCreateInstance(&UpdateInstaller, None, CLSCTX_INPROC_SERVER)?;
            Ok(system.RebootRequired()?.as_bool() || installer.IsBusy()?.as_bool())
        };
        busy()
    };
    asked.unwrap_or(true)
}

fn in_bin() -> Option<u64> {
    let size = size_of::<SHQUERYRBINFO>() as u32;
    let mut about = SHQUERYRBINFO { cbSize: size, ..Default::default() };
    // SAFETY: the place for the answer says its size, and no drive means all of them.
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut about) }.ok()?;
    u64::try_from(about.i64Size).ok()
}

fn empty_bin() -> Result<()> {
    if in_bin() == Some(0) {
        return Ok(());
    }
    let quiet = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    // SAFETY: no pointers: all the drives, without a window.
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), quiet) }
        .map_err(|e| Error { message: why(&e), code: Some(e.code().0) })
}

/// The folder of the updates that were downloaded, for the program that stops their services first.
pub fn downloads_of_windows(places: &Places) -> PathBuf {
    places.windows.join(r"SoftwareDistribution\Download")
}
