//! A Windows in memory, for tests.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use crate::check::facts::From;
use crate::check::fixes::startup;
use crate::check::rules::DefenderJob;
use crate::clean::Junk;
use crate::fps::Drawn;
use crate::fps::live::Rate;
use crate::fps::record::{Plan, Stage};
use crate::network::Adapter;
use crate::programs::copies::{Back, Copy, Taken};
use crate::programs::installed::{Program, Root};
use crate::programs::left::{Facts, Left};
use crate::programs::run::{Ended, How};
use crate::programs::winget::Outcome;
use crate::programs::{Change, Programs};
use crate::repair::{Ending, Going, Repair};
use crate::system::{
    Error, Kind, Level, RegState, Result, ServiceState, System, TaskState, decode, encode,
};

#[derive(Default)]
pub struct FakeSystem {
    /// (path, name) in lower case -> kind and bytes.
    pub reg: BTreeMap<(String, String), (Kind, Vec<u8>)>,
    pub services: BTreeMap<String, ServiceState>,
    pub tasks: BTreeMap<String, TaskState>,
    /// Changing any of these fails: `path\name`, the name of a service or a task.
    pub fail_on: HashSet<String>,
    /// Tasks that this account may not read.
    pub hidden: HashSet<String>,
    pub logged: Vec<(Level, String)>,
    pub plan: String,
    /// plan -> `group/setting` -> value.
    pub plans: BTreeMap<String, BTreeMap<String, u32>>,
    pub mode: String,
    pub hibernation: Option<bool>,
    pub memory_compression: Option<bool>,
    pub apps: Vec<String>,
    pub onedrive: bool,
    pub onedrive_block: Option<String>,
    pub restore_points: usize,
    pub defender: Vec<DefenderJob>,
    /// What there is to clean.
    pub junk: BTreeMap<Junk, u64>,
    pub repaired: Vec<Repair>,
    /// How they end. The rest find nothing wrong.
    pub endings: BTreeMap<Repair, Ending>,
    pub adapters: Vec<Adapter>,
    /// In lower case.
    pub running: BTreeSet<String>,
    /// The services that stop with each one.
    pub needing: BTreeMap<String, Vec<String>>,
    pub drawn: Vec<Drawn>,
    /// The seconds that a measure has. `None`: one and one.
    pub measures: Option<Plan>,
    /// How long each of them takes.
    pub second: Duration,
}

impl FakeSystem {
    pub fn add_service(&mut self, name: &str, start: i32, delayed: bool) {
        let state = ServiceState { name: name.into(), start, delayed };
        self.services.insert(name.to_lowercase(), state);
    }

    pub fn add_task(&mut self, path: &str, enabled: bool) {
        self.tasks.insert(path.to_lowercase(), TaskState { task: path.into(), enabled });
    }

    /// A program that opens with Windows, on or off.
    pub fn opens(&mut self, from: From, name: &str, on: bool) {
        if let Some(path) = from.key() {
            self.put(&path, name, json!(r"C:\OptiEleven\made-up.exe"), Kind::String);
        }
        if !on && let Some(tweak) = startup(from, name) {
            let off = &tweak.actions.reg[0];
            self.put(&off.path, name, off.value.clone(), off.kind);
        }
    }

    fn put(&mut self, path: &str, name: &str, value: serde_json::Value, kind: Kind) {
        let bytes = encode(&value, kind).expect("it is well made");
        self.reg.insert(key(path, name), (kind, bytes));
    }

    fn may_change(&self, what: &str) -> Result<()> {
        match self.fail_on.contains(what) {
            true => Err(Error::new(format!("acceso denegado: {what}"))),
            false => Ok(()),
        }
    }
}

fn key(path: &str, name: &str) -> (String, String) {
    (path.to_lowercase(), name.to_lowercase())
}

impl System for FakeSystem {
    fn reg(&self, path: &str, name: &str) -> Result<RegState> {
        let found = self.reg.get(&key(path, name));
        Ok(RegState {
            path: path.into(),
            name: name.into(),
            exists: found.is_some(),
            value: found.map_or(serde_json::Value::Null, |(kind, bytes)| decode(bytes, *kind)),
            kind: found.map(|(kind, _)| *kind),
        })
    }

    fn set_reg(
        &mut self,
        path: &str,
        name: &str,
        value: &serde_json::Value,
        kind: Kind,
    ) -> Result<()> {
        self.may_change(&format!("{path}\\{name}"))?;
        self.reg.insert(key(path, name), (kind, encode(value, kind)?));
        Ok(())
    }

    fn delete_reg(&mut self, path: &str, name: &str) -> Result<()> {
        self.may_change(&format!("{path}\\{name}"))?;
        self.reg.remove(&key(path, name));
        Ok(())
    }

    fn service(&self, name: &str) -> Result<Option<ServiceState>> {
        Ok(self.services.get(&name.to_lowercase()).cloned())
    }

    fn set_service(&mut self, name: &str, start: i32, delayed: bool) -> Result<()> {
        self.may_change(name)?;
        if let Some(service) = self.services.get_mut(&name.to_lowercase()) {
            service.start = start;
            // like Windows: only "automatic" touches it
            if start == 2 {
                service.delayed = delayed;
            }
        }
        Ok(())
    }

    fn task(&self, path: &str) -> Result<Option<TaskState>> {
        if self.hidden.contains(path) {
            return Err(Error { message: "Acceso denegado".into(), code: Some(5) });
        }
        Ok(self.tasks.get(&path.to_lowercase()).cloned())
    }

    fn set_task(&mut self, path: &str, enabled: bool) -> Result<()> {
        self.may_change(path)?;
        if let Some(task) = self.tasks.get_mut(&path.to_lowercase()) {
            task.enabled = enabled;
        }
        Ok(())
    }

    fn log(&mut self, level: Level, text: &str) {
        self.logged.push((level, text.into()));
    }

    fn delete_key(&mut self, path: &str) -> Result<()> {
        self.may_change(path)?;
        let (path, below) = (path.to_lowercase(), format!("{}\\", path.to_lowercase()));
        self.reg.retain(|(key, _), _| *key != path && !key.starts_with(&below));
        Ok(())
    }

    fn power_plan(&self) -> Result<String> {
        Ok(self.plan.clone())
    }

    fn has_power_plan(&self, plan: &str) -> bool {
        self.plans.contains_key(plan)
    }

    fn set_power_plan(&mut self, plan: &str) -> Result<()> {
        self.may_change(plan)?;
        if !self.has_power_plan(plan) {
            return Err(Error::new("no existe ese plan"));
        }
        self.plan = plan.into();
        Ok(())
    }

    fn delete_power_plan(&mut self, plan: &str) -> Result<()> {
        self.may_change(plan)?;
        if self.plan == plan {
            return Err(Error::new("es el plan activo"));
        }
        self.plans.remove(plan);
        Ok(())
    }

    fn power_setting(&self, plan: &str, group: &str, setting: &str) -> Result<Option<u32>> {
        Ok(self.plans.get(plan).and_then(|p| p.get(&format!("{group}/{setting}"))).copied())
    }

    fn set_power_setting(
        &mut self,
        plan: &str,
        group: &str,
        setting: &str,
        value: u32,
    ) -> Result<()> {
        self.may_change(setting)?;
        let plan = self.plans.get_mut(plan).ok_or_else(|| Error::new("no existe ese plan"))?;
        plan.insert(format!("{group}/{setting}"), value);
        Ok(())
    }

    fn power_mode(&self) -> Result<String> {
        Ok(self.mode.clone())
    }

    fn set_power_mode(&mut self, mode: &str) -> Result<()> {
        self.mode = mode.into();
        Ok(())
    }

    fn set_hibernation(&mut self, on: bool) -> Result<()> {
        self.hibernation = Some(on);
        let key = r"HKLM:\SYSTEM\CurrentControlSet\Control\Power";
        self.set_reg(key, "HibernateEnabled", &i32::from(on).into(), Kind::DWord)
    }

    fn set_memory_compression(&mut self, on: bool) -> Result<()> {
        self.memory_compression = Some(on);
        Ok(())
    }

    fn apps(&self) -> Result<Vec<String>> {
        Ok(self.apps.clone())
    }

    fn remove_apps(&mut self, names: &[&str]) -> Result<Vec<Error>> {
        let mut stay = Vec::new();
        for name in names {
            match self.may_change(name) {
                Ok(()) => self.apps.retain(|app| !app.eq_ignore_ascii_case(name)),
                Err(e) => stay.push(e),
            }
        }
        Ok(stay)
    }

    fn has_onedrive(&self) -> bool {
        self.onedrive
    }

    fn onedrive_block(&self) -> Option<String> {
        self.onedrive_block.clone()
    }

    fn remove_onedrive(&mut self) -> Result<()> {
        self.onedrive = false;
        Ok(())
    }

    fn restore_point(&mut self) -> Result<()> {
        self.may_change("restore point")?;
        self.restore_points += 1;
        Ok(())
    }

    fn defender(&mut self, job: DefenderJob) -> Result<()> {
        self.may_change("defender")?;
        self.defender.push(job);
        Ok(())
    }

    fn clean(&mut self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<u64> {
        self.may_change(&junk.id())?;
        let bytes = self.junk.remove(&junk).unwrap_or(0);
        gone(bytes / 2);
        gone(bytes);
        Ok(bytes)
    }

    fn repair(&mut self, repair: Repair, going: &mut dyn FnMut(Going)) -> Result<Ending> {
        self.may_change(&repair.id())?;
        going(Going { step: 1, steps: 1, percent: 50 });
        self.repaired.push(repair);
        Ok(self.endings.get(&repair).copied().unwrap_or(Ending::Nothing))
    }

    fn adapters(&self) -> Vec<Adapter> {
        self.adapters.clone()
    }

    fn set_dns(&mut self, guid: &str, servers: &[IpAddr]) -> Result<()> {
        self.may_change(guid)?;
        let one = self.adapters.iter_mut().find(|one| one.guid == guid);
        one.ok_or_else(|| Error::new("Ese adaptador no existe."))?.own = servers.into();
        Ok(())
    }

    fn is_running(&self, name: &str) -> bool {
        self.running.contains(&name.to_lowercase())
    }

    fn needing(&self, name: &str) -> Vec<String> {
        let all = self.needing.get(name).into_iter().flatten();
        all.filter(|one| self.is_running(one)).cloned().collect()
    }

    fn run_service(&mut self, name: &str, on: bool) -> Result<()> {
        self.may_change(name)?;
        let name = name.to_lowercase();
        if on {
            self.running.insert(name);
        } else {
            for one in self
                .needing
                .iter()
                .filter(|(of, _)| of.to_lowercase() == name)
                .flat_map(|(_, all)| all)
            {
                self.running.remove(&one.to_lowercase());
            }
            self.running.remove(&name);
        }
        Ok(())
    }

    fn measure(
        &mut self,
        stop: &AtomicBool,
        left: &mut dyn FnMut(Stage, u32),
    ) -> Result<Vec<Drawn>> {
        let plan = self.measures.unwrap_or(Plan { wait: 1, record: 1 });
        for (stage, all) in [(Stage::Wait, plan.wait), (Stage::Record, plan.record)] {
            for seconds in (1..=all).rev() {
                if stop.load(Relaxed) {
                    return Ok(Vec::new());
                }
                left(stage, seconds);
                std::thread::sleep(self.second);
            }
        }
        Ok(self.drawn.clone())
    }

    fn live(&mut self, stop: &AtomicBool, say: &mut dyn FnMut(Vec<Rate>)) -> Result<()> {
        while !stop.load(Relaxed) {
            say(self.drawn.iter().map(|one| Rate { process: one.process, fps: one.fps }).collect());
            std::thread::sleep(self.second);
        }
        Ok(())
    }
}

/// The programs of a made-up PC, on one side.
#[derive(Default)]
pub struct FakePrograms {
    pub all: Vec<Program>,
    /// What each one leaves, by the id of the program.
    pub left: BTreeMap<String, Vec<Left>>,
    /// What winget says. The rest go well.
    pub outcomes: BTreeMap<String, Outcome>,
    /// Their uninstaller is where the person can write.
    pub not_safe: HashSet<String>,
    /// The person closes the window of the uninstaller.
    pub stays: HashSet<String>,
    /// These cannot be taken away: they are open.
    pub busy: HashSet<String>,
    /// How long each thing takes.
    pub pace: Duration,
    pub gone: Mutex<HashSet<String>>,
    pub copied: Mutex<Vec<Copy>>,
    pub changed: Mutex<Vec<(Change, String)>>,
}

impl FakePrograms {
    fn copy(&self, copy: &str) -> Result<Copy> {
        let mut all = self.copied.lock().expect("nobody panics");
        let at = all.iter().position(|one| one.id == copy);
        at.map(|at| all.remove(at)).ok_or_else(|| Error::new("Esa copia ya no está."))
    }
}

/// The same one, for the window and for the administrator program.
impl Programs for Arc<FakePrograms> {
    fn change(&self, change: Change, id: &str) -> Outcome {
        (**self).change(change, id)
    }
    fn read(&self, root: Root, key: &str) -> Option<Program> {
        (**self).read(root, key)
    }
    fn facts(&self, program: &Program) -> Facts {
        (**self).facts(program)
    }
    fn is_safe(&self, program: &Program, how: How) -> bool {
        (**self).is_safe(program, how)
    }
    fn can(&self, program: &Program, how: How) -> bool {
        (**self).can(program, how)
    }
    fn uninstall(&self, program: &Program, how: How) -> Result<Ended> {
        (**self).uninstall(program, how)
    }
    fn find(&self, program: &Program, facts: &Facts) -> Vec<Left> {
        (**self).find(program, facts)
    }
    fn take(&self, name: &str, all: &[Left], facts: &Facts, said: &mut dyn FnMut(usize)) -> Taken {
        (**self).take(name, all, facts, said)
    }
    fn put_back(&self, copy: &str) -> Result<Back> {
        (**self).put_back(copy)
    }
    fn forget(&self, copy: &str) -> Result<()> {
        (**self).forget(copy)
    }
    fn copies(&self) -> Vec<Copy> {
        (**self).copies()
    }
}

impl Programs for FakePrograms {
    fn change(&self, change: Change, id: &str) -> Outcome {
        std::thread::sleep(self.pace * 3);
        self.changed.lock().expect("nobody panics").push((change, id.into()));
        self.outcomes.get(id).copied().unwrap_or(Outcome::Done)
    }

    fn read(&self, root: Root, key: &str) -> Option<Program> {
        let gone = self.gone.lock().expect("nobody panics");
        let is_one =
            |one: &&Program| one.root == root && one.key == key && !gone.contains(&one.id());
        self.all.iter().find(is_one).cloned()
    }

    fn facts(&self, program: &Program) -> Facts {
        Facts { folder: program.folder.clone(), ..Facts::default() }
    }

    fn is_safe(&self, program: &Program, _: How) -> bool {
        !self.not_safe.contains(&program.id())
    }

    fn can(&self, program: &Program, how: How) -> bool {
        !program.command.is_empty() && (how == How::ItsWindow || !program.quiet.is_empty())
    }

    fn uninstall(&self, program: &Program, _: How) -> Result<Ended> {
        std::thread::sleep(self.pace * 3);
        let id = program.id();
        let gone = !self.stays.contains(&id);
        if gone {
            self.gone.lock().expect("nobody panics").insert(id);
        }
        Ok(Ended { gone, reboot: false })
    }

    fn find(&self, program: &Program, _: &Facts) -> Vec<Left> {
        std::thread::sleep(self.pace * 2);
        self.left.get(&program.id()).cloned().unwrap_or_default()
    }

    fn take(&self, name: &str, all: &[Left], _: &Facts, said: &mut dyn FnMut(usize)) -> Taken {
        let mut taken = Taken::default();
        for (at, left) in all.iter().enumerate() {
            said(at);
            std::thread::sleep(self.pace / 3);
            if self.busy.contains(&left.path) {
                taken.stay.push((at, "Está en uso.".into()));
            } else {
                taken.gone.push(at);
            }
        }
        if !taken.gone.is_empty() {
            let mut copied = self.copied.lock().expect("nobody panics");
            let id = format!("20261229-{:06}-0a1b2c", 100_000 + copied.len());
            copied.push(Copy {
                id: id.clone(),
                program: name.into(),
                time: "2026-12-29T10:00:00".into(),
                things: taken.gone.len(),
                bytes: taken.gone.iter().map(|at| all[*at].bytes).sum(),
            });
            taken.copy = Some(id);
        }
        taken
    }

    fn put_back(&self, copy: &str) -> Result<Back> {
        self.copy(copy).map(|_| Back::default())
    }

    fn forget(&self, copy: &str) -> Result<()> {
        self.copy(copy).map(drop)
    }

    fn copies(&self) -> Vec<Copy> {
        self.copied.lock().expect("nobody panics").clone()
    }
}
