//! To the Recycle Bin, as the Explorer does it.

use std::path::Path;

use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{
    FILEOPERATION_FLAGS, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
    FOF_WANTNUKEWARNING, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation, IShellItem,
    SHCreateItemFromParsingName,
};
use windows::core::HSTRING;

use crate::system::{Error, Result, why};

/// If it does not fit in the bin, Windows asks the person before deleting it for good. An error if it is still there.
pub fn recycle(path: &Path) -> Result<()> {
    if super::is_protected(path) {
        return Err(Error::new("Windows lo necesita."));
    }
    let flags =
        FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING;
    let flags = FILEOPERATION_FLAGS(flags.0 | FOFX_RECYCLEONDELETE.0);
    // SAFETY: plain COM calls, and the path lives through them.
    let done = unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let run = || -> windows::core::Result<bool> {
            let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            work.SetOperationFlags(flags)?;
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
            work.DeleteItem(&item, None)?;
            work.PerformOperations()?;
            Ok(work.GetAnyOperationsAborted()?.as_bool())
        };
        run()
    };
    match done {
        Err(e) => Err(Error { message: why(&e), code: Some(e.code().0) }),
        _ if !std::fs::exists(path).unwrap_or(false) => Ok(()),
        Ok(_) => Err(Error::new("Está en uso, o Windows no deja quitarlo.")),
    }
}
