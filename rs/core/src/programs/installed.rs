//! The programs that are installed, as Windows knows them: each one writes itself in the registry.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::quiet::split;
use crate::check::expand;
use crate::real::{RealSystem, subkeys};
use crate::system::{System, as_text};

/// Where a program writes itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Root {
    /// For everybody.
    Machine,
    /// For everybody, the ones of 32 bits.
    Machine32,
    /// Only for this person, who can write anything there.
    Person,
}

impl Root {
    pub const ALL: [Self; 3] = [Self::Machine, Self::Machine32, Self::Person];

    pub fn key(self) -> &'static str {
        match self {
            Self::Machine => r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            Self::Machine32 => {
                r"HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"
            }
            Self::Person => r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub root: Root,
    /// The name of its key.
    pub key: String,
    pub name: String,
    pub maker: String,
    pub version: String,
    /// What it says that it takes. 0: it does not say.
    pub bytes: u64,
    /// `20261231`. Empty: it does not say.
    pub date: String,
    pub folder: Option<PathBuf>,
    /// The file with its picture, and the number of the picture.
    pub picture: Option<(PathBuf, i32)>,
    /// The command that takes it away.
    pub command: String,
    /// The one that it says that asks nothing.
    pub quiet: String,
    /// Installed by Windows Installer.
    pub msi: bool,
}

impl Program {
    /// Unique in this PC.
    pub fn id(&self) -> String {
        id_of(self.root, &self.key)
    }

    /// The whole path of its key.
    pub fn path(&self) -> String {
        format!(r"{}\{}", self.root.key(), self.key)
    }

    /// Others may need it.
    pub fn is_a_part(&self) -> bool {
        const PARTS: [&str; 10] = [
            "redistributable",
            "runtime",
            ".net",
            " sdk",
            " clr",
            "webview2",
            "driver",
            "controlador",
            "directx",
            "physx",
        ];
        let name = self.name.to_lowercase();
        PARTS.iter().any(|part| name.contains(part))
    }
}

pub fn id_of(root: Root, key: &str) -> String {
    let root = match root {
        Root::Machine => "machine",
        Root::Machine32 => "machine32",
        Root::Person => "person",
    };
    format!("program|{root}|{key}")
}

/// `None`: it is not there. The name comes from outside, and only one right below is looked at.
pub fn read(root: Root, key: &str) -> Option<Program> {
    if key.is_empty() || key.contains(['\\', '/']) {
        return None;
    }
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let path = format!(r"{}\{key}", root.key());
    let value = |name: &str| {
        sys.reg(&path, name).ok().filter(|state| state.exists).map(|state| state.value)
    };
    of(root, key, &value).map(|(program, _)| program)
}

/// It is still written there.
pub fn is_there(root: Root, key: &str) -> bool {
    read(root, key).is_some()
}

/// Without what Windows does not show either: parts and updates of other programs.
pub fn all() -> Vec<Program> {
    every().into_iter().filter(|(_, hidden)| !hidden).map(|(program, _)| program).collect()
}

/// All of them. The hidden ones have folders that belong to them too.
pub fn every() -> Vec<(Program, bool)> {
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let mut all = Vec::new();
    for root in Root::ALL {
        for key in subkeys(root.key()) {
            let path = format!(r"{}\{key}", root.key());
            let value = |name: &str| {
                sys.reg(&path, name).ok().filter(|state| state.exists).map(|state| state.value)
            };
            all.extend(of(root, &key, &value));
        }
    }
    all
}

/// The program, and if Windows hides it. `None`: it has no name.
pub fn of(root: Root, key: &str, value: &dyn Fn(&str) -> Option<Value>) -> Option<(Program, bool)> {
    let text = |name: &str| {
        value(name).and_then(|value| as_text(&value)).unwrap_or_default().trim().to_string()
    };
    let number = |name: &str| value(name).and_then(|value| value.as_u64()).unwrap_or(0);
    let name = text("DisplayName");
    if name.is_empty() {
        return None;
    }
    let command = text("UninstallString");
    let picture = picture(&text("DisplayIcon"));
    let folder = whole(&expand(&text("InstallLocation")))
        .or_else(|| folder_of(picture.as_ref().map(|(path, _)| path.as_path()), &command));
    let date = text("InstallDate");
    let is_date = date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit());
    let kind = text("ReleaseType").to_lowercase();
    let hidden = number("SystemComponent") == 1
        || !text("ParentKeyName").is_empty()
        || kind.contains("update")
        || kind.contains("hotfix");
    let program = Program {
        root,
        key: key.into(),
        name,
        maker: text("Publisher"),
        version: text("DisplayVersion"),
        bytes: number("EstimatedSize") * 1024,
        date: if is_date { date } else { String::new() },
        folder,
        picture,
        command,
        quiet: text("QuietUninstallString"),
        msi: number("WindowsInstaller") == 1 && is_guid(key),
    };
    Some((program, hidden))
}

/// `{8-4-4-4-12}`, in hexadecimal.
pub fn is_guid(text: &str) -> bool {
    let Some(inside) = text.strip_prefix('{').and_then(|text| text.strip_suffix('}')) else {
        return false;
    };
    let parts: Vec<&str> = inside.split('-').collect();
    parts.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12])
        && parts.iter().all(|part| part.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// `"C:\App\app.exe",3`
fn picture(text: &str) -> Option<(PathBuf, i32)> {
    let text = expand(text);
    let (path, number) = match text.rsplit_once(',') {
        Some((path, number)) if number.trim().parse::<i32>().is_ok() => {
            (path, number.trim().parse().unwrap_or(0))
        }
        _ => (text.as_str(), 0),
    };
    whole(path).map(|path| (path, number))
}

/// A whole path of a disk, without quotation marks nor the last bar. `None`: it is not one.
pub fn whole(text: &str) -> Option<PathBuf> {
    let text = text.trim().trim_matches('"').trim().replace('/', "\\");
    let mut letters = text.chars();
    let is_disk = letters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && letters.next() == Some(':')
        && letters.next() == Some('\\');
    if !is_disk || text.contains(['*', '?', '<', '>', '|', '"']) {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in text[3..].split('\\').filter(|part| !part.is_empty() && *part != ".") {
        if part == ".." {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    Some(PathBuf::from(format!("{}{}", &text[..3], parts.join("\\"))))
}

/// The one of its picture or of what takes it away, when it does not say its folder.
fn folder_of(picture: Option<&Path>, command: &str) -> Option<PathBuf> {
    const NOT_ITS: [&str; 4] =
        [r"\package cache\", r"\installshield installation information\", r"\temp\", r"\windows\"];
    let command = split(command).map(|line| line.file);
    let files = [picture.map(Path::to_path_buf), command.and_then(|file| whole(&file))];
    let file = files.into_iter().flatten().find(|file| {
        let file = file.to_string_lossy().to_lowercase();
        !NOT_ITS.iter().any(|not| file.contains(not))
    })?;
    let folder = file.parent()?;
    let name = folder.file_name()?.to_string_lossy().to_lowercase();
    // `C:\App\bin\app.exe`, `C:\App\_uninst\un.exe`
    let is_inside = name == "bin" || name.trim_start_matches('_').starts_with("unins");
    let folder = if is_inside { folder.parent()? } else { folder };
    folder.parent().is_some().then(|| folder.to_path_buf())
}
