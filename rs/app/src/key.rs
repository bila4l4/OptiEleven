//! The key of VirusTotal of this person. Windows keeps it so that only this account can open it, and it is never
//! written anywhere else.

use std::fmt;
use std::io::{Error, Result};
use std::path::Path;

use optieleven_core::files::virustotal::is_key;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::PCWSTR;

const FILE: &str = "virustotal.key";

#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    /// `None`: it does not look like one.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        is_key(text).then(|| Self(text.to_string()))
    }

    /// Only for the question to VirusTotal.
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(hidden)")
    }
}

pub fn save(folder: &Path, key: &Key) -> Result<()> {
    let closed = protect(key.0.as_bytes())?;
    std::fs::create_dir_all(folder)?;
    let new = folder.join("virustotal.new");
    std::fs::write(&new, closed)?;
    std::fs::rename(new, folder.join(FILE))
}

pub fn load(folder: &Path) -> Option<Key> {
    let open = unprotect(&std::fs::read(folder.join(FILE)).ok()?).ok()?;
    Key::new(&String::from_utf8(open).ok()?)
}

pub fn forget(folder: &Path) -> Result<()> {
    match std::fs::remove_file(folder.join(FILE)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    // Windows only reads it, though it asks for a pointer that can write
    CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr().cast_mut() }
}

/// # Safety
/// `blob` must come from a call of Windows that went well, and must not be used again.
unsafe fn take(blob: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if blob.pbData.is_null() {
        return Vec::new();
    }
    // SAFETY: the caller answers for it; Windows asks to free it with `LocalFree`.
    unsafe {
        let bytes = std::slice::from_raw_parts(blob.pbData, blob.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(blob.pbData.cast())));
        bytes
    }
}

fn protect(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let silent = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `bytes` lives through the call, and `take` frees what it writes.
    unsafe {
        CryptProtectData(&blob(bytes), PCWSTR::null(), None, None, None, silent, &mut out)
            .map_err(Error::other)?;
        Ok(take(out))
    }
}

fn unprotect(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let silent = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `bytes` lives through the call, and `take` frees what it writes.
    unsafe {
        CryptUnprotectData(&blob(bytes), None, None, None, None, silent, &mut out)
            .map_err(Error::other)?;
        Ok(take(out))
    }
}
