//! Takes away what a program left, and keeps a copy of everything to put it back. The copies are written as 2.x does it,
//! so that the ones it made can be put back too.
//!
//! `<date>-<time>-<six letters>\backup.json` says what there is: files in `files\<n>`, keys and services in `<n>.reg`,
//! tasks in `<n>.xml`, and the values inside of it.

use std::path::{Path, PathBuf};

use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::left::{Kind, Left, Sure, What};
use super::limits::Limits;
use super::moving::{Moved, delete, fill, is_itself, move_to};
use super::run::{close_from, of_windows};
use crate::clean::Side;
use crate::real::{RealSystem, service_key};
use crate::system::{self, Error, Result, System};
use crate::time;

const LIST: &str = "backup.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    kind: String,
    path: String,
    name: Option<String>,
    file: String,
    size: f64,
    #[serde(skip_serializing_if = "Value::is_null")]
    value: Value,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    kind_of_value: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    partial: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct List {
    app: String,
    time: String,
    #[serde(deserialize_with = "one_or_many")]
    items: Vec<Item>,
}

/// PowerShell writes a list of one thing without the list.
fn one_or_many<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> std::result::Result<Vec<Item>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Both {
        Many(Vec<Item>),
        One(Box<Item>),
        None(()),
    }
    Ok(match Both::deserialize(from)? {
        Both::Many(all) => all,
        Both::One(one) => vec![*one],
        Both::None(()) => Vec::new(),
    })
}

const KINDS: [(&str, Kind); 6] = [
    ("Folder", Kind::Folder),
    ("File", Kind::File),
    ("RegKey", Kind::Key),
    ("RegValue", Kind::Value),
    ("Service", Kind::Service),
    ("Task", Kind::Task),
];

/// A copy of what was taken away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    /// The name of its folder.
    pub id: String,
    pub program: String,
    /// `2026-12-29T04:41:46`
    pub time: String,
    pub things: usize,
    pub bytes: u64,
}

/// The name that both versions give to them, and nothing else is ever opened or deleted.
pub fn is_copy(id: &str) -> bool {
    Regex::new(r"^\d{8}-\d{6}-[0-9a-f]{6}$").is_ok_and(|regex| regex.is_match(id))
}

fn read(folder: &Path) -> Option<List> {
    let bytes = std::fs::read(folder.join(LIST)).ok()?;
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(text).ok()
}

/// The newest first.
pub fn all(root: &Path) -> Vec<Copy> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        if !is_copy(&id) || !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Some(list) = read(&entry.path()) else { continue };
        let bytes = list.items.iter().map(|item| item.size.max(0.0) as u64).sum();
        found.push(Copy {
            id,
            program: list.app,
            time: list.time,
            things: list.items.len(),
            bytes,
        });
    }
    found.sort_by(|a, b| b.id.cmp(&a.id));
    found
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// The name of the copy. `None`: nothing went.
    pub copy: Option<String>,
    /// Which ones, by their place in the list.
    pub gone: Vec<usize>,
    pub stay: Vec<(usize, String)>,
}

/// What removes, on one side. Nothing of the other side is touched.
pub struct Remover<'a> {
    pub limits: &'a Limits,
    pub side: Side,
    /// Where the copies are.
    pub root: &'a Path,
}

impl Remover<'_> {
    /// `said` gets how many are done.
    pub fn take(
        &self,
        program: &str,
        all: &[Left],
        others: &[PathBuf],
        said: &mut dyn FnMut(usize),
    ) -> Taken {
        let mut taken = Taken::default();
        let mut list = List { app: program.into(), time: time::now()[..19].into(), items: vec![] };
        let id = new_id(&list.time);
        let folder = self.root.join(&id);
        if let Err(e) = std::fs::create_dir_all(folder.join("files")) {
            taken.stay = (0..all.len()).map(|at| (at, e.to_string())).collect();
            return taken;
        }
        for left in all.iter().filter(|left| left.kind == Kind::Folder) {
            if self.may(left, others) {
                close_from(Path::new(&left.path));
            }
        }
        for (done, at) in in_order(all).into_iter().enumerate() {
            said(done);
            // without its line in the list, it could not be chosen again to end
            if all[at].what == What::Entry && !taken.stay.is_empty() {
                continue;
            }
            match self.take_one(&all[at], done + 1, others, &folder, &mut list) {
                Ok(()) => taken.gone.push(at),
                Err(e) => taken.stay.push((at, e.message)),
            }
        }
        let has_files =
            std::fs::read_dir(folder.join("files")).is_ok_and(|mut f| f.next().is_some());
        if list.items.is_empty() && !has_files {
            let _ = delete(&folder);
        } else {
            taken.copy = Some(id);
        }
        taken
    }

    fn may(&self, left: &Left, others: &[PathBuf]) -> bool {
        self.limits.side(left) == self.side && self.limits.can_go(left, others)
    }

    fn take_one(
        &self,
        left: &Left,
        number: usize,
        others: &[PathBuf],
        folder: &Path,
        list: &mut List,
    ) -> Result<()> {
        // seen again: something can have changed since the search
        if !self.may(left, others) {
            return Err(Error::new("Está protegido."));
        }
        let mut sys = RealSystem::new(Box::new(|_, _| {}));
        let mut item = Item {
            kind: KINDS.iter().find(|(_, kind)| *kind == left.kind).map_or("", |(n, _)| *n).into(),
            path: left.path.clone(),
            name: left.name.clone(),
            size: left.bytes as f64,
            ..Item::default()
        };
        // it is written before each step: if this program ends in the middle, it can be put back
        let mut note = |item: Item| {
            list.items.push(item);
            write(folder, list)
        };
        match left.kind {
            Kind::Folder | Kind::File => {
                let path = Path::new(&left.path);
                if !path.exists() {
                    return Ok(());
                }
                item.file = format!(r"files\{number}");
                let to = folder.join(&item.file);
                note(item)?;
                match move_to(path, &to) {
                    Ok(Moved::Whole) => {}
                    Ok(Moved::Partly(why)) => {
                        if let Some(last) = list.items.last_mut() {
                            last.partial = true;
                        }
                        write(folder, list)?;
                        return Err(Error::new(why));
                    }
                    Err(e) => {
                        list.items.pop();
                        write(folder, list)?;
                        return Err(e);
                    }
                }
            }
            Kind::Key => {
                if !sys.has_key(&left.path) {
                    return Ok(());
                }
                item.file = format!("{number}.reg");
                export(&left.path, &folder.join(&item.file))?;
                note(item)?;
                sys.delete_key(&left.path)?;
            }
            Kind::Value => {
                let name = left.name.as_deref().unwrap_or_default();
                let state = sys.reg(&left.path, name)?;
                if !state.exists {
                    return Ok(());
                }
                item.kind_of_value = Some(match state.kind {
                    Some(system::Kind::String) => "String".into(),
                    Some(system::Kind::ExpandString) => "ExpandString".into(),
                    _ => return Err(Error::new("Está protegido.")),
                });
                item.value = state.value;
                note(item)?;
                sys.delete_reg(&left.path, name)?;
            }
            Kind::Service => {
                let key = service_key(&left.path);
                if !sys.has_key(&key) {
                    return Ok(());
                }
                item.file = format!("{number}.reg");
                export(&key, &folder.join(&item.file))?;
                note(item)?;
                sys.delete_service(&left.path)?;
            }
            Kind::Task => {
                let Some(xml) = sys.task_xml(&left.path)? else { return Ok(()) };
                item.file = format!("{number}.xml");
                let text: Vec<u8> = std::iter::once(0xFEFF)
                    .chain(xml.encode_utf16())
                    .flat_map(u16::to_le_bytes)
                    .collect();
                std::fs::write(folder.join(&item.file), text).map_err(failed)?;
                note(item)?;
                sys.delete_task(&left.path)?;
            }
        }
        Ok(())
    }

    /// Puts everything back. What cannot be, stays in the copy, and says why. The copy is only text: each thing has to be
    /// one that could have been taken away.
    pub fn put_back(&self, id: &str) -> Result<Back> {
        let folder = self.folder(id)?;
        let mut list = read(&folder).ok_or_else(|| Error::new("No se puede leer la copia."))?;
        let mut back = Back::default();
        let mut stay = Vec::new();
        // the folders before the registry that points to them
        for item in std::mem::take(&mut list.items).into_iter().rev() {
            match self.put_one(&item, &folder) {
                Ok(()) => back.reboot |= item.kind == "Service",
                Err(e) => {
                    back.stay.push(format!("{}: {}", item.path, e.message));
                    stay.push(item);
                }
            }
        }
        if stay.is_empty() {
            delete(&folder)?;
        } else {
            stay.reverse();
            list.items = stay;
            write(&folder, &list)?;
        }
        Ok(back)
    }

    fn put_one(&self, item: &Item, folder: &Path) -> Result<()> {
        let bad = || Error::new("La copia no es válida.");
        let kind = KINDS.iter().find(|(name, _)| *name == item.kind).ok_or_else(bad)?.1;
        let file = match kind {
            Kind::Folder | Kind::File => r"^files\\\d+$",
            Kind::Key | Kind::Service => r"^\d+\.reg$",
            Kind::Task => r"^\d+\.xml$",
            Kind::Value => "^$",
        };
        if !Regex::new(file).is_ok_and(|regex| regex.is_match(&item.file)) {
            return Err(bad());
        }
        let left = Left {
            kind,
            path: item.path.clone(),
            name: item.name.clone(),
            sure: Sure::Its,
            what: What::Folder,
            bytes: 0,
        };
        // the copies of 2.x have both sides together, and an administrator made them
        let is_ours = self.side == Side::Windows || self.limits.side(&left) == self.side;
        if !is_ours || !self.limits.can_go(&left, &[]) {
            return Err(Error::new("Está protegido."));
        }
        let from = folder.join(&item.file);
        let mut sys = RealSystem::new(Box::new(|_, _| {}));
        match kind {
            Kind::Folder | Kind::File => put_file(&from, Path::new(&item.path), item.partial),
            Kind::Key | Kind::Service => {
                let key =
                    if kind == Kind::Service { service_key(&item.path) } else { item.path.clone() };
                let text = text_of(&std::fs::read(&from).map_err(failed)?);
                if !only_writes(&text, &key) {
                    return Err(bad());
                }
                of_windows("reg.exe", &["import", &from.to_string_lossy()])
            }
            Kind::Value => {
                let kind = match item.kind_of_value.as_deref() {
                    Some("String") => system::Kind::String,
                    Some("ExpandString") => system::Kind::ExpandString,
                    _ => return Err(bad()),
                };
                let name = item.name.as_deref().filter(|name| !name.is_empty()).ok_or_else(bad)?;
                sys.set_reg(&item.path, name, &item.value, kind)
            }
            Kind::Task => {
                sys.register_task(&item.path, &text_of(&std::fs::read(&from).map_err(failed)?))
            }
        }
    }

    /// For good.
    pub fn forget(&self, id: &str) -> Result<()> {
        delete(&self.folder(id)?)
    }

    fn folder(&self, id: &str) -> Result<PathBuf> {
        let folder = self.root.join(id);
        if is_copy(id) && is_itself(&folder) {
            Ok(folder)
        } else {
            Err(Error::new("Esa copia ya no está."))
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Back {
    pub stay: Vec<String>,
    /// Windows only looks at the services when it starts.
    pub reboot: bool,
}

fn put_file(from: &Path, to: &Path, partial: bool) -> Result<()> {
    if !from.exists() {
        return Ok(());
    }
    if !to.exists() {
        if let Some(above) = to.parent().filter(|above| !above.exists()) {
            std::fs::create_dir_all(above).map_err(failed)?;
        }
        return match move_to(from, to)? {
            Moved::Whole => Ok(()),
            // it is in its place: what stays of the copy goes with it
            Moved::Partly(_) => Ok(()),
        };
    }
    if !(partial && from.is_dir() && to.is_dir()) {
        return Err(Error::new("Ya hay algo con ese nombre."));
    }
    match fill(from, to)? {
        0 => delete(from),
        _ => Err(Error::new("Algunos archivos han cambiado y siguen en la copia.")),
    }
}

/// First what keeps the files busy, and at the end its line in the list of programs.
fn in_order(all: &[Left]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|at| {
        let left = &all[*at];
        let kind = match left.kind {
            Kind::Task => 0,
            Kind::Service => 1,
            Kind::Value => 2,
            Kind::Key => 3,
            Kind::File => 4,
            Kind::Folder => 5,
        };
        (left.what == What::Entry, kind, std::cmp::Reverse(left.path.len()))
    });
    order
}

fn new_id(time: &str) -> String {
    let digits = |text: &str| text.chars().filter(char::is_ascii_digit).collect::<String>();
    let name = crate::link::new_pipe_name();
    format!("{}-{}-{}", digits(&time[..10]), digits(&time[11..]), &name[name.len() - 6..])
}

fn failed(e: std::io::Error) -> Error {
    Error { code: e.raw_os_error(), message: e.to_string() }
}

fn write(folder: &Path, list: &List) -> Result<()> {
    let text = serde_json::to_vec(list).map_err(|e| Error::new(e.to_string()))?;
    std::fs::write(folder.join(LIST), text).map_err(failed)
}

fn export(key: &str, file: &Path) -> Result<()> {
    of_windows("reg.exe", &["export", &key.replacen(":\\", "\\", 1), &file.to_string_lossy(), "/y"])
}

/// UTF-16 with its mark, or UTF-8.
fn text_of(bytes: &[u8]) -> String {
    match bytes.strip_prefix(b"\xFF\xFE") {
        Some(wide) => {
            let units: Vec<u16> =
                wide.as_chunks().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
            String::from_utf16_lossy(&units)
        }
        None => {
            let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            String::from_utf8_lossy(text).into_owned()
        }
    }
}

/// A file of the registry that writes only that key and what is under it, and deletes no key.
pub fn only_writes(text: &str, key: &str) -> bool {
    let whole = key
        .replacen(r"HKLM:\", r"HKEY_LOCAL_MACHINE\", 1)
        .replacen(r"HKCU:\", r"HKEY_CURRENT_USER\", 1)
        .to_lowercase();
    let mut keys = 0;
    for line in text.lines().map(str::trim).filter(|line| line.starts_with('[')) {
        let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) else {
            return false;
        };
        let name = name.to_lowercase();
        if name != whole && !name.starts_with(&format!("{whole}\\")) {
            return false;
        }
        keys += 1;
    }
    keys > 0
}
