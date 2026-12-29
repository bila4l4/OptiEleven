//! What a program leaves behind: files, registry, services, tasks, shortcuts and rules of the firewall.

use std::collections::BTreeSet;
use std::fs::read_dir;
use std::path::{Path, PathBuf};

use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use windows::Win32::UI::Shell::*;

use super::installed::{Program, Root, every};
use super::limits::{Limits, is_inside};
use super::quiet::file_of;
use crate::clean::Side;
use crate::folders::known;
use crate::real::{RealSystem, service_key, subkeys, values};
use crate::system::{System, as_text};

pub const FIREWALL: &str =
    r"HKLM:\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Folder,
    File,
    Key,
    /// `path` is its key, and `name` its name.
    Value,
    /// `path` is its name.
    Service,
    Task,
}

/// Whose it is, not if it is dangerous.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sure {
    /// It is in its folder, or points to it.
    Its,
    /// It has the same name.
    Maybe,
    /// A similar name, or the same maker.
    Other,
}

impl Sure {
    pub const ALL: [Self; 3] = [Self::Its, Self::Maybe, Self::Other];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    Folder,
    Name,
    Similar,
    Maker,
    Shortcut,
    Service,
    Task,
    Startup,
    Firewall,
    AppPath,
    Component,
    FileType,
    Trace,
    /// Its line in the list of programs.
    Entry,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub kind: Kind,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub sure: Sure,
    pub what: What,
    pub bytes: u64,
}

/// What is known of a program while it is installed: later its folder is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The names that are only its, without spaces nor signs.
    pub names: Vec<String>,
    pub maker: Option<String>,
    /// There is nothing else of that maker.
    pub alone: bool,
    pub folder: Option<PathBuf>,
    /// The names of its programs, like `app.exe`.
    pub programs: BTreeSet<String>,
    /// Where the others live.
    pub others: Vec<PathBuf>,
}

fn replace(text: &str, pattern: &str) -> String {
    Regex::new(pattern).map_or_else(|_| text.into(), |regex| regex.replace_all(text, "").into())
}

/// `OBS Studio 31.0.2 (64-bit)` is `obsstudio`.
pub fn plain(name: &str) -> String {
    let name = name.to_lowercase();
    let name = replace(
        &name,
        r"\((x64|x86|64-bit|32-bit|user|machine)[^)]*\)|\b(x64|x86|64-bit|32-bit|64 bit|32 bit|version)\b",
    );
    let name = replace(&name, r"\bv?\d+(\.\d+)+\S*");
    name.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// They name nothing in particular.
fn says_nothing(name: &str) -> bool {
    const NOTHING: &[&str] = &[
        "microsoft",
        "windows",
        "common",
        "commonfiles",
        "google",
        "intel",
        "amd",
        "nvidia",
        "temp",
        "cache",
        "data",
        "bin",
        "update",
        "updater",
        "setup",
        "install",
        "installer",
        "uninstall",
        "driver",
        "drivers",
        "tools",
        "games",
        "game",
        "launcher",
        "client",
        "server",
        "java",
        "python",
        "adobe",
        "apple",
        "mozilla",
        "programs",
        "software",
        "default",
        "system",
        "user",
        "users",
        "microsoftshared",
        "crashdumps",
        "logs",
        "packages",
        "desktop",
    ];
    NOTHING.contains(&name)
}

/// `Valve Corporation` is `valve`.
fn plain_maker(maker: &str) -> String {
    plain(&replace(
        maker,
        r"(?i)[,.]?\s*\b(inc|llc|ltd|gmbh|corp|corporation|co|s\.?a\.?|s\.?l\.?|ab|as|bv|limited|software|foundation)\b\.?",
    ))
}

/// `every`: also the hidden ones.
pub fn facts(program: &Program, every: &[(Program, bool)], limits: &Limits) -> Facts {
    let name = plain(&program.name);
    let maker = plain_maker(&program.maker);
    let others: Vec<&Program> =
        every.iter().map(|(other, _)| other).filter(|other| other.id() != program.id()).collect();
    let mut names = vec![name.clone()];
    if maker.len() >= 3 && name.len() >= maker.len() + 4 {
        names.extend(name.strip_prefix(&maker).map(str::to_string));
    }
    if !program.key.starts_with('{') {
        names.push(plain(program.key.trim_end_matches("_is1")));
    }
    let taken: BTreeSet<String> = others.iter().map(|other| plain(&other.name)).collect();
    names.retain(|name| name.len() >= 4 && !says_nothing(name) && !taken.contains(name));
    names.dedup();
    let of_maker = |other: &&&Program| plain_maker(&other.maker).starts_with(&maker);
    let alone = maker.is_empty() || !others.iter().any(|other| of_maker(&other));
    // one that is inside of another, or the same: it is not a proof for this one
    let others: Vec<PathBuf> = others.iter().filter_map(|other| other.folder.clone()).collect();
    let folder = program.folder.clone();
    let programs = folder.as_deref().filter(|folder| limits.path_can_go(folder, &others));
    Facts {
        names,
        maker: (maker.len() >= 4 && !says_nothing(&maker)).then_some(maker),
        alone,
        programs: programs.map(programs_of).unwrap_or_default(),
        folder,
        others,
    }
}

fn programs_of(folder: &Path) -> BTreeSet<String> {
    const DEPTH: usize = 4;
    const ENOUGH: usize = 200;
    let mut found = BTreeSet::new();
    let mut left = vec![(folder.to_path_buf(), 0)];
    while let Some((folder, depth)) = left.pop() {
        for entry in read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if crate::clean::walk::is_link(&about) {
                continue;
            }
            if about.is_dir() && depth + 1 < DEPTH {
                left.push((entry.path(), depth + 1));
            } else if about.is_file() && name.ends_with(".exe") && found.len() < ENOUGH {
                found.insert(name);
            }
        }
    }
    found
}

/// Only a folder with its name is surely its.
fn sure_of_folder(program: &Program, facts: &Facts, folder: &Path, limits: &Limits) -> Sure {
    let last = |path: &Path| path.file_name().map(|n| plain(&n.to_string_lossy()));
    let own = last(folder).unwrap_or_default();
    let above = folder.parent().and_then(last).unwrap_or_default();
    let is_like = |name: &String| {
        !own.is_empty() && (own.contains(name.as_str()) || own.len() >= 4 && name.contains(&own))
    };
    let has_its_name = own.len() >= 3 && own == plain(&program.name)
        || facts.names.iter().any(is_like)
        || facts.names.contains(&above);
    // the folders where the person keeps their own things
    let of_person = [
        &FOLDERID_Desktop,
        &FOLDERID_Documents,
        &FOLDERID_Downloads,
        &FOLDERID_Music,
        &FOLDERID_Pictures,
        &FOLDERID_Videos,
        &FOLDERID_SavedGames,
    ];
    let with_theirs =
        of_person.into_iter().filter_map(|id| known(id).ok()).any(|own| is_inside(folder, &own));
    // any program can write a line only for this person, and say any folder
    let out_of_home = program.root == Root::Person && !is_inside(folder, &limits.home);
    if has_its_name && !with_theirs && !out_of_home { Sure::Its } else { Sure::Maybe }
}

/// Where to look for files. Made up in the tests.
pub struct Places {
    /// Where programs keep their data, each one in its folder.
    pub data: Vec<PathBuf>,
    pub shortcuts: Vec<PathBuf>,
}

impl Places {
    pub fn of_this_pc() -> Self {
        let folder = |id| known(id).ok();
        let local = folder(&FOLDERID_LocalAppData);
        let mut data: Vec<PathBuf> = [
            &FOLDERID_RoamingAppData,
            &FOLDERID_LocalAppData,
            &FOLDERID_LocalAppDataLow,
            &FOLDERID_ProgramData,
            &FOLDERID_ProgramFiles,
            &FOLDERID_ProgramFilesX86,
            &FOLDERID_ProgramFilesCommon,
            &FOLDERID_ProgramFilesCommonX86,
        ]
        .into_iter()
        .filter_map(folder)
        .collect();
        for name in ["Programs", "Temp", r"VirtualStore\Program Files (x86)"] {
            data.extend(local.as_ref().map(|local| local.join(name)));
        }
        let mut shortcuts: Vec<PathBuf> = [
            &FOLDERID_Programs,
            &FOLDERID_CommonPrograms,
            &FOLDERID_Desktop,
            &FOLDERID_PublicDesktop,
        ]
        .into_iter()
        .filter_map(folder)
        .collect();
        let pinned = r"Microsoft\Internet Explorer\Quick Launch";
        shortcuts.extend(folder(&FOLDERID_RoamingAppData).map(|roaming| roaming.join(pinned)));
        Self { data, shortcuts }
    }
}

struct Search<'a> {
    program: &'a Program,
    facts: &'a Facts,
    limits: &'a Limits,
    side: Side,
    /// Its folder, if it can go, and how sure that is.
    folder: Option<(&'a Path, Sure)>,
    found: Vec<Left>,
}

impl Search<'_> {
    fn add(
        &mut self,
        kind: Kind,
        path: impl Into<String>,
        name: Option<String>,
        sure: Sure,
        what: What,
    ) {
        let left = Left { kind, path: path.into(), name, sure, what, bytes: 0 };
        let same = |other: &Left| {
            other.kind == left.kind
                && other.path.eq_ignore_ascii_case(&left.path)
                && other.name == left.name
        };
        if self.limits.side(&left) == self.side
            && self.limits.can_go(&left, &self.facts.others)
            && !self.found.iter().any(same)
        {
            self.found.push(left);
        }
    }

    /// A file that is in its folder is a proof, as good as the folder.
    fn proof(&self, file: Option<&Path>) -> Option<Sure> {
        let (folder, sure) = self.folder?;
        is_inside(file?, folder).then_some(sure)
    }

    fn files(&mut self, places: &Places) {
        if let Some((folder, sure)) = self.folder
            && folder.exists()
        {
            self.add(Kind::Folder, folder.to_string_lossy(), None, sure, What::Folder);
        }
        for place in &places.data {
            for entry in read_dir(place).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    self.data(&entry.path());
                }
            }
        }
        for place in &places.shortcuts {
            for link in shortcuts(place) {
                if let Some(sure) = self.proof(crate::programs::run::target(&link).as_deref()) {
                    self.add(Kind::File, link.to_string_lossy(), None, sure, What::Shortcut);
                }
            }
        }
        if self.side == Side::Windows && self.folder.is_some_and(|(_, sure)| sure == Sure::Its) {
            self.traces();
        }
    }

    /// A folder where programs keep their data.
    fn data(&mut self, folder: &Path) {
        const SHARED: [&str; 7] = [
            "windows",
            "microsoft",
            "windowsapps",
            "packages",
            "package cache",
            "optieleven",
            "optieleven.secure",
        ];
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let own = plain(&name);
        if own.is_empty() || SHARED.contains(&name.to_lowercase().as_str()) {
            return;
        }
        let path = folder.to_string_lossy();
        if self.facts.names.contains(&own) {
            return self.add(Kind::Folder, path, None, Sure::Maybe, What::Name);
        }
        if self.facts.maker.as_ref() == Some(&own) {
            for entry in read_dir(folder).into_iter().flatten().flatten() {
                let inside = plain(&entry.file_name().to_string_lossy());
                if entry.file_type().is_ok_and(|kind| kind.is_dir())
                    && self.facts.names.contains(&inside)
                {
                    let path = entry.path();
                    self.add(Kind::Folder, path.to_string_lossy(), None, Sure::Maybe, What::Name);
                }
            }
            if self.facts.alone {
                self.add(Kind::Folder, path, None, Sure::Other, What::Maker);
            }
            return;
        }
        let is_similar = |name: &String| {
            name.len() >= 6
                && own.len() >= 6
                && (own.starts_with(name.as_str())
                    || name.starts_with(&own) && own.len() * 4 >= name.len() * 3)
        };
        if self.facts.names.iter().any(is_similar) {
            self.add(Kind::Folder, path, None, Sure::Other, What::Similar);
        }
    }

    fn traces(&mut self) {
        /// Many programs have one with that name.
        const COMMON: [&str; 9] = [
            "setup.exe",
            "install.exe",
            "uninstall.exe",
            "update.exe",
            "updater.exe",
            "launcher.exe",
            "helper.exe",
            "python.exe",
            "node.exe",
        ];
        for entry in read_dir(self.limits.windows.join("Prefetch")).into_iter().flatten().flatten()
        {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            // `APP.EXE-1A2B3C4D.pf`
            let Some((program, _)) = name.strip_suffix(".pf").and_then(|n| n.rsplit_once('-'))
            else {
                continue;
            };
            if self.facts.programs.contains(program) {
                let sure = if COMMON.contains(&program) { Sure::Maybe } else { Sure::Its };
                self.add(Kind::File, entry.path().to_string_lossy(), None, sure, What::Trace);
            }
        }
    }

    fn registry(&mut self, sys: &RealSystem) {
        let text = |key: &str, name: &str| {
            sys.reg(key, name).ok().filter(|state| state.exists).and_then(|s| as_text(&s.value))
        };
        if super::installed::is_there(self.program.root, &self.program.key) {
            self.add(Kind::Key, self.program.path(), None, Sure::Its, What::Entry);
        }
        for base in [r"HKLM:\SOFTWARE", r"HKLM:\SOFTWARE\WOW6432Node", r"HKCU:\Software"] {
            if base.starts_with("HKCU") != (self.side == Side::Person) {
                continue;
            }
            let windows = format!(r"{base}\Microsoft\Windows\CurrentVersion");
            for run in ["Run", "RunOnce"] {
                let key = format!(r"{windows}\{run}");
                for name in values(&key) {
                    let file = text(&key, &name).and_then(|command| file_of(&command));
                    if let Some(sure) = self.proof(file.as_deref()) {
                        self.add(Kind::Value, &*key, Some(name), sure, What::Startup);
                    }
                }
            }
            for name in subkeys(&format!(r"{windows}\App Paths")) {
                let key = format!(r"{windows}\App Paths\{name}");
                let file = text(&key, "").and_then(|command| file_of(&command));
                if let Some(sure) = self.proof(file.as_deref()) {
                    self.add(Kind::Key, key, None, sure, What::AppPath);
                }
            }
            for name in subkeys(base) {
                self.maker_key(&format!(r"{base}\{name}"), &plain(&name));
            }
            if !base.ends_with("Node") {
                self.classes(&format!(r"{base}\Classes"), &text);
            }
        }
    }

    fn maker_key(&mut self, key: &str, own: &str) {
        if self.facts.names.iter().any(|name| name == own) {
            return self.add(Kind::Key, key, None, Sure::Maybe, What::Name);
        }
        let is_maker = |maker: &String| own.starts_with(maker.as_str());
        if own.is_empty() || !self.facts.maker.as_ref().is_some_and(is_maker) {
            return;
        }
        for name in subkeys(key) {
            if self.facts.names.contains(&plain(&name)) {
                self.add(Kind::Key, format!(r"{key}\{name}"), None, Sure::Maybe, What::Name);
            }
        }
        if self.facts.alone {
            self.add(Kind::Key, key, None, Sure::Other, What::Maker);
        }
    }

    /// Parts that other programs use, kinds of files and links of the web that point to its folder.
    fn classes(&mut self, base: &str, text: &dyn Fn(&str, &str) -> Option<String>) {
        if self.folder.is_none() {
            return;
        }
        for place in ["CLSID", r"WOW6432Node\CLSID"] {
            for id in subkeys(&format!(r"{base}\{place}")) {
                let key = format!(r"{base}\{place}\{id}");
                let command = ["InprocServer32", "LocalServer32"]
                    .iter()
                    .find_map(|server| text(&format!(r"{key}\{server}"), ""));
                let file = command.and_then(|command| file_of(&command));
                if let Some(sure) = self.proof(file.as_deref()) {
                    self.add(Kind::Key, key, None, sure, What::Component);
                }
            }
        }
        for place in ["", r"Applications\"] {
            let whole = format!(r"{base}\{place}");
            for name in subkeys(whole.trim_end_matches('\\')) {
                if name.starts_with('.') {
                    continue;
                }
                let key = format!(r"{whole}{name}");
                let command = text(&format!(r"{key}\shell\open\command"), "");
                let file = command.and_then(|command| file_of(&command));
                let Some(sure) = self.proof(file.as_deref()) else { continue };
                // without its name, it can be of Windows or of another program, and this one took it
                let own = plain(&name);
                let programs =
                    self.facts.programs.iter().map(|p| plain(p.trim_end_matches(".exe")));
                let mut names = self.facts.names.iter().cloned().chain(programs);
                let is_its = names.any(|name| name.len() >= 4 && own.starts_with(&name));
                let sure = if is_its { sure } else { Sure::Maybe };
                self.add(Kind::Key, key, None, sure, What::FileType);
            }
        }
    }

    fn services(&mut self, sys: &RealSystem) {
        for name in subkeys(service_key("").trim_end_matches('\\')) {
            let key = service_key(&name);
            let value = |value: &str| sys.reg(&key, value).ok().filter(|state| state.exists);
            let command = value("ImagePath").and_then(|state| as_text(&state.value));
            let file = command.and_then(|command| file_of(&command));
            let Some(sure) = self.proof(file.as_deref()) else { continue };
            // below 16, it is a driver
            let is_driver = value("Type").and_then(|s| s.value.as_u64()).is_some_and(|n| n < 16);
            let sure = if is_driver { Sure::Maybe } else { sure };
            self.add(Kind::Service, name, None, sure, What::Service);
        }
        for (path, program) in sys.tasks_with_programs() {
            if let Some(sure) = self.proof(file_of(&program).as_deref()) {
                self.add(Kind::Task, path, None, sure, What::Task);
            }
        }
        for name in values(FIREWALL) {
            let rule = sys.reg(FIREWALL, &name).ok().and_then(|state| as_text(&state.value));
            let file = rule.and_then(|rule| {
                let program = rule.split('|').find_map(|part| part.strip_prefix("App="))?;
                file_of(program)
            });
            if let Some(sure) = self.proof(file.as_deref()) {
                self.add(Kind::Value, FIREWALL, Some(name), sure, What::Firewall);
            }
        }
    }
}

/// It only reads. A program that is only of the person has nothing on the side of Windows: what it says of itself could be
/// written by any other.
pub fn find(
    program: &Program,
    facts: &Facts,
    side: Side,
    limits: &Limits,
    places: &Places,
) -> Vec<Left> {
    if program.root == Root::Person && side == Side::Windows {
        return Vec::new();
    }
    let folder = facts.folder.as_deref().filter(|own| limits.path_can_go(own, &facts.others));
    let folder = folder.map(|own| (own, sure_of_folder(program, facts, own, limits)));
    let mut search = Search { program, facts, limits, side, folder, found: Vec::new() };
    search.files(places);
    let sys = RealSystem::new(Box::new(|_, _| {}));
    search.registry(&sys);
    if side == Side::Windows {
        search.services(&sys);
    }
    let mut found = without_repeated(search.found);
    for left in &mut found {
        left.bytes = match left.kind {
            Kind::Folder => bytes_of(Path::new(&left.path)),
            Kind::File => std::fs::symlink_metadata(&left.path).map_or(0, |about| about.len()),
            _ => 0,
        };
    }
    found.sort_by(|a, b| (a.sure, a.what, &a.path).cmp(&(b.sure, b.what, &b.path)));
    found
}

/// What is inside of a folder that also goes, and is as sure as it, goes with it.
fn without_repeated(found: Vec<Left>) -> Vec<Left> {
    let is_file = |left: &Left| matches!(left.kind, Kind::Folder | Kind::File);
    let folders: Vec<(PathBuf, Sure)> = found
        .iter()
        .filter(|left| left.kind == Kind::Folder)
        .map(|left| (PathBuf::from(&left.path), left.sure))
        .collect();
    let goes_with_other = |left: &Left| {
        let path = Path::new(&left.path);
        folders
            .iter()
            .any(|(folder, sure)| folder != path && is_inside(path, folder) && *sure == left.sure)
    };
    found.into_iter().filter(|left| !(is_file(left) && goes_with_other(left))).collect()
}

/// Without following links.
pub fn bytes_of(folder: &Path) -> u64 {
    let mut sum = 0;
    let mut left = vec![folder.to_path_buf()];
    while let Some(folder) = left.pop() {
        for entry in read_dir(folder).into_iter().flatten().flatten() {
            match entry.metadata() {
                Ok(about) if crate::clean::walk::is_link(&about) => {}
                Ok(about) if about.is_dir() => left.push(entry.path()),
                Ok(about) => sum += about.len(),
                Err(_) => {}
            }
        }
    }
    sum
}

fn shortcuts(place: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut left = vec![place.to_path_buf()];
    while let Some(folder) = left.pop() {
        for entry in read_dir(folder).into_iter().flatten().flatten() {
            let Ok(about) = entry.metadata() else { continue };
            let path = entry.path();
            if crate::clean::walk::is_link(&about) {
                continue;
            }
            if about.is_dir() {
                left.push(path);
            } else if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("lnk")) {
                found.push(path);
            }
        }
    }
    found
}

/// The one of this PC, with all that is known of it.
pub fn facts_of(program: &Program, limits: &Limits) -> Facts {
    facts(program, &every(), limits)
}
