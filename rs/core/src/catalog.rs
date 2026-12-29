//! The tweaks, read from the `.tweak.json` files.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::system::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    Safe,
    Moderate,
    Advanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum StartType {
    Auto,
    Delayed,
    Manual,
    Disabled,
}

impl StartType {
    /// The number that Windows keeps. "Delayed" is automatic with something more.
    pub fn code(self) -> i32 {
        match self {
            Self::Auto | Self::Delayed => 2,
            Self::Manual => 3,
            Self::Disabled => 4,
        }
    }
}

/// A text in every language: "es" -> "Telemetría mínima".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Text(pub BTreeMap<String, String>);

#[derive(Clone, Debug)]
pub struct RegAction {
    pub path: String,
    pub name: String,
    pub value: serde_json::Value,
    pub kind: Kind,
    /// What Windows has, to go back to when there is no undo copy. None: the value is deleted.
    pub default: Option<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct ServiceAction {
    pub name: String,
    pub start: StartType,
    pub default: StartType,
}

#[derive(Clone, Debug, Default)]
pub struct Actions {
    pub reg: Vec<RegAction>,
    pub services: Vec<ServiceAction>,
    pub tasks: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Tweak {
    pub id: String,
    pub category: String,
    pub order: i32,
    pub risk: Risk,
    pub name: Text,
    pub summary: Text,
    pub details: Option<Text>,
    pub keywords: Vec<String>,
    pub presets: Vec<String>,
    pub reboot: bool,
    pub reversible: bool,
    /// It no longer earns its place: only who has it applied sees it, to undo it.
    pub retired: bool,
    pub retired_why: Option<Text>,
    /// It changes something that is only of one account.
    pub per_user: bool,
    pub actions: Actions,
    /// An older version changed it and this one doesn't. A copy from then still puts it back.
    pub undo_only: Actions,
    /// The file name of what doesn't fit in the `.json`.
    pub special: Option<String>,
}

/// One thing that a tweak changes, for who wants to know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    /// `key\name = value`.
    Registry(String),
    Service(String, StartType),
    /// A scheduled one, that stops running.
    Task(String),
    /// It has steps that depend on the PC.
    More,
}

impl Tweak {
    pub fn technical(&self) -> Vec<Detail> {
        /// A list of bytes says nothing to anybody after the first ones.
        const LONGEST: usize = 48;
        let value = |value: &serde_json::Value| {
            let text = value.as_str().map_or_else(|| value.to_string(), str::to_string);
            if text.chars().count() > LONGEST {
                text.chars().take(LONGEST).chain(['…']).collect()
            } else {
                text
            }
        };
        let Actions { reg, services, tasks } = &self.actions;
        let reg = reg
            .iter()
            .map(|a| Detail::Registry(format!(r"{}\{} = {}", a.path, a.name, value(&a.value))));
        let services = services.iter().map(|a| Detail::Service(a.name.clone(), a.start));
        let tasks = tasks.iter().cloned().map(Detail::Task);
        let more = self.special.iter().map(|_| Detail::More);
        reg.chain(services).chain(tasks).chain(more).collect()
    }
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub tweaks: Vec<Tweak>,
    /// The files left out, and why.
    pub problems: Vec<String>,
}

/// The scripts that change something of one account; for the rest, the keys say it.
const PER_USER_SPECIALS: [&str; 4] = ["app-onedrive", "app-xbox", "ui-context", "game-windowed"];

#[derive(Deserialize)]
struct RawTweak {
    id: String,
    category: String,
    order: i32,
    name: Text,
    summary: Text,
    details: Option<Text>,
    #[serde(default)]
    keywords: Vec<String>,
    risk: Risk,
    presets: Vec<String>,
    #[serde(default)]
    reboot: bool,
    reversible: bool,
    #[serde(default)]
    retired: bool,
    #[serde(rename = "retiredWhy")]
    retired_why: Option<Text>,
    actions: Vec<RawAction>,
    script: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawAction {
    Reg {
        registry: String,
        name: String,
        value: serde_json::Value,
        #[serde(rename = "type")]
        kind: Kind,
        default: Option<serde_json::Value>,
        #[serde(default, rename = "undoOnly")]
        undo_only: bool,
    },
    Service {
        service: String,
        startup: StartType,
        default: StartType,
        #[serde(default, rename = "undoOnly")]
        undo_only: bool,
    },
    Task {
        task: String,
        #[serde(default, rename = "undoOnly")]
        undo_only: bool,
    },
}

/// Reads every `.tweak.json` below `dir`. A bad file is left out and does not stop the rest.
pub fn load(dir: &Path) -> Catalog {
    let mut files = Vec::new();
    let mut problems = Vec::new();
    find_files(dir, &mut files, &mut problems);
    files.sort();
    let texts = files.iter().map(|file| {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        (name, std::fs::read_to_string(file).map_err(|e| e.to_string()))
    });
    let mut catalog = from_texts(texts);
    problems.append(&mut catalog.problems);
    Catalog { problems, ..catalog }
}

/// The tweaks that are inside this program.
pub fn built_in() -> Catalog {
    let files: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/tweaks.rs"));
    from_texts(files.iter().map(|(name, text)| (name.to_string(), Ok(text.to_string()))))
}

fn from_texts(files: impl Iterator<Item = (String, Result<String, String>)>) -> Catalog {
    let mut catalog = Catalog::default();
    let mut seen = HashSet::new();
    for (name, text) in files {
        let tweak = text.and_then(|text| read(&text)).and_then(|t| {
            if seen.insert(t.id.clone()) { Ok(t) } else { Err(format!("id repetido: {}", t.id)) }
        });
        match tweak {
            Ok(t) => catalog.tweaks.push(t),
            Err(why) => catalog.problems.push(format!("{name}: {why}")),
        }
    }
    catalog.tweaks.sort_by_key(|t| t.order);
    catalog
}

fn find_files(dir: &Path, files: &mut Vec<PathBuf>, problems: &mut Vec<String>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return problems.push(format!("{}: {e}", dir.display())),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            find_files(&path, files, problems);
        } else if path.to_string_lossy().ends_with(".tweak.json") {
            files.push(path);
        }
    }
}

fn read(text: &str) -> Result<Tweak, String> {
    let raw: RawTweak =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    if let Some(script) = raw.script.as_deref().filter(|s| !is_plain_script(s)) {
        return Err(format!("script no válido: {script}"));
    }
    let (mut actions, mut undo_only) = (Actions::default(), Actions::default());
    for action in raw.actions {
        match action {
            RawAction::Reg { registry, name, value, kind, default, undo_only: old } => {
                let to = if old { &mut undo_only } else { &mut actions };
                to.reg.push(RegAction { path: registry, name, value, kind, default });
            }
            RawAction::Service { service, startup, default, undo_only: old } => {
                let to = if old { &mut undo_only } else { &mut actions };
                to.services.push(ServiceAction { name: service, start: startup, default });
            }
            RawAction::Task { task, undo_only: old } => {
                if old { &mut undo_only } else { &mut actions }.tasks.push(task);
            }
        }
    }
    let per_user = PER_USER_SPECIALS.contains(&raw.id.as_str())
        || actions.reg.iter().any(|r| r.path.to_ascii_uppercase().starts_with("HKCU:"));
    Ok(Tweak {
        id: raw.id,
        category: raw.category,
        order: raw.order,
        risk: raw.risk,
        name: raw.name,
        summary: raw.summary,
        details: raw.details,
        keywords: raw.keywords,
        presets: raw.presets,
        reboot: raw.reboot,
        reversible: raw.reversible,
        retired: raw.retired,
        retired_why: raw.retired_why,
        per_user,
        actions,
        undo_only,
        special: raw.script,
    })
}

/// Only a file next to the `.json`: no folders.
fn is_plain_script(name: &str) -> bool {
    name.ends_with(".ps1")
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
}
