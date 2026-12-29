//! The fixes that need the administrator program. There are only these, and it checks each one again by itself.

use std::path::{Path, PathBuf};

use serde_json::json;

use super::facts::From;
use super::rules::DefenderJob;
use super::startup;
use crate::catalog::{Actions, RegAction, Risk, Text, Tweak};
use crate::system::{Kind, System};

/// How the id of a program that opens with Windows starts: `startup|user|Name`.
pub const STARTUP: &str = "startup|";
pub const DEFENDER: &str = "defender|";

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

impl From {
    const ALL: [Self; 5] =
        [Self::User, Self::Machine, Self::Machine32, Self::UserFolder, Self::MachineFolder];

    fn word(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Machine => "machine",
            Self::Machine32 => "machine32",
            Self::UserFolder => "user-folder",
            Self::MachineFolder => "machine-folder",
        }
    }

    /// Where the commands are, for the ones of the registry.
    pub fn key(self) -> Option<String> {
        Some(match self {
            Self::User => format!(r"HKCU:\{RUN}"),
            Self::Machine => format!(r"HKLM:\{RUN}"),
            Self::Machine32 => format!(r"HKLM:\{RUN_32}"),
            Self::UserFolder | Self::MachineFolder => return None,
        })
    }

    /// Where the Task Manager writes which ones the person turned off.
    fn approved(self) -> String {
        let (root, name) = match self {
            Self::User => ("HKCU", "Run"),
            Self::Machine => ("HKLM", "Run"),
            Self::Machine32 => ("HKLM", "Run32"),
            Self::UserFolder => ("HKCU", "StartupFolder"),
            Self::MachineFolder => ("HKLM", "StartupFolder"),
        };
        format!(r"{root}:\{APPROVED}\{name}")
    }
}

pub fn startup_id(from: From, name: &str) -> String {
    format!("{STARTUP}{}|{name}", from.word())
}

pub fn startup_of(id: &str) -> Option<(From, &str)> {
    let (from, name) = id.strip_prefix(STARTUP)?.split_once('|')?;
    Some((From::ALL.into_iter().find(|one| one.word() == from)?, name))
}

pub fn defender_id(job: DefenderJob) -> &'static str {
    match job {
        DefenderJob::On => "defender|on",
        DefenderJob::Update => "defender|update",
        DefenderJob::Scan => "defender|scan",
    }
}

pub fn defender_of(id: &str) -> Option<DefenderJob> {
    let all = [DefenderJob::On, DefenderJob::Update, DefenderJob::Scan];
    all.into_iter().find(|job| defender_id(*job) == id)
}

/// Stopping a program from opening with Windows, as a tweak: with its undo copy and its line in the history. It is what the
/// Task Manager writes, so it can be turned on there too.
pub fn startup(from: From, name: &str) -> Option<Tweak> {
    const LONGEST: usize = 16_383;
    from.key()?;
    if name.is_empty() || name.contains('\0') || name.encode_utf16().count() > LONGEST {
        return None;
    }
    let shown = super::rules::clean(name);
    let text = |text: String| Text([("es".to_string(), text)].into());
    Some(Tweak {
        id: startup_id(from, name),
        category: "Inicio".into(),
        order: 0,
        risk: Risk::Safe,
        name: text(format!("Ya no se abre con Windows: {shown}")),
        summary: Text::default(),
        details: None,
        keywords: Vec::new(),
        presets: Vec::new(),
        reboot: false,
        reversible: true,
        retired: false,
        retired_why: None,
        per_user: from == From::User,
        actions: Actions {
            reg: vec![RegAction {
                path: from.approved(),
                name: name.into(),
                value: json!([3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
                kind: Kind::Binary,
                default: None,
            }],
            ..Actions::default()
        },
        undo_only: Actions::default(),
        special: None,
    })
}

pub(super) fn is_on(sys: &dyn System, from: From, name: &str) -> bool {
    let approved = sys.reg(&from.approved(), name).ok().map(|state| state.value);
    let bytes = approved.as_ref().and_then(|value| value.as_array());
    let bytes = bytes.into_iter().flatten().filter_map(|byte| u8::try_from(byte.as_u64()?).ok());
    !startup::is_off(&bytes.collect::<Vec<_>>())
}

/// The program that one of the registry opens. `None`: it is not there, or it is not a path.
pub(super) fn program(sys: &dyn System, from: From, name: &str) -> Option<PathBuf> {
    let command = sys.reg(&from.key()?, name).ok()?.value.as_str()?.to_string();
    Some(PathBuf::from(startup::program(&super::state::expand(&command))?))
}

/// Windows opens it when it starts, and its program is not there any more.
pub fn is_dead(sys: &dyn System, from: From, name: &str, exists: &dyn Fn(&Path) -> bool) -> bool {
    is_on(sys, from, name)
        && program(sys, from, name).is_some_and(|program| startup::is_gone(&program, exists))
}
