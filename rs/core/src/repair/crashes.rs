//! What failed in the last days, told in few rows: the worst first.

use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

use crate::check::events::{Event, blues, days};
use crate::check::state::events;

pub const DAYS: usize = 30;
const DAY: u64 = 24 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// With its code.
    Blue(u32),
    /// The parts said that something is wrong.
    Hardware,
    Disk,
    /// The driver of the graphics card stopped.
    Graphics,
    /// The PC went off, and nobody knows why.
    Power,
    /// With the finger on the button.
    Held,
    Memory,
    Program,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Fine,
    /// Only a program.
    Program,
    Warning,
    Bad,
}

impl Kind {
    pub fn level(self) -> Level {
        match self {
            Self::Blue(_) | Self::Hardware | Self::Disk => Level::Bad,
            Self::Graphics | Self::Power | Self::Held | Self::Memory => Level::Warning,
            Self::Program => Level::Program,
        }
    }

    fn order(self) -> usize {
        match self {
            Self::Blue(_) => 0,
            Self::Hardware => 1,
            Self::Disk => 2,
            Self::Graphics => 3,
            Self::Power => 4,
            Self::Held => 5,
            Self::Memory => 6,
            Self::Program => 7,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash {
    pub kind: Kind,
    /// Of a program, without `.exe`.
    pub name: String,
    /// The file where a program failed most of the times. `None`: it only stopped answering.
    pub module: Option<String>,
    pub count: u32,
    /// The minute of the last time, of Greenwich.
    pub last: u64,
}

impl Crash {
    /// `2026-12-29`, with the minutes that the clock of the PC is ahead of Greenwich.
    pub fn date(&self, ahead: i64) -> String {
        let (year, month, day) = date(here(self.last, ahead) / DAY);
        format!("{year:04}-{month:02}-{day:02}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub rows: Vec<Crash>,
    /// The worst of each day. The last one is today.
    pub days: Vec<Level>,
    pub ahead: i64,
}

/// The log of Windows, which everybody can read.
pub fn read() -> Option<Report> {
    // SAFETY: they only return a structure.
    let (now, here) = unsafe { (GetSystemTime(), GetLocalTime()) };
    let minute = |t: windows::Win32::Foundation::SYSTEMTIME| {
        let day = days(t.wYear.into(), t.wMonth.into(), t.wDay.into());
        day * DAY + u64::from(t.wHour) * 60 + u64::from(t.wMinute)
    };
    let (now, here) = (minute(now), minute(here));
    Some(report(&events()?, now, here.cast_signed() - now.cast_signed()))
}

fn here(minute: u64, ahead: i64) -> u64 {
    minute.saturating_add_signed(ahead)
}

pub fn report(events: &[Event], now: u64, ahead: i64) -> Report {
    let mut rows: Vec<Crash> = Vec::new();
    let mut levels = vec![Level::Fine; DAYS];
    let mut modules: Vec<(String, String)> = Vec::new();
    let today = here(now, ahead) / DAY;
    let mut add = |kind: Kind, name: String, minute: u64| {
        let ago = today.saturating_sub(here(minute, ahead) / DAY) as usize;
        if ago < DAYS {
            let level = &mut levels[DAYS - 1 - ago];
            *level = kind.level().max(*level);
        }
        match rows.iter_mut().find(|row| row.kind == kind && row.name.eq_ignore_ascii_case(&name)) {
            Some(row) => {
                row.count += 1;
                row.last = row.last.max(minute);
            }
            None => rows.push(Crash { kind, name, module: None, count: 1, last: minute }),
        }
    };
    for (minute, code) in blues(events) {
        add(Kind::Blue(code), String::new(), minute);
    }
    for event in events {
        let kind = match (event.provider.as_str(), event.id) {
            ("Microsoft-Windows-Kernel-Power", 41) if event.number("BugcheckCode") == 0 => {
                if event.number("PowerButtonTimestamp") == 0 { Kind::Power } else { Kind::Held }
            }
            ("disk", 7 | 52) => Kind::Disk,
            ("Display", 4101) | ("nvlddmkm", 153) => Kind::Graphics,
            ("Microsoft-Windows-WHEA-Logger", _) => Kind::Hardware,
            ("Microsoft-Windows-Resource-Exhaustion-Detector", 2004) => Kind::Memory,
            ("Application Error", 1000) | ("Application Hang", 1002) => Kind::Program,
            _ => continue,
        };
        let mut name = String::new();
        if kind == Kind::Program {
            let file = event.first();
            if file.is_empty() {
                continue;
            }
            let end = file.len().saturating_sub(4);
            let is_exe = file.get(end..).is_some_and(|end| end.eq_ignore_ascii_case(".exe"));
            name = if is_exe { &file[..end] } else { file }.to_string();
            if event.id == 1000 {
                modules.push((name.to_lowercase(), event.piece(3).to_string()));
            }
        }
        add(kind, name, event.minute);
    }
    for row in rows.iter_mut().filter(|row| row.kind == Kind::Program) {
        let own = modules.iter().filter(|(name, _)| *name == row.name.to_lowercase());
        let own: Vec<&String> = own.map(|(_, module)| module).collect();
        let times = |module: &&String| own.iter().filter(|other| *other == module).count();
        row.module = own.iter().max_by_key(|module| times(module)).map(ToString::to_string);
    }
    rows.sort_by(|a, b| {
        let own = |row: &Crash| (row.kind.order(), u32::MAX - row.count, u64::MAX - row.last);
        own(a).cmp(&own(b))
    });
    Report { rows, days: levels, ahead }
}

/// Of the days since 1970.
fn date(days: u64) -> (u64, u64, u64) {
    // the year starts in March, so that the odd day is the last one
    let days = days + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 { (month + 3, 0) } else { (month - 9, 1) };
    (year + era * 400 + next, month, day)
}

/// To whom the file where a program failed belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    /// The driver of the graphics card.
    Graphics,
    /// A window over the game, like the one of Steam or Discord.
    Overlay,
    /// Everything goes through these: they say nothing.
    Windows,
    Other,
}

pub fn module(file: &str) -> Module {
    let file = file.to_lowercase();
    let begins = |all: &[&str]| all.iter().any(|one| file.starts_with(one));
    if begins(&[
        "nvwgf2",
        "nvoglv",
        "nvgpucomp",
        "nvd3dum",
        "nvldumd",
        "nvcuda",
        "atidx",
        "atiumd",
        "atio6a",
        "amdxc",
        "amdxx",
        "amdvlk",
        "amdkmdag",
        "igd1",
        "igdumd",
        "igxelp",
        "igc64",
    ]) {
        Module::Graphics
    } else if begins(&[
        "rtsshooks",
        "discordhook",
        "gameoverlayrenderer",
        "eosovh",
        "overlay",
        "graphics-hook",
    ]) {
        Module::Overlay
    } else if matches!(file.as_str(), "unknown" | "ntdll.dll" | "kernelbase.dll" | "ucrtbase.dll") {
        Module::Windows
    } else {
        Module::Other
    }
}
