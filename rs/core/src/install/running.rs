//! The programs of a copy that are open, and how to open one without administrator rights.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{ERROR_CANCELLED, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Security::{
    DuplicateTokenEx, SecurityImpersonation, TOKEN_ADJUST_DEFAULT, TOKEN_ADJUST_SESSIONID,
    TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY, TokenPrimary,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TokenElevation};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::System::Threading::{
    CREATE_PROCESS_LOGON_FLAGS, CREATE_UNICODE_ENVIRONMENT, CreateProcessWithTokenW,
    GetExitCodeProcess, OpenProcess, OpenProcessToken, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, STARTUPINFOW,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetShellWindow, GetWindowThreadProcessId, SW_HIDE,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, Result as WinResult, w};

use super::folders::in_use;
use crate::ours::{self, ICON, METER, SMALL, WINDOW};
use crate::processes::{self, Handle};
use crate::system::{Error, Result, why};

/// The ones whose program is in that folder, without this one.
pub fn from(folder: &Path) -> Vec<processes::Process> {
    let me = std::process::id();
    let mut all = processes::all();
    all.retain(|one| {
        let path = || Handle::to_look(one.id).and_then(|handle| handle.path());
        one.id != me && path().is_some_and(|path| is_in(&path, folder))
    });
    all
}

fn is_in(path: &Path, folder: &Path) -> bool {
    let (path, folder) = (path.to_string_lossy(), folder.to_string_lossy());
    let start = path.get(..folder.len()).unwrap_or_default();
    start.eq_ignore_ascii_case(&folder) && path[folder.len()..].starts_with('\\')
}

/// Asks the windows of that copy to close, and waits. The administrator program finishes what it is doing. The icon has
/// nothing to lose: if it does not hear, it is ended.
pub fn close(folder: &Path) -> Result<()> {
    const LONGEST: Duration = Duration::from_secs(20);
    const ICON_LONGEST: Duration = Duration::from_secs(3);
    let start = Instant::now();
    loop {
        let open = from(folder);
        if open.is_empty() {
            return Ok(());
        }
        if start.elapsed() > LONGEST {
            return Err(in_use());
        }
        for title in [WINDOW, SMALL, ICON, METER] {
            if let Some(window) = ours::find_in(folder, title) {
                window.close();
            }
        }
        if start.elapsed() > ICON_LONGEST {
            let icons =
                open.iter().filter(|one| one.name.eq_ignore_ascii_case("OptiEleven-Tray.exe"));
            for icon in icons {
                end(icon.id);
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn end(process: u32) {
    if let Some(process) = Handle::open(process, PROCESS_TERMINATE) {
        // SAFETY: the handle is open.
        let _ = unsafe { TerminateProcess(process.0, 0) };
    }
}

/// A program that this one opened.
pub struct Started(Handle);

impl Started {
    /// With what it ended. `None`: it is still open after that time.
    pub fn wait(&self, longest: Duration) -> Option<u32> {
        let mut code = 0;
        // SAFETY: the handle is open, and the place for the number lives through the call.
        unsafe {
            let ended = WaitForSingleObject(self.0.0, longest.as_millis() as u32) == WAIT_OBJECT_0;
            (ended && GetExitCodeProcess(self.0.0, &mut code).is_ok()).then_some(code)
        }
    }

    pub fn end(&self) {
        // SAFETY: the handle is open.
        let _ = unsafe { TerminateProcess(self.0.0, 1) };
    }
}

/// This program has administrator rights.
pub fn is_administrator() -> bool {
    let (mut token, mut is) = (HANDLE::default(), TOKEN_ELEVATION::default());
    let mut size = size_of::<TOKEN_ELEVATION>() as u32;
    // SAFETY: the place has the size that is said, and the handle is closed once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let token = Handle(token);
        let place = Some((&raw mut is).cast());
        GetTokenInformation(token.0, TokenElevation, place, size, &mut size).is_ok()
            && is.TokenIsElevated != 0
    }
}

/// Windows asks the person, and the program opens with administrator rights. `Err(true)`: the person said no.
pub fn open_as_administrator(
    program: &Path,
    arguments: &str,
) -> std::result::Result<Started, bool> {
    let (file, arguments) = (HSTRING::from(program), HSTRING::from(arguments));
    let mut what = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        // SAFETY: no arguments.
        hwnd: unsafe { GetForegroundWindow() },
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: the texts live until the call ends, and the handle is closed once.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        ShellExecuteExW(&mut what)
    }
    .map_err(|e| e.code() == ERROR_CANCELLED.to_hresult())?;
    Ok(Started(Handle(what.hProcess)))
}

/// Opens a program as the desk of Windows does: without administrator rights, although this one has them.
pub fn open_as_person(program: &Path, arguments: &str) -> Result<Started> {
    let started = with_the_desk(program, arguments).or_else(|e| {
        // there is no desk: a server, or Windows is opening it again
        // SAFETY: no arguments.
        if unsafe { GetShellWindow() }.is_invalid() { plain(program, arguments) } else { Err(e) }
    });
    started.map_err(|e| Error { message: why(&e), code: Some(e.code().0) })
}

fn with_the_desk(program: &Path, arguments: &str) -> WinResult<Started> {
    let mut process = 0;
    // SAFETY: the places for the answers live through the calls, and each handle is closed once.
    unsafe {
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut process));
        let desk = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)?);
        let mut token = HANDLE::default();
        OpenProcessToken(desk.0, TOKEN_DUPLICATE | TOKEN_QUERY, &mut token)?;
        let token = Handle(token);
        let rights = TOKEN_QUERY
            | TOKEN_DUPLICATE
            | TOKEN_ASSIGN_PRIMARY
            | TOKEN_ADJUST_DEFAULT
            | TOKEN_ADJUST_SESSIONID;
        let mut own = HANDLE::default();
        DuplicateTokenEx(token.0, rights, None, SecurityImpersonation, TokenPrimary, &mut own)?;
        let own = Handle(own);
        let mut line = line(program, arguments);
        let folder = HSTRING::from(program.parent().unwrap_or(program));
        let start = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut done = PROCESS_INFORMATION::default();
        CreateProcessWithTokenW(
            own.0,
            CREATE_PROCESS_LOGON_FLAGS(0),
            &HSTRING::from(program),
            Some(PWSTR(line.as_mut_ptr())),
            CREATE_UNICODE_ENVIRONMENT,
            None,
            &folder,
            &start,
            &mut done,
        )?;
        drop(Handle(done.hThread));
        Ok(Started(Handle(done.hProcess)))
    }
}

fn plain(program: &Path, arguments: &str) -> WinResult<Started> {
    use std::os::windows::process::CommandExt;
    let child = std::process::Command::new(program).raw_arg(arguments).spawn()?;
    // SAFETY: the process cannot go away while `child` lives.
    let process = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE,
            false,
            child.id(),
        )?
    };
    Ok(Started(Handle(process)))
}

fn line(program: &Path, arguments: &str) -> Vec<u16> {
    let quote = u16::from(b'"');
    let mut line = vec![quote];
    line.extend(program.as_os_str().encode_wide());
    line.push(quote);
    line.extend(format!(" {arguments}").encode_utf16());
    line.push(0);
    line
}
