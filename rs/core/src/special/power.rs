//! Power plans, the power mode and hibernation.

use serde_json::{Value, json};

use super::{only_undo, saved};
use crate::engine::{Change, Special};
use crate::store::Backup;
use crate::system::{Level, Result, System};

/// A setting of the active plan, while plugged in.
pub struct Setting {
    group: &'static str,
    setting: &'static str,
    value: u32,
    /// What Windows brings.
    default: u32,
}

pub const PCIE: Setting = Setting {
    group: "501a4d13-42af-4429-9fd1-a8218c268e20",
    setting: "ee12f906-d277-404b-b6da-e5fa1a576df5",
    value: 0,
    default: 1,
};
pub const USB: Setting = Setting {
    group: "2a737441-1930-4402-8d77-b2bebba308a3",
    setting: "48e6b7a6-50f5-4782-a5d4-53bb8f07e226",
    value: 0,
    default: 1,
};
pub const CORES: Setting = Setting {
    group: "54533251-82be-4824-96c1-47b60b740d00",
    setting: "0cc5b647-c1df-4637-891a-dec35c318583",
    value: 100,
    default: 10,
};

impl Setting {
    fn previous(&self, backup: Option<&Backup>) -> u32 {
        let previous = backup.and_then(|b| b.custom.get("Prev")).and_then(Value::as_u64);
        previous.and_then(|value| value.try_into().ok()).unwrap_or(self.default)
    }

    fn now(&self, sys: &dyn System) -> Result<Option<u32>> {
        sys.power_setting(&sys.power_plan()?, self.group, self.setting)
    }
}

impl Special for Setting {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(self.now(sys)?.map(|now| now == self.value))
    }

    fn backup(&self, sys: &dyn System) -> Result<Value> {
        Ok(json!({ "Prev": self.now(sys)?, "Scheme": sys.power_plan()? }))
    }

    fn apply(&self, sys: &mut dyn System, _: &mut Value) -> Result<()> {
        let plan = sys.power_plan()?;
        sys.set_power_setting(&plan, self.group, self.setting, self.value)
    }

    /// In the plan it was changed in, if it is still there, and in the active one.
    fn undo(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()> {
        let previous = self.previous(backup);
        let active = sys.power_plan()?;
        if let Some(plan) = saved(backup, "Scheme")
            && !plan.eq_ignore_ascii_case(&active)
            && sys.has_power_plan(plan)
        {
            sys.set_power_setting(plan, self.group, self.setting, previous)?;
        }
        sys.set_power_setting(&active, self.group, self.setting, previous)
    }

    fn changes(&self, sys: &dyn System, backup: Option<&Backup>, undo: bool) -> Vec<Change> {
        let after = if undo { self.previous(backup) } else { self.value };
        vec![Change {
            what: format!("powercfg AC {}/{}", &self.group[..8], &self.setting[..8]),
            before: self.now(sys).ok().flatten().map_or("?".into(), |now| now.to_string()),
            after: after.to_string(),
        }]
    }
}

/// "Power mode" in Settings: best performance.
pub struct Mode;

pub const BEST_PERFORMANCE: &str = "ded574b5-45a0-4f42-8737-46345c09c238";
const BALANCED_MODE: &str = "00000000-0000-0000-0000-000000000000";

fn mode_name(mode: &str) -> &str {
    match mode {
        BEST_PERFORMANCE => "máximo rendimiento",
        BALANCED_MODE => "equilibrado",
        "961cc777-2547-4f9d-8174-7d86181b8a7a" => "máxima eficiencia",
        other => other,
    }
}

impl Special for Mode {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(sys.power_mode()? == BEST_PERFORMANCE))
    }

    fn backup(&self, sys: &dyn System) -> Result<Value> {
        Ok(json!({ "Prev": sys.power_mode()? }))
    }

    fn apply(&self, sys: &mut dyn System, _: &mut Value) -> Result<()> {
        sys.set_power_mode(BEST_PERFORMANCE)
    }

    fn undo(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()> {
        sys.set_power_mode(saved(backup, "Prev").unwrap_or(BALANCED_MODE))
    }

    fn changes(&self, sys: &dyn System, backup: Option<&Backup>, undo: bool) -> Vec<Change> {
        let after =
            if undo { saved(backup, "Prev").unwrap_or(BALANCED_MODE) } else { BEST_PERFORMANCE };
        vec![Change {
            what: "modo de energía".into(),
            before: sys.power_mode().map_or("?".into(), |mode| mode_name(&mode).into()),
            after: mode_name(after).into(),
        }]
    }
}

/// Retired: a copy of the "Ultimate performance" plan. Undo goes back to the plan from before and deletes the copy.
pub struct Ultimate;

const BALANCED_PLAN: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

impl Special for Ultimate {
    fn check(&self, _: &dyn System, backup: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(backup.is_some()))
    }

    fn apply(&self, _: &mut dyn System, _: &mut Value) -> Result<()> {
        only_undo()
    }

    fn undo(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()> {
        let previous = saved(backup, "Prev").unwrap_or(BALANCED_PLAN);
        if sys.set_power_plan(previous).is_err() {
            sys.log(
                Level::Warn,
                "El plan de energía anterior ya no existe: se activa Equilibrado.",
            );
            sys.set_power_plan(BALANCED_PLAN)?;
        }
        match saved(backup, "Created") {
            // if it stayed, nothing would delete it later: the undo copy goes away
            Some(created) if sys.has_power_plan(created) => sys.delete_power_plan(created),
            _ => Ok(()),
        }
    }
}

pub struct Hibernation;

const HIBERNATION: (&str, &str) =
    (r"HKLM:\SYSTEM\CurrentControlSet\Control\Power", "HibernateEnabled");

impl Special for Hibernation {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(sys.reg(HIBERNATION.0, HIBERNATION.1)?.value == 0))
    }

    fn apply(&self, sys: &mut dyn System, _: &mut Value) -> Result<()> {
        sys.set_hibernation(false)
    }

    fn undo(&self, sys: &mut dyn System, _: Option<&Backup>) -> Result<()> {
        sys.set_hibernation(true)
    }

    fn changes(&self, sys: &dyn System, _: Option<&Backup>, undo: bool) -> Vec<Change> {
        let now = sys.reg(HIBERNATION.0, HIBERNATION.1).ok().and_then(|now| now.value.as_i64());
        vec![Change {
            what: "powercfg /hibernate (HibernateEnabled)".into(),
            before: now.map_or("?".into(), |now| now.to_string()),
            after: i32::from(undo).to_string(),
        }]
    }
}
