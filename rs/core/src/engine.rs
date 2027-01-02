//! Checks, applies and undoes tweaks.

use serde_json::Value;

use crate::catalog::{RegAction, StartType, Tweak};
use crate::history::{Entry, History};
use crate::store::{Backup, Store};
use crate::system::{
    Error, Level, RegState, Result, ServiceState, System, TaskState, as_text, same_value,
};
use crate::time;

/// One line of what changes, for the person and for the history.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Change {
    pub what: String,
    pub before: String,
    pub after: String,
}

/// What does not fit in the `.tweak.json`.
pub trait Special {
    /// None: it does not apply to this PC.
    fn check(&self, sys: &dyn System, backup: Option<&Backup>) -> Result<Option<bool>>;
    /// What undo will need, for `Backup::custom`.
    fn backup(&self, _sys: &dyn System) -> Result<Value> {
        Ok(Value::Null)
    }
    /// What it writes in `custom` is kept, even if it fails halfway.
    fn apply(&self, sys: &mut dyn System, custom: &mut Value) -> Result<()>;
    fn undo(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()>;
    fn changes(&self, _sys: &dyn System, _backup: Option<&Backup>, _undo: bool) -> Vec<Change> {
        Vec::new()
    }
}

pub struct Engine<'a> {
    pub sys: &'a mut dyn System,
    pub store: &'a mut Store,
    /// The program runs with another administrator account: what is only of one account is not touched.
    pub other_account: bool,
    /// Finds the special part by the file name in the `.tweak.json`.
    pub specials: fn(&str) -> Option<Box<dyn Special>>,
}

const OTHER_ACCOUNT: &str = "Es de tu cuenta de Windows, y OptiEleven está abierto con otra cuenta de administrador: desde aquí no se puede aplicar, deshacer ni comprobar.";

impl Engine<'_> {
    /// None: it does not apply to this PC, or cannot be known from this account.
    pub fn check(&self, t: &Tweak) -> Result<Option<bool>> {
        if self.other_account && t.per_user {
            return Ok(None); // it would read the settings of another account
        }
        if t.retired {
            // while there is something to undo, even if Windows changed part of it back
            return Ok(Some(self.store.has(&t.id)));
        }
        let mut checks = Vec::new();
        for r in &t.actions.reg {
            checks.push(same_value(&self.sys.reg(&r.path, &r.name)?, &r.value));
        }
        for s in &t.actions.services {
            if let Some(now) = self.sys.service(&s.name)? {
                checks.push(now.start == s.start.code());
            }
        }
        for task in &t.actions.tasks {
            match self.sys.task(task) {
                Ok(now) => checks.extend(now.map(|now| !now.enabled)),
                // the window has no administrator rights, and Windows hides some tasks: it goes by the rest
                Err(e) if e.is_denied() => {}
                Err(e) => return Err(e),
            }
        }
        if let Some(special) = self.special(t)? {
            checks.extend(special.check(self.sys, self.store.get(&t.id)?.as_ref())?);
        }
        Ok(if checks.is_empty() { None } else { Some(checks.into_iter().all(|ok| ok)) })
    }

    /// What will change; what stays the same is left out.
    pub fn changes(&self, t: &Tweak, undo: bool) -> Result<Vec<Change>> {
        if self.other_account && t.per_user {
            return Ok(Vec::new());
        }
        let copy = self.store.get(&t.id)?;
        // what only an old version changed counts if this copy has it
        let old = copy.as_ref().filter(|_| undo);
        let mut changes = Vec::new();
        let mut add = |what: String, before: String, after: String| {
            if before.to_lowercase() != after.to_lowercase() {
                changes.push(Change { what, before, after });
            }
        };

        let old_reg =
            t.undo_only.reg.iter().filter(|r| old.is_some_and(|b| find_reg(b, r).is_some()));
        for r in t.actions.reg.iter().chain(old_reg) {
            let value =
                |value: &Value| format!("{} ({:?})", as_text(value).unwrap_or_default(), r.kind);
            let after = match (undo, copy.as_ref().and_then(|b| find_reg(b, r)), &r.default) {
                (false, ..) => value(&r.value),
                (true, Some(state), _) => reg_text(state),
                (true, None, Some(default)) => value(default),
                (true, None, None) => MISSING.into(),
            };
            let what = format!("{}\\{}", short_key(&r.path), r.name);
            add(what, reg_text(&self.sys.reg(&r.path, &r.name)?), after);
        }

        let old_services = t
            .undo_only
            .services
            .iter()
            .filter(|s| old.is_some_and(|b| find_service(b, &s.name).is_some()));
        for s in t.actions.services.iter().chain(old_services) {
            let Some(now) = self.sys.service(&s.name)? else { continue };
            let after = match (undo, copy.as_ref().and_then(|b| find_service(b, &s.name))) {
                (false, _) => start_text(s.start.code(), false),
                (true, Some(state)) => start_text(state.start, state.delayed),
                (true, None) => start_text(s.default.code(), s.default == StartType::Delayed),
            };
            add(
                format!("servicio {}", s.name),
                start_text(now.start, now.delayed).into(),
                after.into(),
            );
        }

        let old_tasks =
            t.undo_only.tasks.iter().filter(|x| old.is_some_and(|b| find_task(b, x).is_some()));
        for task in t.actions.tasks.iter().chain(old_tasks) {
            let text = |on: bool| if on { "activa" } else { "desactivada" }.to_string();
            let now = match self.sys.task(task) {
                Ok(Some(now)) => text(now.enabled),
                Ok(None) => continue,
                Err(e) if e.is_denied() => "?".into(),
                Err(e) => return Err(e),
            };
            let was_off =
                copy.as_ref().and_then(|b| find_task(b, task)).is_some_and(|s| !s.enabled);
            let name = task.strip_prefix(r"\Microsoft\Windows\").unwrap_or(task);
            add(format!("tarea {name}"), now, text(undo && !was_off));
        }

        if let Some(special) = self.special(t)? {
            for c in special.changes(self.sys, copy.as_ref(), undo) {
                add(c.what, c.before, c.after);
            }
        }
        Ok(changes)
    }

    /// Nothing changes until its copy is on the disk. A copy that is already there is never replaced: after a failure
    /// halfway, it is the only one with the original values.
    pub fn apply(&mut self, t: &Tweak) -> Result<()> {
        if self.other_account && t.per_user {
            return Err(Error::new(OTHER_ACCOUNT));
        }
        if t.retired {
            let name = t.name.0.get("es").unwrap_or(&t.id);
            return Err(Error::new(format!("Retirado, no se aplica: {name}")));
        }
        let special = self.special(t)?;
        // another program may have applied it since: its copy is the good one
        self.store.refresh()?;
        let mut copy = match self.store.get(&t.id)? {
            Some(copy) => self.complete(t, copy)?,
            None => {
                let copy = self.now(t, special.as_deref())?;
                if t.reversible { self.store.save_first(&t.id, copy)? } else { copy }
            }
        };
        for r in &t.actions.reg {
            self.sys.set_reg(&r.path, &r.name, &r.value, r.kind)?;
        }
        for s in &t.actions.services {
            self.sys.set_service(&s.name, s.start.code(), s.start == StartType::Delayed)?;
        }
        for task in &t.actions.tasks {
            self.sys.set_task(task, false)?;
        }
        if let Some(special) = special {
            let result = special.apply(self.sys, &mut copy.custom);
            let kept = self.keep(t, &copy);
            result.and(kept)?;
        }
        Ok(())
    }

    /// Puts back only what this tweak can change; anything else in the copy (edited by hand, or by someone else) is
    /// skipped. If something fails, the copy stays.
    pub fn undo(&mut self, t: &Tweak) -> Result<()> {
        if self.other_account && t.per_user {
            return Err(Error::new(OTHER_ACCOUNT));
        }
        let special = self.special(t)?;
        self.store.refresh()?;
        let copy = self.store.get(&t.id)?;
        if let (None, Some(why)) = (&copy, &self.store.lost) {
            return Err(Error::new(why.as_str()));
        }
        if let Some(special) = special {
            special.undo(self.sys, copy.as_ref())?;
        }
        if !t.reversible {
            return Ok(()); // only its special part cleans what it can
        }
        match copy {
            Some(copy) => {
                self.put_back(t, &copy)?;
                self.store.remove(&t.id)
            }
            // applied outside the app: back to what Windows brings
            None => self.windows_defaults(t),
        }
    }

    fn special(&self, t: &Tweak) -> Result<Option<Box<dyn Special>>> {
        let Some(file) = &t.special else { return Ok(None) };
        match (self.specials)(file) {
            Some(special) => Ok(Some(special)),
            None => Err(Error::new(format!("Esta versión no conoce {file}"))),
        }
    }

    fn keep(&mut self, t: &Tweak, copy: &Backup) -> Result<()> {
        if t.reversible { self.store.save(&t.id, copy) } else { Ok(()) }
    }

    /// A new version can change more than the one that made the copy: what is missing in it has not been changed yet.
    fn complete(&mut self, t: &Tweak, mut copy: Backup) -> Result<Backup> {
        let now = self.now(t, None)?;
        let count = |b: &Backup| b.reg.len() + b.services.len() + b.tasks.len();
        let before = count(&copy);
        for state in now.reg {
            if !copy.reg.iter().any(|s| same(&s.path, &state.path) && same(&s.name, &state.name)) {
                copy.reg.push(state);
            }
        }
        for state in now.services {
            if find_service(&copy, &state.name).is_none() {
                copy.services.push(state);
            }
        }
        for state in now.tasks {
            if find_task(&copy, &state.task).is_none() {
                copy.tasks.push(state);
            }
        }
        if count(&copy) > before {
            self.keep(t, &copy)?;
        }
        Ok(copy)
    }

    fn now(&self, t: &Tweak, special: Option<&dyn Special>) -> Result<Backup> {
        let mut copy = Backup { time: time::now(), ..Backup::default() };
        for r in &t.actions.reg {
            copy.reg.push(self.sys.reg(&r.path, &r.name)?);
        }
        for s in &t.actions.services {
            copy.services.extend(self.sys.service(&s.name)?);
        }
        for task in &t.actions.tasks {
            copy.tasks.extend(self.sys.task(task)?);
        }
        if let Some(special) = special {
            copy.custom = special.backup(self.sys)?;
        }
        Ok(copy)
    }

    fn put_back(&mut self, t: &Tweak, copy: &Backup) -> Result<()> {
        for state in &copy.reg {
            let mut own = t.actions.reg.iter().chain(&t.undo_only.reg);
            if !own.any(|r| same(&r.path, &state.path) && same(&r.name, &state.name)) {
                self.skip(&format!("{}\\{}", state.path, state.name));
                continue;
            }
            match state.kind {
                Some(kind) if state.exists => {
                    self.sys.set_reg(&state.path, &state.name, &state.value, kind)?;
                }
                _ => self.sys.delete_reg(&state.path, &state.name)?,
            }
        }
        for state in &copy.services {
            let mut own = t.actions.services.iter().chain(&t.undo_only.services);
            if !own.any(|s| same(&s.name, &state.name)) {
                self.skip(&format!("el servicio {}", state.name));
            } else if (2..=4).contains(&state.start) {
                self.sys.set_service(&state.name, state.start, state.delayed)?;
            }
        }
        for state in &copy.tasks {
            let mut own = t.actions.tasks.iter().chain(&t.undo_only.tasks);
            if !own.any(|task| same(task, &state.task)) {
                self.skip(&format!("la tarea {}", state.task));
            } else if state.enabled {
                self.sys.set_task(&state.task, true)?;
            }
        }
        Ok(())
    }

    fn skip(&mut self, what: &str) {
        let text = format!("Copia de deshacer: se ignora {what}, que este ajuste no cambia");
        self.sys.log(Level::Warn, &text);
    }

    fn windows_defaults(&mut self, t: &Tweak) -> Result<()> {
        for r in &t.actions.reg {
            match &r.default {
                Some(value) => self.sys.set_reg(&r.path, &r.name, value, r.kind)?,
                None => self.sys.delete_reg(&r.path, &r.name)?,
            }
        }
        for s in &t.actions.services {
            self.sys.set_service(&s.name, s.default.code(), s.default == StartType::Delayed)?;
        }
        for task in &t.actions.tasks {
            self.sys.set_task(task, true)?;
        }
        Ok(())
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn find_reg<'a>(copy: &'a Backup, r: &RegAction) -> Option<&'a RegState> {
    copy.reg.iter().find(|s| same(&s.path, &r.path) && same(&s.name, &r.name))
}

fn find_service<'a>(copy: &'a Backup, name: &str) -> Option<&'a ServiceState> {
    copy.services.iter().find(|s| same(&s.name, name))
}

fn find_task<'a>(copy: &'a Backup, task: &str) -> Option<&'a TaskState> {
    copy.tasks.iter().find(|s| same(&s.task, task))
}

const MISSING: &str = "(no existe)";

/// A value as the list of changes shows it: `5 (DWord)`.
pub fn reg_text(state: &RegState) -> String {
    match state.kind {
        Some(kind) if state.exists => {
            format!("{} ({kind:?})", as_text(&state.value).unwrap_or_default())
        }
        _ => MISSING.into(),
    }
}

fn start_text(start: i32, delayed: bool) -> &'static str {
    match start {
        2 if delayed => "auto (retrasado)",
        2 => "auto",
        3 => "manual",
        4 => "disabled",
        _ => "",
    }
}

/// Shorter, to fit in a line.
pub fn short_key(path: &str) -> String {
    const SHORT: [(&str, &str); 7] = [
        (r"HKLM:\SOFTWARE\Policies\Microsoft\", r"HKLM\Policies\"),
        (r"HKCU:\Software\Policies\Microsoft\", r"HKCU\Policies\"),
        (r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\", r"HKLM\...\CurrentVersion\"),
        (r"HKCU:\Software\Microsoft\Windows\CurrentVersion\", r"HKCU\...\CurrentVersion\"),
        (r"HKLM:\SYSTEM\CurrentControlSet\", r"HKLM\SYSTEM\CCS\"),
        ("HKLM:", "HKLM"),
        ("HKCU:", "HKCU"),
    ];
    for (long, short) in SHORT {
        if path.get(..long.len()).is_some_and(|start| start.eq_ignore_ascii_case(long)) {
            return format!("{short}{}", &path[long.len()..]);
        }
    }
    path.into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Apply,
    Undo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Changed,
    AlreadyThere,
    /// Nothing comes back from here, for example a removed app.
    CannotUndo,
}

#[derive(Debug)]
pub struct Outcome {
    pub id: String,
    pub result: Result<Done>,
    /// It needs a restart to work.
    pub reboot: bool,
}

/// Several, one after another. One that fails does not stop the rest. `step` is called before each one.
/// `ids` that are not in the catalogue are left out.
pub fn run(
    engine: &mut Engine,
    history: &History,
    catalog: &[Tweak],
    ids: &[&str],
    mode: Mode,
    step: &mut dyn FnMut(usize, &Tweak),
) -> Vec<Outcome> {
    let mut outcomes = Vec::new();
    let tweaks = ids.iter().filter_map(|id| catalog.iter().find(|t| t.id == *id));
    for (i, t) in tweaks.enumerate() {
        step(i, t);
        let mut result = logged(engine, history, t, mode);
        if t.id == "app-xbox"
            && let Some(notice) = catalog.iter().find(|t| t.id == "app-xbox-popup")
        {
            result = with_notice(engine, history, notice, mode, result);
        }
        let reboot = t.reboot && result == Ok(Done::Changed);
        outcomes.push(Outcome { id: t.id.clone(), result, reboot });
    }
    outcomes
}

/// All that `run` would change with this tweak, for the person to see before.
pub fn all_changes(
    engine: &Engine,
    catalog: &[Tweak],
    t: &Tweak,
    mode: Mode,
) -> Result<Vec<Change>> {
    let mut changes = engine.changes(t, mode == Mode::Undo)?;
    if let Some(notice) = catalog.iter().find(|n| t.id == "app-xbox" && n.id == "app-xbox-popup")
        && (mode == Mode::Apply || engine.store.has(&notice.id))
    {
        changes.extend(engine.changes(notice, mode == Mode::Undo)?);
    }
    Ok(changes)
}

/// Without Game Bar, Windows asks for an app to open `ms-gamingoverlay` when a game starts, unless capture is off. That is a
/// tweak of its own, because the removed apps have no undo copy, and it comes and goes with them.
fn with_notice(
    engine: &mut Engine,
    history: &History,
    notice: &Tweak,
    mode: Mode,
    result: Result<Done>,
) -> Result<Done> {
    match mode {
        Mode::Undo if engine.store.has(&notice.id) => {
            logged(engine, history, notice, mode).and(result)
        }
        // also if another of the apps stays: what matters is whether Game Bar went
        Mode::Apply if result != Ok(Done::AlreadyThere) && !has_game_bar(engine.sys) => {
            if let Err(e) = logged(engine, history, notice, mode) {
                // the apps are already gone: this is a warning, not a failed removal
                let text = format!("No se pudo evitar el aviso de ms-gamingoverlay: {}", e.message);
                engine.sys.log(Level::Warn, &text);
            }
            result
        }
        _ => result,
    }
}

/// Not being able to know counts as having it.
fn has_game_bar(sys: &dyn System) -> bool {
    sys.apps().map_or(true, |apps| {
        apps.iter().any(|app| app.eq_ignore_ascii_case("Microsoft.XboxGamingOverlay"))
    })
}

fn logged(engine: &mut Engine, history: &History, t: &Tweak, mode: Mode) -> Result<Done> {
    let mut changes = Vec::new();
    let result = one(engine, t, mode, &mut changes);
    if !matches!(result, Ok(Done::AlreadyThere | Done::CannotUndo)) {
        history.add(&Entry {
            time: time::now(),
            source: "tweak".into(),
            action: if mode == Mode::Apply { "apply" } else { "revert" }.into(),
            id: t.id.clone(),
            text: String::new(),
            ok: result.is_ok(),
            error: result.as_ref().err().map(|e| e.message.clone()),
            changes,
            sent: None,
        });
    }
    result
}

fn one(engine: &mut Engine, t: &Tweak, mode: Mode, changes: &mut Vec<Change>) -> Result<Done> {
    let undo = mode == Mode::Undo;
    if !undo && engine.check(t)? == Some(true) {
        return Ok(Done::AlreadyThere);
    }
    // only for the history: not being able to list them does not stop the change
    *changes = engine.changes(t, undo).unwrap_or_default();
    if undo {
        engine.undo(t)?;
        return Ok(if t.reversible { Done::Changed } else { Done::CannotUndo });
    }
    engine.apply(t)?;
    Ok(Done::Changed)
}
