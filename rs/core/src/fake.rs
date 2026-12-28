//! A Windows in memory, for tests.

use std::collections::{BTreeMap, HashSet};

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
    pub logged: Vec<(Level, String)>,
}

impl FakeSystem {
    pub fn add_service(&mut self, name: &str, start: i32, delayed: bool) {
        let state = ServiceState { name: name.into(), start, delayed };
        self.services.insert(name.to_lowercase(), state);
    }

    pub fn add_task(&mut self, path: &str, enabled: bool) {
        self.tasks.insert(path.to_lowercase(), TaskState { task: path.into(), enabled });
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
}
