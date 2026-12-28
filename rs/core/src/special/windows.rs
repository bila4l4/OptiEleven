//! The right-click menu and games in a window.

use serde_json::{Value, json};

use super::saved;
use crate::engine::{Change, Special};
use crate::store::Backup;
use crate::system::{Kind, Result, System};

/// The whole right-click menu, as in Windows 10: an empty path for the new one.
pub struct OldMenu;

const MENU: &str = r"HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";

fn menu_server() -> String {
    format!(r"{MENU}\InprocServer32")
}

impl Special for OldMenu {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(sys.reg(&menu_server(), "")?.value == ""))
    }

    fn apply(&self, sys: &mut dyn System, _: &mut Value) -> Result<()> {
        sys.set_reg(&menu_server(), "", &"".into(), Kind::String)
    }

    fn undo(&self, sys: &mut dyn System, _: Option<&Backup>) -> Result<()> {
        sys.delete_key(MENU)
    }

    fn changes(&self, sys: &dyn System, _: Option<&Backup>, undo: bool) -> Vec<Change> {
        let text = |on: bool| if on { "'' (REG_SZ)" } else { "(no existe)" }.to_string();
        let now = sys.reg(&menu_server(), "").is_ok_and(|now| now.exists);
        vec![Change {
            what: r"HKCU\Software\Classes\CLSID\{86ca1aa0...}\InprocServer32".into(),
            before: text(now),
            after: text(!undo),
        }]
    }
}

/// "Optimizations for windowed games", from support.microsoft.com. It is one key of a `Key=Value;` list where Windows
/// keeps its graphics options; the others (Auto HDR, variable refresh rate) stay as they are.
pub struct WindowedGames;

const LIST: (&str, &str) =
    (r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings");
const OPTION: &str = "SwapEffectUpgradeEnable";

/// The options of the list, without the empty ones.
fn options(sys: &dyn System) -> Result<Vec<String>> {
    let list = sys.reg(LIST.0, LIST.1)?.value;
    let parts = list.as_str().unwrap_or_default().split(';').map(str::trim);
    Ok(parts.filter(|part| !part.is_empty()).map(String::from).collect())
}

fn value_of(part: &str) -> Option<&str> {
    let (name, value) = part.split_once('=')?;
    name.trim().eq_ignore_ascii_case(OPTION).then_some(value)
}

fn option(sys: &dyn System) -> Result<Option<String>> {
    Ok(options(sys)?.iter().find_map(|part| value_of(part)).map(String::from))
}

fn set_option(sys: &mut dyn System, value: Option<&str>) -> Result<()> {
    let mut parts = options(sys)?;
    parts.retain(|part| value_of(part).is_none());
    parts.extend(value.map(|value| format!("{OPTION}={value}")));
    if parts.is_empty() {
        return sys.delete_reg(LIST.0, LIST.1);
    }
    sys.set_reg(LIST.0, LIST.1, &format!("{};", parts.join(";")).into(), Kind::String)
}

impl Special for WindowedGames {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(option(sys)?.as_deref() == Some("1")))
    }

    fn backup(&self, sys: &dyn System) -> Result<Value> {
        Ok(json!({ "Prev": option(sys)? }))
    }

    fn apply(&self, sys: &mut dyn System, _: &mut Value) -> Result<()> {
        set_option(sys, Some("1"))
    }

    fn undo(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()> {
        set_option(sys, saved(backup, "Prev"))
    }

    fn changes(&self, sys: &dyn System, backup: Option<&Backup>, undo: bool) -> Vec<Change> {
        let text = |value: Option<&str>| value.unwrap_or("(no existe)").to_string();
        let now = option(sys).ok().flatten();
        vec![Change {
            what: format!(r"HKCU\{}\{}: {OPTION}", &LIST.0[6..], LIST.1),
            before: text(now.as_deref()),
            after: text(if undo { saved(backup, "Prev") } else { Some("1") }),
        }]
    }
}
