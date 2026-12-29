//! Runs what takes a program away, and waits until it ends.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
    STGM_READ,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessId, OpenProcess, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    IShellLinkW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

use super::installed::{Program, is_there};
use super::limits::is_inside;
use super::quiet::{Line, beginning, quiet, split};
use crate::processes;
use crate::system::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    /// Without its window, if that is known.
    Alone,
    /// With its own window.
    ItsWindow,
}

/// What would run. `None`: it says nothing, or its file is not there.
pub fn line(program: &Program, how: How) -> Option<Line> {
    let own = || split(&program.command).filter(|line| Path::new(&line.file).is_file());
    match how {
        How::Alone => quiet(program, &beginning),
        How::ItsWindow => own(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    /// It is not in the list any more.
    pub gone: bool,
    pub reboot: bool,
}

/// As who runs this. If it needs an administrator and this is not one, Windows asks.
pub fn uninstall(program: &Program, how: How) -> Result<Ended> {
    let line = line(program, how).ok_or_else(|| Error::new("No se encuentra su desinstalador."))?;
    let started = start(&line)?;
    let code = wait(&started, &|| !is_there(program.root, &program.key));
    // the codes of Windows Installer that ask for a restart, and many others use them
    let reboot = matches!(code, Some(3010 | 1641));
    Ok(Ended { gone: !is_there(program.root, &program.key), reboot })
}

struct Started(HANDLE);

impl Drop for Started {
    fn drop(&mut self) {
        // SAFETY: opened by this type and closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn start(line: &Line) -> Result<Started> {
    let file = HSTRING::from(line.file.as_str());
    let arguments = HSTRING::from(line.arguments.as_str());
    let folder = Path::new(&line.file).parent().map(HSTRING::from).unwrap_or_default();
    let mut order = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the structure says its size, and the texts live through the call.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        ShellExecuteExW(&mut order)
    }
    .map_err(|e| {
        const CANCELLED: u32 = 0x8007_04C7;
        let why = match e.code().0.cast_unsigned() {
            CANCELLED => "Has dicho que no en la ventana de Windows.",
            _ => "No se pudo abrir su desinstalador.",
        };
        Error { message: why.into(), code: Some(e.code().0) }
    })?;
    if order.hProcess.is_invalid() {
        return Err(Error::new("No se pudo abrir su desinstalador."));
    }
    Ok(Started(order.hProcess))
}

/// Many copy themselves to the temporary folder and end: their children count too. When it is `gone` from the list, what
/// stays is a page of the web or a window of goodbye, and it is not waited for more than a moment.
fn wait(started: &Started, gone: &dyn Fn() -> bool) -> Option<u32> {
    const PACE: Duration = Duration::from_millis(400);
    const MOMENT: Duration = Duration::from_secs(8);
    const LONGEST: Duration = Duration::from_mins(60);
    // SAFETY: the handle is open.
    let mut ids = BTreeSet::from([unsafe { GetProcessId(started.0) }]);
    let start = Instant::now();
    let mut gone_since: Option<Instant> = None;
    let ended = || unsafe { WaitForSingleObject(started.0, 0) } != WAIT_TIMEOUT;
    loop {
        std::thread::sleep(PACE);
        let all = processes::all();
        // one can come before the one that opened it
        while all.iter().any(|one| ids.contains(&one.parent) && ids.insert(one.id)) {}
        let alive = !ended() || all.iter().any(|one| ids.contains(&one.id));
        if !alive || start.elapsed() > LONGEST {
            break;
        }
        if ended() && gone() && gone_since.get_or_insert_with(Instant::now).elapsed() > MOMENT {
            break;
        }
    }
    let mut code = 0;
    // SAFETY: the handle is open, and the place for the number lives through the call.
    unsafe { GetExitCodeProcess(started.0, &mut code) }.ok().map(|()| code)
}

/// Closes what runs from that folder: it would not let it move.
pub fn close_from(folder: &Path) {
    for one in processes::all() {
        if one.id == std::process::id() || !path_of(one.id).is_some_and(|p| is_inside(&p, folder)) {
            continue;
        }
        // SAFETY: the handle is closed once.
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, one.id) {
                let _ = TerminateProcess(process, 1);
                let _ = CloseHandle(process);
            }
        }
    }
}

/// The file of a program that is running.
pub fn path_of(id: u32) -> Option<PathBuf> {
    let mut name = vec![0_u16; 32_768];
    let mut length = name.len() as u32;
    // SAFETY: `length` is the size of `name`, both live through the call, and the handle is closed once.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
        let place = PWSTR(name.as_mut_ptr());
        let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, place, &mut length);
        let _ = CloseHandle(process);
        read.ok()?;
    }
    Some(PathBuf::from(OsString::from_wide(&name[..length as usize])))
}

/// The file that a shortcut opens, there or not.
pub fn target(link: &Path) -> Option<PathBuf> {
    let mut text = vec![0_u16; 32_768];
    // SAFETY: the texts live through their calls, and Windows knows the size of the one that it writes.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shortcut: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        shortcut.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(link), STGM_READ).ok()?;
        shortcut.GetPath(&mut text, std::ptr::null_mut(), 0).ok()?;
    }
    let end = text.iter().position(|c| *c == 0)?;
    super::installed::whole(&String::from_utf16_lossy(&text[..end]))
}

/// A program of Windows, without a window, that waits until it ends.
pub(super) fn of_windows(name: &str, arguments: &[&str]) -> Result<()> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let program = crate::real::system_folder()?.join(name);
    let ended = Command::new(program).args(arguments).creation_flags(NO_WINDOW).output();
    let ended = ended.map_err(|e| Error { message: e.to_string(), code: e.raw_os_error() })?;
    if ended.status.success() {
        return Ok(());
    }
    let code = ended.status.code();
    let number = code.map_or("?".into(), |code| code.to_string());
    Err(Error { message: format!("{name} devolvió {number}"), code })
}
