//! The connection to WMI, for the few things that Windows only says there.

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator,
};
use windows::core::{BSTR, HSTRING, Result};

pub(crate) fn connect(place: &str) -> Result<IWbemServices> {
    // SAFETY: calls to objects of Windows that live until the end of the block.
    unsafe {
        // it may already be started in this thread
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let none = BSTR::new();
        let wmi = locator.ConnectServer(&BSTR::from(place), &none, &none, &none, 0, &none, None)?;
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
        Ok(wmi)
    }
}

/// These properties of the only object of a class. One that this Windows does not have comes empty.
pub(crate) fn read<const N: usize>(
    place: &str,
    class: &str,
    names: [&str; N],
) -> Result<[VARIANT; N]> {
    all(place, class, names)?.into_iter().next().ok_or_else(windows::core::Error::empty)
}

/// The same, of each one of the objects. After the name of the class it can say which ones: `Class WHERE x = 1`.
pub(crate) fn all<const N: usize>(
    place: &str,
    class: &str,
    names: [&str; N],
) -> Result<Vec<[VARIANT; N]>> {
    const WAIT_MS: i32 = 10_000;
    let wmi = connect(place)?;
    // SAFETY: calls to objects of Windows that live until the end of the block.
    unsafe {
        let all = wmi.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(format!("SELECT * FROM {class}")),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        let mut objects = Vec::new();
        loop {
            let mut found = [None];
            let mut count = 0;
            all.Next(WAIT_MS, &mut found, &mut count).ok()?;
            let [Some(object)] = found else { return Ok(objects) };
            objects.push(names.map(|name| {
                let mut value = VARIANT::default();
                let _ = object.Get(&HSTRING::from(name), 0, &mut value, None, None);
                value
            }));
        }
    }
}

/// Runs a method of a class, not of one of its objects. Gives the number that it returns.
pub(crate) fn call(
    place: &str,
    class: &str,
    method: &str,
    arguments: &[(&str, VARIANT)],
) -> Result<i32> {
    let (class_name, method_name) = (BSTR::from(class), BSTR::from(method));
    // SAFETY: calls to objects of Windows that live until the end of the block.
    unsafe {
        let wmi = connect(place)?;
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
