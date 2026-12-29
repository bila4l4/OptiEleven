//! A Windows in memory, for tests.

use std::collections::{BTreeMap, HashSet};

use serde_json::json;

use crate::check::facts::From;
use crate::check::fixes::startup;
use crate::check::rules::DefenderJob;
use crate::clean::Junk;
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
}
