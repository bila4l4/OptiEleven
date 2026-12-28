//! Accounts and access rights of Windows.

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR, Result as WinResult};

/// Who owns something and who may do what with it.
pub(crate) struct Descriptor(Local<PSECURITY_DESCRIPTOR>);

impl Descriptor {
    pub(crate) fn new(sddl: &str) -> WinResult<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: Windows writes the pointer, and `Local` frees it.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(sddl),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;
        }
        Ok(Self(Local(descriptor)))
    }

    /// Valid as long as `self`.
    pub(crate) fn raw(&self) -> PSECURITY_DESCRIPTOR {
        self.0.0
    }

    /// For what is born with these rights. Valid as long as `self`.
    pub(crate) fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.raw().0,
            bInheritHandle: false.into(),
        }
    }
}

pub(crate) fn this_account() -> WinResult<String> {
    // SAFETY: the handle of this program is always valid.
    unsafe { account_of(GetCurrentProcess()) }
}

/// The account of a program, as text (SID).
///
/// # Safety
/// `process` must be an open process.
pub(crate) unsafe fn account_of(process: HANDLE) -> WinResult<String> {
    // SAFETY: the buffer is bigger than the longest TOKEN_USER (a SID has at most 68 bytes) and aligned for it.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token)?;
        let mut buffer = [0_u64; 32];
        let mut size = 0;
        let result = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            &mut size,
        );
        let _ = CloseHandle(token);
        result?;
        sid_text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

/// # Safety
/// `sid` must point to a valid SID.
pub(crate) unsafe fn sid_text(sid: PSID) -> WinResult<String> {
    let mut text = PWSTR::null();
    // SAFETY: the caller answers for `sid`; Windows writes the text, and `Local` frees it.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text)?;
        let text = Local(text);
        Ok(text.0.to_string()?)
    }
}

/// Memory that Windows gave and has to get back.
pub(crate) struct Local<T: Copy + Pointer>(pub(crate) T);

pub(crate) trait Pointer {
    fn raw(self) -> *mut core::ffi::c_void;
}

impl Pointer for PWSTR {
    fn raw(self) -> *mut core::ffi::c_void {
        self.0.cast()
    }
}

impl Pointer for PSECURITY_DESCRIPTOR {
    fn raw(self) -> *mut core::ffi::c_void {
        self.0
    }
}

impl<T: Copy + Pointer> Drop for Local<T> {
    fn drop(&mut self) {
        // SAFETY: only built with memory that Windows says to free this way.
        unsafe { LocalFree(Some(HLOCAL(self.0.raw()))) };
    }
}
