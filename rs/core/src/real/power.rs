//! Power plans, the power mode, hibernation and memory compression.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HLOCAL, LocalFree, WIN32_ERROR};
use windows::Win32::System::Power::{
    PowerDeleteScheme, PowerGetActiveScheme, PowerReadACValue, PowerReadFriendlyName,
    PowerSetActiveScheme, PowerWriteACValueIndex,
};
use windows::core::GUID;

use super::{run_program, system_folder, windows_error};
use crate::system::{Error, Result};

// "Power mode" in Settings. Not in the documentation; 2.9 uses the same two.
windows::core::link!("powrprof.dll" "system" fn PowerGetEffectiveOverlayScheme(mode: *mut GUID) -> u32);
windows::core::link!("powrprof.dll" "system" fn PowerSetActiveOverlayScheme(mode: GUID) -> u32);

fn guid(text: &str) -> Result<GUID> {
    GUID::try_from(text).map_err(|_| Error::new(format!("Identificador no válido: {text}")))
}

/// As `powercfg` writes it.
fn text(guid: &GUID) -> String {
    format!("{guid:?}").to_lowercase()
}

fn check(what: &str, result: WIN32_ERROR) -> Result<()> {
    result.ok().map_err(|e| windows_error(what, &e))
}

pub fn active_plan() -> Result<String> {
    let mut plan = std::ptr::null_mut();
    // SAFETY: Windows gives a GUID that is freed after it was read.
    unsafe {
        check("No se pudo leer el plan de energía", PowerGetActiveScheme(None, &mut plan))?;
        let name = text(&*plan);
        LocalFree(Some(HLOCAL(plan.cast())));
        Ok(name)
    }
}

pub fn has_plan(plan: &str) -> bool {
    let Ok(plan) = guid(plan) else { return false };
    let mut size = 0;
    // SAFETY: without a buffer it only says how long the name is.
    let result = unsafe { PowerReadFriendlyName(None, Some(&plan), None, None, None, &mut size) };
    result.is_ok()
}

fn existing(plan: &str) -> Result<GUID> {
    if has_plan(plan) {
        guid(plan)
    } else {
        Err(Error::new(format!("No existe el plan de energía {plan}")))
    }
}

pub fn set_active_plan(plan: &str) -> Result<()> {
    let plan = existing(plan)?;
    // SAFETY: `plan` lives through the call.
    let result = unsafe { PowerSetActiveScheme(None, Some(&plan)) };
    check("No se pudo activar el plan de energía", result)
}

pub fn delete_plan(plan: &str) -> Result<()> {
    let plan = existing(plan)?;
    // SAFETY: `plan` lives through the call.
    check("No se pudo borrar el plan de energía", unsafe { PowerDeleteScheme(None, &plan) })
}

/// Also what is hidden in Settings, and what nobody changed.
pub fn setting(plan: &str, group: &str, setting: &str) -> Result<Option<u32>> {
    let (plan, group, setting) = (guid(plan)?, guid(group)?, guid(setting)?);
    let mut bytes = [0_u8; 4];
    let mut size = 4;
    // SAFETY: `size` is the length of `bytes`, and all of it lives through the call.
    let result = unsafe {
        PowerReadACValue(
            None,
            Some(&plan),
            Some(&group),
            Some(&setting),
            None,
            Some(bytes.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if result == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    check("No se pudo leer el ajuste de energía", result)?;
    Ok(Some(u32::from_le_bytes(bytes)))
}

pub fn set_setting(plan: &str, group: &str, name: &str, value: u32) -> Result<()> {
    if setting(plan, group, name)?.is_none() {
        return Err(Error::new("Este PC no tiene ese ajuste de energía"));
    }
    let (plan, group, name) = (guid(plan)?, guid(group)?, guid(name)?);
    // SAFETY: the three live through the call.
    let result = unsafe { PowerWriteACValueIndex(None, &plan, Some(&group), Some(&name), value) };
    check("No se pudo cambiar el ajuste de energía", result)?;
    // Windows reads the plan again when it is activated
    set_active_plan(&active_plan()?)
}

pub fn mode() -> Result<String> {
    let mut mode = GUID::zeroed();
    // SAFETY: `mode` lives through the call.
    let result = unsafe { PowerGetEffectiveOverlayScheme(&mut mode) };
    check("No se pudo leer el modo de energía", WIN32_ERROR(result))?;
    Ok(text(&mode))
}

pub fn set_mode(mode: &str) -> Result<()> {
    let mode = guid(mode)?;
    // SAFETY: the GUID goes by value.
    let result = unsafe { PowerSetActiveOverlayScheme(mode) };
    check("No se pudo cambiar el modo de energía", WIN32_ERROR(result))
}

pub fn set_hibernation(on: bool) -> Result<()> {
    let powercfg = system_folder()?.join("powercfg.exe");
    run_program(&powercfg, &["/hibernate", if on { "on" } else { "off" }])
}

/// Windows only offers this through PowerShell. The module goes by its full path: as administrator, nothing may come from
/// a folder where the person can write.
pub fn set_memory_compression(on: bool) -> Result<()> {
    let folder = system_folder()?.join("WindowsPowerShell").join("v1.0");
    let verb = if on { "Enable" } else { "Disable" };
    let command = format!(
        "$ErrorActionPreference = 'Stop'; Import-Module '{}'; MMAgent\\{verb}-MMAgent -MemoryCompression",
        folder.join("Modules").join("MMAgent").display()
    );
    run_program(
        &folder.join("powershell.exe"),
        &["-NoProfile", "-NonInteractive", "-Command", &command],
    )
}
