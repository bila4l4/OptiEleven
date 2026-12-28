//! Restore points, through the `SystemRestore` class of WMI, which is the documented way.

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{IWbemLocator, IWbemServices, WbemLocator};
use windows::core::{BSTR, HRESULT, HSTRING, Result as WinResult};

use crate::system::{Error, Result, why};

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
    match run(method, arguments) {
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

/// The number that the method returns.
fn run(method: &str, arguments: &[(&str, VARIANT)]) -> WinResult<i32> {
    let (class_name, method_name) = (BSTR::from(CLASS), BSTR::from(method));
    // SAFETY: calls to objects of Windows that live until the end of the block.
    unsafe {
        // it may already be started in this thread
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let none = BSTR::new();
        let wmi: IWbemServices = locator.ConnectServer(
            &BSTR::from(r"ROOT\DEFAULT"),
            &none,
            &none,
            &none,
            0,
            &none,
            None,
        )?;
        CoSetProxyBlanket(
            &wmi,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            None,
            RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        let mut class = None;
        wmi.GetObject(&class_name, Default::default(), None, Some(&mut class), None)?;
        let mut inputs = None;
        class.ok_or_else(windows::core::Error::empty)?.GetMethod(
            &HSTRING::from(method),
            0,
            &mut inputs,
            std::ptr::null_mut(),
        )?;
        let inputs = inputs.ok_or_else(windows::core::Error::empty)?.SpawnInstance(0)?;
        for (name, value) in arguments {
            inputs.Put(&HSTRING::from(*name), 0, value, 0)?;
        }
        let mut output = None;
        wmi.ExecMethod(
            &class_name,
            &method_name,
            Default::default(),
            None,
            &inputs,
            Some(&mut output),
            None,
        )?;
        let mut result = VARIANT::default();
        let output = output.ok_or_else(windows::core::Error::empty)?;
        output.Get(&HSTRING::from("ReturnValue"), 0, &mut result, None, None)?;
        i32::try_from(&result)
    }
}
