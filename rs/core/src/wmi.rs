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
        let mut found = [None];
        let mut count = 0;
        all.Next(WAIT_MS, &mut found, &mut count).ok()?;
        let [object] = found;
        let object = object.ok_or_else(windows::core::Error::empty)?;
        Ok(names.map(|name| {
            let mut value = VARIANT::default();
            let _ = object.Get(&HSTRING::from(name), 0, &mut value, None, None);
            value
        }))
    }
}
