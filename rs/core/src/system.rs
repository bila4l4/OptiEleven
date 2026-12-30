//! The door to Windows. The engine only goes through here, so tests can use a fake one.

use std::net::IpAddr;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::check::rules::DefenderJob;
use crate::clean::Junk;
use crate::fps::Drawn;
use crate::fps::live::Rate;
use crate::fps::record::Stage;
use crate::network::Adapter;
use crate::repair::{Ending, Going, Repair};

/// The kinds of registry values, with the names that .NET gives them: the undo copies have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    DWord,
    QWord,
    String,
    ExpandString,
    MultiString,
    Binary,
    /// Bytes without a kind. No tweak writes it, but it can be there before.
    None,
}

/// What went wrong, in Spanish, ready to be translated and shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    /// The Windows code, when there is one.
    pub code: Option<i32>,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), code: None }
    }

    /// This account may not see it, or change it.
    pub fn is_denied(&self) -> bool {
        self.code == Some(5)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// What Windows says about its error. For some, like the ones of WMI, it has no words.
pub fn why(e: &windows::core::Error) -> String {
    let message = e.message();
    if message.trim().is_empty() {
        format!("error {:#010X}", e.code().0).replace("0X", "0x")
    } else {
        message
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Error,
}

/// A registry value as it is now, or as an undo copy keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RegState {
    pub path: String,
    pub name: String,
    pub exists: bool,
    pub value: Value,
    pub kind: Option<Kind>,
}

/// `start`: 2 automatic, 3 manual, 4 disabled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ServiceState {
    pub name: String,
    pub start: i32,
    pub delayed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TaskState {
    pub task: String,
    pub enabled: bool,
}

/// Paths are written as in PowerShell (`HKLM:\...`, `HKCU:\...`), because the undo copies have them so.
/// Not being allowed to read something is an error, never "it does not exist".
pub trait System {
    fn reg(&self, path: &str, name: &str) -> Result<RegState>;
    /// Makes the key if it is missing.
    fn set_reg(&mut self, path: &str, name: &str, value: &Value, kind: Kind) -> Result<()>;
    /// A value that is not there is fine.
    fn delete_reg(&mut self, path: &str, name: &str) -> Result<()>;
    fn service(&self, name: &str) -> Result<Option<ServiceState>>;
    /// Also stops it (disabled) or starts it (automatic), as far as Windows lets.
    fn set_service(&mut self, name: &str, start: i32, delayed: bool) -> Result<()>;
    fn is_running(&self, name: &str) -> bool;
    /// The services that are running and stop with it.
    fn needing(&self, name: &str) -> Vec<String>;
    /// Starts it or stops it for now. How it starts with Windows does not change.
    fn run_service(&mut self, name: &str, on: bool) -> Result<()>;
    fn task(&self, path: &str) -> Result<Option<TaskState>>;
    fn set_task(&mut self, path: &str, enabled: bool) -> Result<()>;
    fn log(&mut self, level: Level, text: &str);

    /// Deletes a key with everything below it. One that is not there is fine.
    fn delete_key(&mut self, path: &str) -> Result<()>;

    /// The plan in use. Plans, groups and settings go by their GUID, as `powercfg` writes it.
    fn power_plan(&self) -> Result<String>;
    fn has_power_plan(&self, plan: &str) -> bool;
    fn set_power_plan(&mut self, plan: &str) -> Result<()>;
    fn delete_power_plan(&mut self, plan: &str) -> Result<()>;
    /// The value while plugged in. None: this PC does not have that setting.
    fn power_setting(&self, plan: &str, group: &str, setting: &str) -> Result<Option<u32>>;
    fn set_power_setting(
        &mut self,
        plan: &str,
        group: &str,
        setting: &str,
        value: u32,
    ) -> Result<()>;
    /// "Power mode" in Settings, which goes on top of the plan.
    fn power_mode(&self) -> Result<String>;
    fn set_power_mode(&mut self, mode: &str) -> Result<()>;
    fn set_hibernation(&mut self, on: bool) -> Result<()>;
    fn set_memory_compression(&mut self, on: bool) -> Result<()>;

    /// The names of the Store apps of the person who uses the PC. Those that are part of Windows are left out:
    /// it does not let anyone remove them.
    fn apps(&self) -> Result<Vec<String>>;
    /// Removes them for every account, also for the new ones. Returns why, for each one that stays.
    fn remove_apps(&mut self, names: &[&str]) -> Result<Vec<Error>>;
    fn has_onedrive(&self) -> bool;
    /// Why it cannot be removed now, if it can't.
    fn onedrive_block(&self) -> Option<String>;
    fn remove_onedrive(&mut self) -> Result<()>;

    /// It can take a minute.
    fn restore_point(&mut self) -> Result<()>;
    /// The scan takes some minutes.
    fn defender(&mut self, job: DefenderJob) -> Result<()>;
    /// Deletes what is of Windows. Says how many bytes are gone while it works, and at the end.
    fn clean(&mut self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<u64>;
    fn repair(&mut self, repair: Repair, going: &mut dyn FnMut(Going)) -> Result<Ending>;
    /// The ones that go to the Internet.
    fn adapters(&self) -> Vec<Adapter>;
    /// Without servers, the router says which.
    fn set_dns(&mut self, guid: &str, servers: &[IpAddr]) -> Result<()>;
    /// What each program draws during a minute. Empty if nothing did, or if it was stopped.
    fn measure(
        &mut self,
        stop: &AtomicBool,
        left: &mut dyn FnMut(Stage, u32),
    ) -> Result<Vec<Drawn>>;
    /// The images of each second, until it is stopped.
    fn live(&mut self, stop: &AtomicBool, say: &mut dyn FnMut(Vec<Rate>)) -> Result<()>;
}

/// The bytes that Windows keeps for this value.
pub fn encode(value: &Value, kind: Kind) -> Result<Vec<u8>> {
    let bad = || Error::new(format!("valor no válido para {kind:?}: {value}"));
    let number = || value.as_i64().or_else(|| value.as_str()?.parse().ok()).ok_or_else(bad);
    Ok(match kind {
        Kind::DWord => {
            let n = number()?;
            let n = i32::try_from(n).map(i32::cast_unsigned).or_else(|_| u32::try_from(n));
            n.map_err(|_| bad())?.to_le_bytes().to_vec()
        }
        Kind::QWord => number()?.to_le_bytes().to_vec(),
        Kind::String | Kind::ExpandString => utf16(&as_text(value).ok_or_else(bad)?),
        Kind::MultiString => {
            let lines = value.as_array().ok_or_else(bad)?;
            let mut bytes = Vec::new();
            for line in lines {
                bytes.extend(utf16(line.as_str().ok_or_else(bad)?));
            }
            bytes.extend([0, 0]);
            bytes
        }
        Kind::Binary | Kind::None => {
            let bytes = value.as_array().ok_or_else(bad)?;
            let byte = |b: &Value| b.as_u64().and_then(|b| u8::try_from(b).ok()).ok_or_else(bad);
            bytes.iter().map(byte).collect::<Result<_>>()?
        }
    })
}

/// The value as PowerShell writes it in an undo copy: a DWORD is a signed number.
pub fn decode(bytes: &[u8], kind: Kind) -> Value {
    match kind {
        Kind::DWord => i32::from_le_bytes(first(bytes)).into(),
        Kind::QWord => i64::from_le_bytes(first(bytes)).into(),
        Kind::String | Kind::ExpandString => {
            let text = letters(bytes);
            String::from_utf16_lossy(text.split(|c| *c == 0).next().unwrap_or_default()).into()
        }
        Kind::MultiString => letters(bytes)
            .split(|c| *c == 0)
            .take_while(|line| !line.is_empty())
            .map(|line| Value::from(String::from_utf16_lossy(line)))
            .collect(),
        Kind::Binary | Kind::None => bytes.into(),
    }
}

/// Compared as text and ignoring upper case, as 2.9 does.
pub fn same_value(state: &RegState, wanted: &Value) -> bool {
    match (state.exists, as_text(&state.value), as_text(wanted)) {
        (true, Some(now), Some(wanted)) => now.to_lowercase() == wanted.to_lowercase(),
        _ => false,
    }
}

/// How PowerShell writes a value inside a text: the parts of a list, with spaces.
pub fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Array(parts) => {
            Some(parts.iter().map(as_text).collect::<Option<Vec<_>>>()?.join(" "))
        }
        _ => None,
    }
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn letters(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks().0.iter().map(|two| u16::from_le_bytes(*two)).collect()
}

/// A number that some program saved too short is read as if the rest were zeros.
fn first<const N: usize>(bytes: &[u8]) -> [u8; N] {
    std::array::from_fn(|i| bytes.get(i).copied().unwrap_or(0))
}
