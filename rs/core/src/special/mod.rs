//! The tweaks that need code, by the name of the script that 2.9 has for them.

mod apps;
mod devices;
mod power;
pub use power::BEST_PERFORMANCE;
mod windows;

use crate::engine::Special;
use crate::store::Backup;
use crate::system::{Error, Result};

/// The special part of the `.tweak.json` with this `script`.
pub fn special(file: &str) -> Option<Box<dyn Special>> {
    Some(match file.strip_suffix(".tweak.ps1")? {
        "lat-pcie" => Box::new(power::PCIE),
        "lat-usb" => Box::new(power::USB),
        "lat-cores" => Box::new(power::CORES),
        "perf-powermode" => Box::new(power::Mode),
        "perf-ultimate" => Box::new(power::Ultimate),
        "perf-hibernate" => Box::new(power::Hibernation),
        "lat-memcomp" => Box::new(devices::MemoryCompression),
        "lat-nagle" => Box::new(devices::NAGLE),
        "lat-msi" => Box::new(devices::MSI),
        "app-debloat" => Box::new(apps::DEBLOAT),
        "app-phonelink" => Box::new(apps::PHONE),
        "app-xbox" => Box::new(apps::XBOX),
        "app-onedrive" => Box::new(apps::OneDrive),
        "app-capabilities" => Box::new(apps::Components),
        "app-edge" => Box::new(apps::Edge),
        "ui-context" => Box::new(windows::OldMenu),
        "game-windowed" => Box::new(windows::WindowedGames),
        _ => return None,
    })
}

/// Text that `backup` or an older version left in the copy.
fn saved<'a>(backup: Option<&'a Backup>, name: &str) -> Option<&'a str> {
    backup?.custom.get(name)?.as_str().filter(|text| !text.is_empty())
}

/// The engine does not apply retired tweaks, so this is never reached.
fn only_undo<T>() -> Result<T> {
    Err(Error::new("Este ajuste está retirado: solo se puede deshacer."))
}
