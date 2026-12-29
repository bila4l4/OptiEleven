//! Files that are not what they look like. It does not say that they are a virus: that is for the antivirus.

use std::path::{Path, PathBuf};

use super::facts::OddWhy;
use crate::files::name::{self, Trick};

pub struct Folders {
    pub windows: PathBuf,
    /// Where files are only passing by: downloads and temporary ones.
    pub passing: Vec<PathBuf>,
}

impl Folders {
    pub fn is_passing(&self, path: &Path) -> bool {
        self.passing.iter().any(|folder| is_in(path, folder))
    }
}

/// Windows has only one of each, in its own folder.
const OF_WINDOWS: [&str; 14] = [
    "svchost.exe",
    "lsass.exe",
    "csrss.exe",
    "winlogon.exe",
    "services.exe",
    "smss.exe",
    "wininit.exe",
    "dllhost.exe",
    "taskhostw.exe",
    "spoolsv.exe",
    "explorer.exe",
    "runtimebroker.exe",
    "dwm.exe",
    "sihost.exe",
];

fn is_in(path: &Path, folder: &Path) -> bool {
    let lower = |path: &Path| path.to_string_lossy().to_lowercase();
    lower(path).strip_prefix(&lower(folder)).is_some_and(|rest| rest.starts_with('\\'))
}

/// Of a program that is open. The signature is only looked at when it matters.
pub fn running(
    path: &Path,
    folders: &Folders,
    is_signed: &dyn Fn(&Path) -> bool,
) -> Option<OddWhy> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let why = if OF_WINDOWS.contains(&name.as_str()) && !is_in(path, &folders.windows) {
        OddWhy::Impostor
    } else if folders.is_passing(path) {
        OddWhy::Runs
    } else {
        return None;
    };
    (!is_signed(path)).then_some(why)
}

/// By its name only.
pub fn hides(file: &str) -> bool {
    matches!(name::trick(file, &[], false), Some(Trick::Double | Trick::Turned | Trick::Spaces))
}
