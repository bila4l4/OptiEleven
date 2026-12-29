//! Restore points, through the `SystemRestore` class of WMI, which is the documented way.

use windows::Win32::System::Variant::VARIANT;
use windows::core::HRESULT;

use crate::system::{Error, Result, why};
use crate::wmi;

const CLASS: &str = "SystemRestore";
const MODIFY_SETTINGS: i32 = 12;
const BEGIN_SYSTEM_CHANGE: i32 = 100;
/// The answer when System Protection is off, by the person or by a company.
const SERVICE_DISABLED: i32 = 1058;
/// `WBEM_E_NOT_FOUND`.
const NO_CLASS: HRESULT = HRESULT(0x8004_1002_u32.cast_signed());

/// Turns System Protection on for the drive of Windows, as 2.9 does.
pub fn turn_on(drive: &str) -> Result<()> {
    let wait = VARIANT::from(true);
    call("Enable", &[("Drive", VARIANT::from(drive)), ("WaitTillEnabled", wait)])
}

pub fn make(description: &str) -> Result<()> {
    call(
        "CreateRestorePoint",
        &[
            ("Description", VARIANT::from(description)),
            ("RestorePointType", VARIANT::from(MODIFY_SETTINGS)),
            ("EventType", VARIANT::from(BEGIN_SYSTEM_CHANGE)),
        ],
    )
}

fn call(method: &str, arguments: &[(&str, VARIANT)]) -> Result<()> {
    match wmi::call(r"ROOT\DEFAULT", CLASS, method, arguments) {
        Ok(0) => Ok(()),
        Ok(SERVICE_DISABLED) => Err(Error {
            message: "La Protección del sistema está desactivada en Windows.".into(),
            code: Some(SERVICE_DISABLED),
        }),
        Ok(code) => {
            let error = std::io::Error::from_raw_os_error(code);
            Err(Error { message: error.to_string(), code: Some(code) })
        }
        // Windows Server does not have them
        Err(e) if e.code() == NO_CLASS => Err(Error {
            message: "Este Windows no tiene puntos de restauración.".into(),
            code: Some(e.code().0),
        }),
        Err(e) => Err(Error { message: why(&e), code: Some(e.code().0) }),
    }
}
