//! What Windows lets choose for one game. The graphics card and the full screen are of the person and need no
//! administrator; the priority is of the PC, so the administrator program makes it, as one more tweak.

use std::path::Path;

use serde_json::Value;

use crate::catalog::{Actions, RegAction, Risk, Text, Tweak};
use crate::system::{Kind, Result, System};

const GPU: &str = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
const LAYERS: &str = r"HKCU:\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
const IFEO: &str =
    r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
const PREFERENCE: &str = "GpuPreference=";
const FLAG: &str = "DISABLEDXMAXIMIZEDWINDOWEDMODE";
/// How the id of the priority of a program starts.
pub const PRIORITY: &str = "game-priority|";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Setting {
    /// The powerful card, in a PC with two.
    Gpu,
    /// Without the optimizations of full screen.
    Screen,
    Priority,
}

/// How each one is now. `None`: it could not be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OfGame {
    pub gpu: Option<bool>,
    pub screen: Option<bool>,
    pub priority: Option<bool>,
}

fn is_preference(part: &str) -> bool {
    part.strip_prefix(PREFERENCE)
        .is_some_and(|rest| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
}

/// The new value for the card. `None`: it is deleted. Off puts back what the person had chosen in Windows.
pub fn gpu_value(now: &str, on: bool, before: Option<&str>) -> Option<String> {
    let rest: String = now
        .split_inclusive(';')
        .filter(|part| !is_preference(part.trim_end_matches(';')))
        .collect();
    let before = before.filter(|before| ["GpuPreference=0;", "GpuPreference=1;"].contains(before));
    let first = if on { "GpuPreference=2;" } else { before.unwrap_or_default() };
    Some(format!("{first}{rest}")).filter(|value| !value.is_empty())
}

/// What the person had chosen, and an empty text for nothing: an older choice must not come back later.
/// `None`: it is already the powerful one, so this says nothing of the person.
pub fn gpu_before(now: &str) -> Option<String> {
    let Some(part) = now.split(';').find(|part| is_preference(part)) else {
        return Some(String::new());
    };
    (part != "GpuPreference=2").then(|| format!("{part};"))
}

/// The new value for the full screen. `None`: it is deleted.
pub fn screen_value(now: &str, on: bool) -> Option<String> {
    let mut flags: Vec<&str> =
        now.split_whitespace().filter(|flag| *flag != "~" && *flag != FLAG).collect();
    if on {
        flags.push(FLAG);
    }
    (!flags.is_empty()).then(|| format!("~ {}", flags.join(" ")))
}

pub fn read(sys: &dyn System, exe: &Path) -> OfGame {
    let exe = exe.to_string_lossy();
    let text =
        |key: &str| Some(sys.reg(key, &exe).ok()?.value.as_str().unwrap_or_default().to_string());
    let program = exe.rsplit('\\').next().unwrap_or_default();
    let priority = priority(program).and_then(|t| {
        let action = &t.actions.reg[0];
        Some(sys.reg(&action.path, &action.name).ok()?.value == action.value)
    });
    OfGame {
        gpu: text(GPU).map(|value| value.split(';').any(|part| part == "GpuPreference=2")),
        screen: text(LAYERS).map(|value| value.split_whitespace().any(|flag| flag == FLAG)),
        priority,
    }
}

/// The card or the full screen. Gives what the person had before, to keep it for when it is turned off.
pub fn set(
    sys: &mut dyn System,
    exe: &Path,
    setting: Setting,
    on: bool,
    before: Option<&str>,
) -> Result<Option<String>> {
    let exe = exe.to_string_lossy();
    let key = if setting == Setting::Gpu { GPU } else { LAYERS };
    let now = sys.reg(key, &exe)?.value.as_str().unwrap_or_default().to_string();
    let (value, had) = match setting {
        Setting::Gpu => (gpu_value(&now, on, before), gpu_before(&now)),
        _ => (screen_value(&now, on), None),
    };
    match value {
        Some(value) => sys.set_reg(key, &exe, &value.into(), Kind::String)?,
        None => sys.delete_reg(key, &exe)?,
    }
    Ok(had.filter(|_| on))
}

/// A bare name, like `game.exe`: it is going to be the name of a key of the registry of the whole PC.
fn is_program(name: &str) -> bool {
    let stem = name.len().checked_sub(4).and_then(|end| Some((name.get(..end)?, name.get(end..)?)));
    stem.is_some_and(|(stem, ending)| {
        ending.eq_ignore_ascii_case(".exe")
            && !stem.is_empty()
            && name.len() <= 200
            && !stem.starts_with(['.', ' '])
            && !name.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
    })
}

/// The high priority of a program, as a tweak: with its undo copy and its line in the history.
pub fn priority(program: &str) -> Option<Tweak> {
    if !is_program(program) {
        return None;
    }
    let program = program.to_lowercase();
    let text = |text: String| Text([("es".to_string(), text)].into());
    Some(Tweak {
        id: format!("{PRIORITY}{program}"),
        category: "Juegos".into(),
        order: 0,
        risk: Risk::Safe,
        name: text(format!("Prioridad alta: {program}")),
        summary: Text::default(),
        details: None,
        keywords: Vec::new(),
        presets: Vec::new(),
        reboot: false,
        reversible: true,
        retired: false,
        retired_why: None,
        per_user: false,
        actions: Actions {
            reg: vec![RegAction {
                path: format!(r"{IFEO}\{program}\PerfOptions"),
                name: "CpuPriorityClass".into(),
                value: Value::from(3),
                kind: Kind::DWord,
                default: None,
            }],
            ..Actions::default()
        },
        undo_only: Actions::default(),
        special: None,
    })
}

/// Windows has a program with this name, and a change for it would be for the whole PC.
pub fn is_of_windows(program: &str, windows: &Path) -> bool {
    ["", "System32", "SysWOW64"].iter().any(|folder| windows.join(folder).join(program).exists())
}
