//! Who signed a file, as Windows sees it. It asks nothing to the network.

use std::fs::File;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows::Win32::Foundation::{
    CERT_E_REVOCATION_FAILURE, CERT_E_REVOKED, CRYPT_E_NO_REVOCATION_CHECK,
    CRYPT_E_REVOCATION_OFFLINE, CRYPT_E_REVOKED, HANDLE, HWND, TRUST_E_BAD_DIGEST,
    TRUST_E_EXPLICIT_DISTRUST, TRUST_E_NOSIGNATURE, TRUST_E_PROVIDER_UNKNOWN,
    TRUST_E_SUBJECT_FORM_UNKNOWN,
};
use windows::Win32::Security::Cryptography::Catalog::{
    CATALOG_INFO, CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2,
    CryptCATAdminEnumCatalogFromHash, CryptCATAdminReleaseCatalogContext,
    CryptCATAdminReleaseContext, CryptCATCatalogInfoFromContext,
};
use windows::Win32::Security::Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW};
use windows::Win32::Security::WinTrust::*;
use windows::core::{HRESULT, HSTRING, PCWSTR, w};

use super::answer::Signature;

/// The one inside the file, or the one of the catalogues of Windows, where its own programs have it.
pub fn signature(path: &Path) -> Signature {
    let name = HSTRING::from(path);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    let inside = verify(WTD_CHOICE_FILE, WINTRUST_DATA_0 { pFile: &mut file });
    if inside == Signature::None { in_catalogue(path, &name).unwrap_or(inside) } else { inside }
}

/// What `choice` points to must live through the call: every caller keeps it in its own stack.
fn verify(kind: WINTRUST_DATA_UNION_CHOICE, choice: WINTRUST_DATA_0) -> Signature {
    // first with the certificates that were withdrawn, if Windows already has the list
    let (code, who) = ask(kind, choice, WTD_REVOKE_WHOLECHAIN);
    let no_list =
        [CERT_E_REVOCATION_FAILURE, CRYPT_E_REVOCATION_OFFLINE, CRYPT_E_NO_REVOCATION_CHECK];
    let (code, who) =
        if no_list.contains(&code) { ask(kind, choice, WTD_REVOKE_NONE) } else { (code, who) };
    match code {
        HRESULT(0) => Signature::Valid(who),
        TRUST_E_NOSIGNATURE | TRUST_E_SUBJECT_FORM_UNKNOWN | TRUST_E_PROVIDER_UNKNOWN => {
            Signature::None
        }
        TRUST_E_BAD_DIGEST => Signature::Changed,
        CERT_E_REVOKED | CRYPT_E_REVOKED | TRUST_E_EXPLICIT_DISTRUST => Signature::Withdrawn,
        // the file is empty, or it could not be read
        _ if who.is_empty() => Signature::None,
        _ => Signature::Unknown,
    }
}

fn ask(
    kind: WINTRUST_DATA_UNION_CHOICE,
    choice: WINTRUST_DATA_0,
    withdrawn: WINTRUST_DATA_REVOCATION_CHECKS,
) -> (HRESULT, String) {
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: withdrawn,
        dwUnionChoice: kind,
        Anonymous: choice,
        dwStateAction: WTD_STATEACTION_VERIFY,
        // nothing is asked to the network
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    // no window: the answer is only for this program
    let none = HWND(std::ptr::without_provenance_mut(usize::MAX));
    // SAFETY: the callers of `verify` keep alive what `choice` points to, and the state is closed at the end.
    unsafe {
        let code = HRESULT(WinVerifyTrust(none, &mut action, (&raw mut data).cast()));
        let who = signer(data.hWVTStateData);
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(none, &mut action, (&raw mut data).cast());
        (code, who)
    }
}

/// # Safety
/// `state` must be the one of a check that is still open.
unsafe fn signer(state: HANDLE) -> String {
    let mut name = [0; 256];
    // SAFETY: the caller answers for `state`; every pointer is looked at before it is followed.
    let long = unsafe {
        let data = WTHelperProvDataFromStateData(state);
        if data.is_null() {
            return String::new();
        }
        let Some(signer) = WTHelperGetProvSignerFromChain(data, 0, false, 0).as_ref() else {
            return String::new();
        };
        let Some(own) = signer.pasCertChain.as_ref().filter(|_| signer.csCertChain > 0) else {
            return String::new();
        };
        CertGetNameStringW(own.pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut name))
    };
    // it counts the zero of the end
    String::from_utf16_lossy(&name[..(long as usize).saturating_sub(1)])
}

struct Catalogues(isize);

impl Drop for Catalogues {
    fn drop(&mut self) {
        // SAFETY: opened by `in_catalogue` and closed only here.
        let _ = unsafe { CryptCATAdminReleaseContext(self.0, 0) };
    }
}

/// `None`: no catalogue has it.
fn in_catalogue(path: &Path, name: &HSTRING) -> Option<Signature> {
    let file = File::open(path).ok()?;
    let handle = HANDLE(file.as_raw_handle());
    let mut all = Catalogues(0);
    let mut hash = [0_u8; 64];
    let mut size = hash.len() as u32;
    let mut found =
        CATALOG_INFO { cbStruct: size_of::<CATALOG_INFO>() as u32, ..Default::default() };
    // SAFETY: the handles are open, and Windows gets the real size of what it writes.
    unsafe {
        CryptCATAdminAcquireContext2(&mut all.0, None, w!("SHA256"), None, None).ok()?;
        CryptCATAdminCalcHashFromFileHandle2(
            all.0,
            handle,
            &mut size,
            Some(hash.as_mut_ptr()),
            None,
        )
        .ok()?;
        let one = CryptCATAdminEnumCatalogFromHash(all.0, &hash[..size as usize], None, None);
        if one == 0 {
            return None;
        }
        let read = CryptCATCatalogInfoFromContext(one, &mut found, 0);
        let _ = CryptCATAdminReleaseCatalogContext(all.0, one, 0);
        read.ok()?;
    }
    let tag: String = hash[..size as usize].iter().map(|byte| format!("{byte:02X}")).collect();
    let tag = HSTRING::from(tag);
    let mut member = WINTRUST_CATALOG_INFO {
        cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
        pcwszCatalogFilePath: PCWSTR(found.wszCatalogFile.as_ptr()),
        pcwszMemberTag: PCWSTR(tag.as_ptr()),
        pcwszMemberFilePath: PCWSTR(name.as_ptr()),
        hMemberFile: handle,
        pbCalculatedFileHash: hash.as_mut_ptr(),
        cbCalculatedFileHash: size,
        hCatAdmin: all.0,
        ..Default::default()
    };
    Some(verify(WTD_CHOICE_CATALOG, WINTRUST_DATA_0 { pCatalog: &mut member }))
}
