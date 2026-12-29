//! The task that starts the administrator program without a question of Windows. It is the one of 2.9: the same name, the same
//! program and the same arguments, so that who comes from it, or goes back to it, has nothing to change.

use std::path::Path;

use serde_json::Value;

use super::is_installed;
use crate::real::{RealSystem, tasks, values};
use crate::system::{Error, Kind, Result, System, why};

const PROGRAM: &str = "OptiEleven-Admin.exe";
/// The word that says that the name of the pipe comes from the task.
pub const FROM_TASK: &str = "-FromTask";
pub const CHOICE: &str = r"HKLM:\SOFTWARE\OptiEleven";
const POLICY: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
/// Only administrators change it. The person can read it and start it.
const FOLDER_RIGHTS: &str = "O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;AU)";

pub fn path(person: &str) -> String {
    format!(r"\OptiEleven\Panel {person}")
}

fn choice(person: &str) -> String {
    format!("Ask {person}")
}

/// The names of the choices of every person of this PC.
pub fn choices() -> Vec<String> {
    let mut names = values(CHOICE);
    names.retain(|name| name.starts_with("Ask "));
    names
}

/// The person wants Windows to ask each time.
pub fn asks(sys: &dyn System, person: &str) -> bool {
    sys.reg(CHOICE, &choice(person)).is_ok_and(|state| state.value == 1)
}

pub fn set_asks(sys: &mut dyn System, person: &str, on: bool) -> Result<()> {
    if on {
        sys.set_reg(CHOICE, &choice(person), &Value::from(1), Kind::DWord)
    } else {
        sys.delete_reg(CHOICE, &choice(person))
    }
}

/// Windows itself is told to ask always: User Account Control at its highest.
pub fn windows_always_asks(sys: &dyn System) -> bool {
    sys.reg(POLICY, "ConsentPromptBehaviorAdmin").is_ok_and(|state| state.value == 2)
}

pub fn xml(person: &str, app: &Path) -> String {
    let program = app.join(PROGRAM).to_string_lossy().replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>OptiEleven</Author></RegistrationInfo>
  <Principals>
    <Principal id="Author">
      <UserId>{person}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{program}</Command>
      <Arguments>{FROM_TASK} $(Arg0)</Arguments>
    </Exec>
  </Actions>
</Task>"#
    )
}

/// The task of this person starts the program of this copy.
pub fn is_right(xml: &str, app: &Path) -> bool {
    let part = |name: &str| {
        let (_, rest) = xml.split_once(&format!("<{name}>"))?;
        rest.split_once(&format!("</{name}>")).map(|(text, _)| text.replace("&amp;", "&"))
    };
    let program = app.join(PROGRAM).to_string_lossy().into_owned();
    part("Command").is_some_and(|text| text.trim_matches('"').eq_ignore_ascii_case(&program))
        && part("Arguments").is_some_and(|text| text == format!("{FROM_TASK} $(Arg0)"))
        && part("RunLevel").is_some_and(|text| text == "HighestAvailable")
}

/// Puts the task, or takes it away if this copy or this person should not have it. Needs an administrator. `same`: who is at
/// the desk is who said yes, and not another account that gave its password. Returns if it is there.
pub fn sync(sys: &mut RealSystem, app: &Path, person: &str, same: bool) -> Result<bool> {
    if !is_installed(app) {
        return Ok(false);
    }
    let path = path(person);
    if !same || windows_always_asks(sys) || asks(sys, person) {
        if sys.task_xml(&path)?.is_some() {
            sys.delete_task(&path)?;
        }
        return Ok(false);
    }
    let rights = format!("O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;0x1200a9;;;{person})");
    tasks::register_guarded(&path, &xml(person, app), &rights, FOLDER_RIGHTS)
        .map_err(|e| Error { message: why(&e), code: Some(e.code().0) })?;
    Ok(true)
}

/// This copy has its task, so Windows does not have to ask.
pub fn is_ready(sys: &RealSystem, app: &Path, person: &str) -> bool {
    let xml = || sys.task_xml(&path(person)).ok().flatten();
    is_installed(app) && xml().is_some_and(|xml| is_right(&xml, app))
}

/// Starts it, with the name of the pipe. `false`: this copy has no task, and Windows has to ask.
pub fn run(app: &Path, person: &str, pipe: &str) -> bool {
    let sys = RealSystem::new(Box::new(|_, _| {}));
    is_ready(&sys, app, person) && tasks::run(&path(person), pipe).is_ok()
}
