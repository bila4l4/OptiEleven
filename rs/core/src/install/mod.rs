//! Installing OptiEleven, bringing it up to date and taking it out. The names and the places are the ones of 2.9, because its
//! updater puts 3.0 there: `design/2026-12-29-install-and-update.md`.

pub mod folders;
pub mod place;
pub mod release;
pub mod removal;
pub mod running;
pub mod task;
mod unpack;
pub mod update;
mod version;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_ProgramFiles};

use crate::folders::known;
use crate::system::Result;

pub use unpack::unpack;
pub use version::Version;

/// Where the installer puts it. Asked to Windows: a variable can be changed by the person.
pub fn installed_app() -> Result<PathBuf> {
    Ok(known(&FOLDERID_ProgramFiles)?.join(r"OptiEleven\app"))
}

pub fn is_installed(app: &Path) -> bool {
    installed_app().is_ok_and(|own| own.as_os_str().eq_ignore_ascii_case(app))
}

/// Where it goes for who has no administrator.
pub fn user_copy() -> Result<PathBuf> {
    Ok(known(&FOLDERID_LocalAppData)?.join(r"OptiEleven\app"))
}

/// With what the installer ends. The same numbers as in 2.9, and one more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ended {
    Done = 0,
    Failed = 1,
    /// OptiEleven is open and does not close.
    Open = 2,
    /// Another installer is open.
    Second = 3,
    /// The person said no when Windows asked.
    Refused = 4,
    /// There is a newer version.
    Newer = 5,
}

impl Ended {
    pub fn of(done: &Result<()>) -> Self {
        match done {
            Ok(()) => Self::Done,
            Err(e) if e.message == folders::IN_USE => Self::Open,
            Err(e) if e.message == update::NEWER => Self::Newer,
            Err(_) => Self::Failed,
        }
    }

    pub fn from(code: Option<u32>) -> Self {
        let all = [Self::Done, Self::Failed, Self::Open, Self::Second, Self::Refused, Self::Newer];
        let known = all.into_iter().find(|one| Some(*one as u32) == code);
        known.unwrap_or(Self::Failed)
    }

    /// In Spanish. Nothing, when all is well.
    pub fn why(self) -> &'static str {
        match self {
            Self::Done => "",
            Self::Failed => "No se pudo instalar. Reinicia el PC y prueba otra vez.",
            Self::Open => folders::IN_USE,
            Self::Second => "El instalador ya está abierto.",
            Self::Refused => "Windows no dio permiso.",
            Self::Newer => update::NEWER,
        }
    }
}

/// The folder of the app and the ones beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    pub app: PathBuf,
    /// Where all of them are.
    pub home: PathBuf,
    /// The new version, checked, that waits to go in.
    pub next: PathBuf,
    /// The version of before, until the new one has opened.
    pub previous: PathBuf,
    /// One that did not open.
    pub failed: PathBuf,
}

impl Paths {
    pub fn of(app: &Path) -> Option<Self> {
        // without the bar of the end
        let app: PathBuf = app.components().collect();
        let home = app.parent()?.to_path_buf();
        let name = app.file_name()?.to_string_lossy().into_owned();
        let beside = |end: &str| home.join(format!("{name}.{end}"));
        Some(Self {
            next: beside("next"),
            previous: beside("prev"),
            failed: beside("failed"),
            app,
            home,
        })
    }

    /// Half unpacked.
    fn part(&self) -> PathBuf {
        self.next.with_extension("next.part")
    }

    /// It is there while the new version has not opened its window.
    pub fn trial(&self) -> PathBuf {
        self.app.join(".update-trial")
    }

    /// The version that did not open: it is not downloaded again.
    pub fn skip(&self) -> PathBuf {
        self.app.join(".update-skip")
    }
}

/// `update.json`: whether it looks for new versions, and when it did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Checks {
    pub enabled: bool,
    #[serde(rename = "LastCheck")]
    pub last: String,
}

impl Default for Checks {
    fn default() -> Self {
        Self { enabled: true, last: String::new() }
    }
}

impl Checks {
    const FILE: &str = "update.json";
    const HOUR: u64 = 3600;
    const DAY: u64 = 24 * Self::HOUR;

    /// `folder`: the one of OptiEleven in the profile of the person.
    pub fn load(folder: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(folder.join(Self::FILE)) else {
            return Self::default();
        };
        // a damaged one may have said no
        serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .unwrap_or(Self { enabled: false, last: String::new() })
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        std::fs::write(folder.join(Self::FILE), serde_json::to_string_pretty(self)?)
    }

    /// `now`: seconds since 1970. Once a day, or when the clock went back.
    pub fn is_due(&self, now: u64) -> bool {
        let Some(last) = seconds(&self.last) else { return true };
        now >= last + Self::DAY || now + Self::HOUR < last
    }

    pub fn done(&mut self, now: u64) {
        self.last = text(now);
    }

    /// Not again until an hour later.
    pub fn failed(&mut self, now: u64) {
        self.last = text((now + Self::HOUR).saturating_sub(Self::DAY));
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// `2026-12-29T12:00:00…` in universal time. What comes after the seconds does not matter.
fn seconds(text: &str) -> Option<u64> {
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<u64>().ok();
    let marks = text.get(4..5)? == "-" && text.get(7..8)? == "-" && text.get(10..11)? == "T";
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    if !marks || year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // the year starts in March, so that the 29th of February is the last day
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    let hours = number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?;
    Some((days - 719_468) * 86_400 + hours)
}

fn text(seconds: u64) -> String {
    let (days, left) = (seconds / 86_400 + 719_468, seconds % 86_400);
    let era = days / 146_097;
    let day = days % 146_097;
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (year, month) = (year + era * 400 + u64::from(month >= 10), (month + 2) % 12 + 1);
    let (hour, minute, second) = (left / 3600, left / 60 % 60, left % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}
