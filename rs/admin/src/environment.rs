//! The variables of the environment. Any program of the person can change the ones that this program gets, and it starts as
//! administrator with them. So all of them go, and new ones are made from what Windows says.

use std::ffi::c_void;
use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::TOKEN_QUERY;
use windows::Win32::System::Environment::{
    CreateEnvironmentBlock, DestroyEnvironmentBlock, FreeEnvironmentStringsW,
    GetEnvironmentStringsW, SetEnvironmentVariableW,
};
use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_RoamingAppData, GetUserProfileDirectoryW, KF_FLAG_DONT_VERIFY,
    SHGetKnownFolderPath,
};
use windows::core::{Error, GUID, HSTRING, PCWSTR, PWSTR, Result};

/// To be called before there is any other thread.
pub fn renew() -> Result<()> {
    forget()?;
    // the folders of Windows first: the variables of the PC are written with %SystemRoot%
    windows_folders()?;
    let mut machine: *mut c_void = std::ptr::null_mut();
    // SAFETY: without a token, only the variables of the PC, which administrators write. The block is freed after it is read.
    let all = unsafe {
        CreateEnvironmentBlock(&mut machine, None, false)?;
        let all = read(machine.cast());
        let _ = DestroyEnvironmentBlock(machine);
        all
    };
    for (name, value) in all {
        set(&name, Some(&value))?;
    }
    windows_folders()?;
    person()?;
    // without it .NET would look for a DLL to load in the registry of the person: the environment wins over that
    set("COR_ENABLE_PROFILING", Some("0"))
}

fn set(name: &str, value: Option<&str>) -> Result<()> {
    let value = value.map(HSTRING::from);
    let value = value.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    // SAFETY: both texts live until the call returns.
    unsafe { SetEnvironmentVariableW(&HSTRING::from(name), value) }
}

fn forget() -> Result<()> {
    // SAFETY: Windows gives a copy, which is freed after it is read.
    let all = unsafe {
        let block = GetEnvironmentStringsW();
        if block.is_null() {
            return Err(Error::from_thread());
        }
        let all = read(block.0);
        let _ = FreeEnvironmentStringsW(block);
        all
    };
    all.iter().try_for_each(|(name, _)| set(name, None))
}

/// The `name=value` texts of a block.
///
/// # Safety
/// `block` must be a list of texts that ends with an empty one.
unsafe fn read(mut block: *const u16) -> Vec<(String, String)> {
    let mut all = Vec::new();
    loop {
        let start = PCWSTR(block);
        // SAFETY: the caller says that there is a text here, or the empty one that ends the list.
        let text = unsafe { start.as_wide() };
        if text.is_empty() {
            return all;
        }
        // from the second letter: Windows keeps some with a name like "=C:"
        if let Some(equals) = text.iter().skip(1).position(|c| *c == u16::from(b'=')) {
            let (name, value) = text.split_at(equals + 1);
            all.push((String::from_utf16_lossy(name), String::from_utf16_lossy(&value[1..])));
        }
        // SAFETY: after each text and its end there is another.
        block = unsafe { block.add(text.len() + 1) };
    }
}

fn windows_folders() -> Result<()> {
    let (mut windows, mut system) = ([0; 260], [0; 260]);
    // SAFETY: Windows writes in the two buffers, which live here.
    let lengths = unsafe {
        (GetSystemWindowsDirectoryW(Some(&mut windows)), GetSystemDirectoryW(Some(&mut system)))
    };
    let text = |buffer: &[u16], length: u32| match buffer.get(..length as usize) {
        Some(text) if length > 0 => Ok(String::from_utf16_lossy(text)),
        _ => Err(Error::from_thread()),
    };
    let (windows, system) = (text(&windows, lengths.0)?, text(&system, lengths.1)?);
    set("SystemRoot", Some(&windows))?;
    set("windir", Some(&windows))?;
    set("SystemDrive", windows.get(..2))?;
    set("ComSpec", Some(&format!(r"{system}\cmd.exe")))
}

fn person() -> Result<()> {
    let profile = profile()?;
    // before the folders: the registry has them as %USERPROFILE%\AppData...
    set("USERPROFILE", Some(&profile))?;
    if profile.get(1..2) == Some(":") {
        set("HOMEDRIVE", profile.get(..2))?;
        set("HOMEPATH", profile.get(2..))?;
    }
    let local = folder(&FOLDERID_LocalAppData, &profile, r"AppData\Local");
    let temporary = format!(r"{local}\Temp");
    set("LOCALAPPDATA", Some(&local))?;
    set("APPDATA", Some(&folder(&FOLDERID_RoamingAppData, &profile, r"AppData\Roaming")))?;
    set("TEMP", Some(&temporary))?;
    set("TMP", Some(&temporary))?;
    set("USERNAME", profile.rsplit('\\').next())
}

/// From the registry of the PC, by the account.
fn profile() -> Result<String> {
    let mut buffer = vec![0; 32_768];
    let mut length = buffer.len() as u32;
    let mut token = HANDLE::default();
    // SAFETY: `length` says how much fits in the buffer, and the token is closed after it is used.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let result = GetUserProfileDirectoryW(token, Some(PWSTR(buffer.as_mut_ptr())), &mut length);
        let _ = CloseHandle(token);
        result?;
        Ok(PWSTR(buffer.as_mut_ptr()).to_string()?)
    }
}

/// A folder that the person may have moved. It has to be inside their profile; if not, the usual one.
fn folder(id: &GUID, profile: &str, usual: &str) -> String {
    // SAFETY: Windows gives a text that is freed after it is read.
    let moved = unsafe {
        SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok().and_then(|text| {
            let path = text.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(text.0.cast_const().cast()));
            path
        })
    };
    // without the ".." that could take it somewhere else
    let moved = moved.and_then(|path| std::path::absolute(path).ok());
    let inside = |path: &PathBuf| {
        let path = path.to_string_lossy().to_lowercase();
        path.starts_with(&format!(r"{}\", profile.to_lowercase()))
    };
    match moved.filter(inside) {
        Some(path) => path.to_string_lossy().into_owned(),
        None => format!(r"{profile}\{usual}"),
    }
}
