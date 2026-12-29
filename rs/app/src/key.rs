//! The keys of this person: the one of VirusTotal and the one of Claude. Windows keeps them so that only this account can
//! open them, and they are never written anywhere else.

use std::fmt;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use optieleven_core::check::ai::is_claude_key;
use optieleven_core::files::virustotal::is_key;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::PCWSTR;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    VirusTotal,
    Claude,
}

impl Whose {
    fn name(self) -> &'static str {
        match self {
            Self::VirusTotal => "virustotal",
            Self::Claude => "claude",
        }
    }

    fn file(self, folder: &Path) -> PathBuf {
        folder.join(self.name()).with_extension("key")
    }

    /// Where 2.9 kept it.
    fn old_file(self, folder: &Path) -> Option<PathBuf> {
        match self {
            Self::VirusTotal => None,
            Self::Claude => Some(folder.parent()?.join("ai.key")),
        }
    }

    fn accepts(self, text: &str) -> bool {
        match self {
            Self::VirusTotal => is_key(text),
            Self::Claude => is_claude_key(text),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    whose: Whose,
    text: String,
}

impl Key {
    /// `None`: it does not look like one.
    pub fn new(whose: Whose, text: &str) -> Option<Self> {
        let text = text.trim();
        whose.accepts(text).then(|| Self { whose, text: text.to_string() })
    }

    /// Only for a question to who gave it.
    pub(crate) fn text(&self, whose: Whose) -> Option<&str> {
        (self.whose == whose).then_some(&self.text)
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(hidden)")
    }
}

pub fn save(folder: &Path, key: &Key) -> Result<()> {
    let closed = protect(key.text.as_bytes())?;
    std::fs::create_dir_all(folder)?;
    let file = key.whose.file(folder);
    let new = file.with_extension("new");
    std::fs::write(&new, closed)?;
    std::fs::rename(new, file)
}

pub fn load(folder: &Path, whose: Whose) -> Option<Key> {
    match std::fs::read(whose.file(folder)) {
        Ok(closed) => Key::new(whose, &String::from_utf8(unprotect(&closed).ok()?).ok()?),
        Err(_) => Key::new(whose, &old_text(&whose.old_file(folder)?)?),
    }
}

/// 2.9 wrote it with `ConvertFrom-SecureString`: the same protection of Windows, in hexadecimal, and the text in UTF-16.
fn old_text(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let digits = text.trim_start_matches('\u{feff}').trim().as_bytes();
    let byte = |pair: &[u8]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
    let closed = digits.chunks(2).map(byte).collect::<Option<Vec<_>>>()?;
    let open = unprotect(&closed).ok()?;
    let units: Vec<_> =
        open.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
    String::from_utf16(&units).ok()
}

/// Also the one of 2.9: if not, it would come back.
pub fn forget(folder: &Path, whose: Whose) -> Result<()> {
    for file in std::iter::once(whose.file(folder)).chain(whose.old_file(folder)) {
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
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
