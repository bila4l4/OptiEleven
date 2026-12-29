//! The programs that open with Windows: all of them, and if they are on. Turning one off is a tweak (`check::fixes::startup`),
//! the same thing that the Task Manager does.

use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::{FOLDERID_CommonStartup, FOLDERID_Startup};

use crate::about::about;
use crate::check::facts::From;
use crate::check::fixes::{is_on, program};
use crate::check::rules::clean;
use crate::check::startup::is_gone;
use crate::folders::known;
use crate::real::RealSystem;
use crate::system::System;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opens {
    pub from: From,
    /// The one it has in Windows: a value of the registry or a file.
    pub name: String,
    /// The one that a person knows.
    pub title: String,
    pub maker: Option<String>,
    /// The program, or its shortcut.
    pub path: Option<PathBuf>,
    pub on: bool,
    /// Its program is not there any more.
    pub gone: bool,
}

/// It only reads.
pub fn all() -> Vec<Opens> {
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let mut all = Vec::new();
    for from in [From::User, From::Machine, From::Machine32] {
        for name in from.key().map(|key| crate::real::values(&key)).unwrap_or_default() {
            let path = program(&sys, from, &name);
            let gone = path.as_ref().is_some_and(|path| is_gone(path, &exists));
            let said = path.as_deref().map(about).unwrap_or_default();
            let on = is_on(&sys, from, &name);
            let title = title(&name, said.name.as_deref());
            all.push(Opens { from, title, name, maker: said.maker, path, on, gone });
        }
    }
    for from in [From::UserFolder, From::MachineFolder] {
        let folder = folder(from);
        for path in folder.iter().flat_map(|folder| files(folder)) {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else { continue };
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let title = clean(Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name));
            let on = is_on(&sys, from, name);
            let name = name.to_string();
            all.push(Opens { from, name, title, maker: None, path: Some(path), on, gone: false });
        }
    }
    sort(&mut all);
    all
}

/// First the ones that are on, by name.
pub fn sort(all: &mut [Opens]) {
    all.sort_by_key(|one| (!one.on, one.title.to_lowercase(), one.name.clone()));
}

/// What the program says of itself, except when it says nothing: many have a program that is called "Update".
pub fn title(name: &str, said: Option<&str>) -> String {
    const NOTHING: [&str; 7] =
        ["update", "updater", "launcher", "setup", "electron", "helper", "application"];
    let said = said.map(str::trim).filter(|said| {
        !said.is_empty() && !NOTHING.iter().any(|nothing| said.eq_ignore_ascii_case(nothing))
    });
    said.map_or_else(|| clean(name), str::to_string)
}

/// Windows has one with this name in this place. The window says the name, and the administrator program does not trust it.
pub fn is_there(sys: &dyn System, from: From, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    match from.key() {
        Some(key) => sys.reg(&key, name).is_ok_and(|state| state.exists),
        None => {
            let is_name = !name.contains(['\\', '/', ':', '*', '?']) && !name.starts_with('.');
            is_name && folder(from).is_some_and(|folder| folder.join(name).is_file())
        }
    }
}

fn folder(from: From) -> Option<PathBuf> {
    match from {
        From::UserFolder => known(&FOLDERID_Startup).ok(),
        From::MachineFolder => known(&FOLDERID_CommonStartup).ok(),
        From::User | From::Machine | From::Machine32 => None,
    }
}

fn files(folder: &Path) -> Vec<PathBuf> {
    const MOST: usize = 500;
    let Ok(all) = std::fs::read_dir(folder) else { return Vec::new() };
    let files = all.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
    files.take(MOST).map(|entry| entry.path()).collect()
}

fn exists(path: &Path) -> bool {
    path.try_exists().unwrap_or(true)
}
