//! What the icon next to the clock does, without the icon.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    FOLDERID_Startup, IShellLinkW, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    SHQueryUserNotificationState, ShellLink,
};
use windows::core::{HSTRING, Interface};

use crate::check::facts::From;
use crate::check::fixes::is_on;
use crate::folders::known;

use crate::system::{Error, Result, System, why};

/// Where the meter is in the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Self; 4] = [Self::TopLeft, Self::TopRight, Self::BottomLeft, Self::BottomRight];

    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Arriba a la izquierda",
            Self::TopRight => "Arriba a la derecha",
            Self::BottomLeft => "Abajo a la izquierda",
            Self::BottomRight => "Abajo a la derecha",
        }
    }
}

/// The part of the preferences that the icon needs.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Wants {
    pub language: Option<String>,
    /// To free memory by itself when there is little.
    pub low_memory: bool,
    /// Ctrl + Alt + B opens the small window.
    pub keys: bool,
    /// The floating bar.
    pub bar: bool,
    /// The one over the games, and where.
    pub meter: bool,
    /// With the images of each second.
    pub meter_fps: bool,
    pub meter_corner: Corner,
    /// To note the windows that open by themselves, and close the ones that the person chose.
    pub popups: bool,
    /// To say when another app opens the web pages, the PDF files...
    pub defaults: bool,
}

/// The same as the window: all off, and the meter with the images.
impl Default for Wants {
    fn default() -> Self {
        Self {
            language: None,
            low_memory: false,
            keys: false,
            bar: false,
            meter: false,
            meter_fps: true,
            meter_corner: Corner::default(),
            popups: false,
            defaults: false,
        }
    }
}

impl Wants {
    /// `folder`: the one of the preferences of the person.
    pub fn load(folder: &Path) -> Self {
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).ok();
        if let Some(wants) = read("settings.json").and_then(|text| serde_json::from_str(&text).ok())
        {
            return wants;
        }
        let language = read("lang.txt");
        let language = language.map(|text| text.trim_start_matches('\u{feff}').trim().to_string());
        Self {
            language,
            low_memory: of_2_9(folder, "auto.txt"),
            keys: of_2_9(folder, "keys.txt"),
            ..Self::default()
        }
    }
}

/// 2.9 said yes with an empty file, beside the folder of the preferences.
pub fn of_2_9(folder: &Path, name: &str) -> bool {
    folder.parent().is_some_and(|folder| folder.join(name).is_file())
}

/// Whether something can be done without being in the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Free,
    /// A game, a video or a presentation has it whole.
    Busy,
}

impl Screen {
    pub fn now() -> Self {
        // SAFETY: no arguments.
        match unsafe { SHQueryUserNotificationState() } {
            Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) => Self::Busy,
            _ => Self::Free,
        }
    }
}

/// Looks at the memory from time to time.
#[derive(Debug, Default)]
pub struct Watch {
    was_low: bool,
    freed: Option<Duration>,
}

impl Watch {
    /// `used`: from 0 to 1. `now`: since the icon is there. It is due when there is little twice in a row, and not again until
    /// half an hour later.
    pub fn is_due(&mut self, used: f64, screen: Screen, now: Duration) -> bool {
        const LOW: f64 = 0.85;
        const REST: Duration = Duration::from_secs(30 * 60);
        let is_low = used >= LOW;
        let was_low = std::mem::replace(&mut self.was_low, is_low);
        let rested = self.freed.is_none_or(|freed| now.saturating_sub(freed) >= REST);
        let is_due = is_low && was_low && rested && screen == Screen::Free;
        if is_due {
            self.freed = Some(now);
        }
        is_due
    }
}

/// The name that it has since 2.3: an update changes where it goes, and there are never two.
pub const LINK: &str = "OptiEleven Boost.lnk";

/// What opens with Windows for this person.
pub fn startup_folder() -> Result<std::path::PathBuf> {
    known(&FOLDERID_Startup)
}

/// It opens with Windows, and nobody turned it off in the Task Manager.
pub fn starts(sys: &dyn System, folder: &Path) -> bool {
    folder.join(LINK).is_file() && is_on(sys, From::UserFolder, LINK)
}

pub fn set_start(sys: &mut dyn System, folder: &Path, program: &Path, on: bool) -> Result<()> {
    let link = folder.join(LINK);
    if on {
        if !program.is_file() {
            return Err(Error::new("Falta un archivo de OptiEleven."));
        }
        save_link(&link, program, "OptiEleven Boost", None)
            .map_err(|e| Error { message: why(&e), code: Some(e.code().0) })?;
        let approved = From::UserFolder.approved();
        return if is_on(sys, From::UserFolder, LINK) {
            Ok(())
        } else {
            sys.delete_reg(&approved, LINK)
        };
    }
    match std::fs::remove_file(&link) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(Error { message: e.to_string(), code: e.raw_os_error() })
        }
        _ => Ok(()),
    }
}

/// What the package of the Microsoft Store has instead of the link, which only the package would see. Its manifest names it.
const TASK: &str = "OptiElevenIcon";

/// It opens with Windows, in the package of the Store.
pub fn task_starts() -> bool {
    let look = || StartupTask::GetAsync(&TASK.into())?.join()?.State();
    look().is_ok_and(|now| {
        now == StartupTaskState::Enabled || now == StartupTaskState::EnabledByPolicy
    })
}

/// Windows keeps it off if the person turned it off in the Task Manager.
pub fn set_task(on: bool) -> Result<()> {
    let change = || {
        let task = StartupTask::GetAsync(&TASK.into())?.join()?;
        if on { task.RequestEnableAsync()?.join().map(|_| ()) } else { task.Disable() }
    };
    change().map_err(|e| Error { message: why(&e), code: Some(e.code().0) })
}

/// A shortcut to that program. `id`: the one of its button in the taskbar.
pub(crate) fn save_link(
    link: &Path,
    program: &Path,
    says: &str,
    id: Option<&str>,
) -> windows::core::Result<()> {
    // SAFETY: the texts live through their calls.
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if ready != RPC_E_CHANGED_MODE {
            ready.ok()?;
        }
        let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shortcut.SetPath(&HSTRING::from(program))?;
        shortcut.SetDescription(&HSTRING::from(says))?;
        if let Some(id) = id {
            let more: IPropertyStore = shortcut.cast()?;
            more.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(id))?;
            more.Commit()?;
        }
        shortcut.cast::<IPersistFile>()?.Save(&HSTRING::from(link), true)
    }
}
