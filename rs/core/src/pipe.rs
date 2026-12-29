//! The pipe between the window and the administrator program.
//!
//! The window makes it and the administrator program connects, so nothing with administrator rights listens. Only the
//! account of the window, SYSTEM and Administrators can open it, only from this PC and only once. Then each side checks
//! which program is on the other.

use std::io::{Error as IoError, Read, Result as IoResult, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, GENERIC_READ,
    GENERIC_WRITE, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE,
    OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{
    CreateEventW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::core::{Error as WinError, HSTRING, PWSTR, Result as WinResult};

use crate::link::is_pipe_name;
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

use crate::security::{Descriptor, account_of};
use crate::system::{Error, Result, why};

const BUFFER: u32 = 64 * 1024;

/// The account that runs this program, as text (SID).
pub fn this_account() -> Result<String> {
    crate::security::this_account().map_err(|e| failed(&e))
}

/// The end of the window, before anyone connects.
pub struct Listener(Handle);

impl Listener {
    pub fn new(name: &str) -> Result<Self> {
        let path = path_of(name)?;
        let make = || {
            let me = crate::security::this_account()?;
            let rights =
                Descriptor::new(&format!("D:P(A;;GRGW;;;{me})(A;;GA;;;SY)(A;;GRGW;;;BA)"))?;
            // SAFETY: the name and the rights live until Windows has made the pipe.
            let pipe = unsafe {
                CreateNamedPipeW(
                    &path,
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    BUFFER,
                    BUFFER,
                    0,
                    Some(&rights.attributes()),
                )
            };
            if pipe.is_invalid() { Err(WinError::from_thread()) } else { Ok(Self(Handle(pipe))) }
        };
        make().map_err(|e| failed(&e))
    }

    pub fn wait(self, limit: Duration) -> Result<Connection> {
        let pipe = self.0;
        let connect = || {
            let event = new_event()?;
            let mut state = OVERLAPPED { hEvent: event.0, ..Default::default() };
            // SAFETY: `state` and the event outlive the operation: if it is pending, this waits until it ends or is cancelled.
            unsafe {
                match ConnectNamedPipe(pipe.0, Some(&mut state)) {
                    Ok(()) => return Ok(()),
                    Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => return Ok(()),
                    Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return Err(e),
                    Err(_) => {}
                }
                let limit = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX - 1);
                if WaitForSingleObject(event.0, limit) != WAIT_OBJECT_0 {
                    let _ = CancelIoEx(pipe.0, Some(&state));
                }
                GetOverlappedResult(pipe.0, &state, &mut 0, true)
            }
        };
        connect().map_err(|e| failed(&e))?;
        Ok(Connection { pipe: Arc::new(pipe), window: true })
    }
}

/// The end of the administrator program.
pub fn connect(name: &str) -> Result<Connection> {
    let path = path_of(name)?;
    // SAFETY: the name lives until the call returns. With identification only, whoever made the pipe can see who we are but
    // not act as us, which matters because this side is an administrator.
    let pipe = unsafe {
        CreateFileW(
            &path,
            GENERIC_READ.0 | GENERIC_WRITE.0,
            FILE_SHARE_MODE(0),
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            None,
        )
    };
    let pipe = pipe.map_err(|e| failed(&e))?;
    Ok(Connection { pipe: Arc::new(Handle(pipe)), window: false })
}

pub struct Connection {
    pipe: Arc<Handle>,
    /// This is the end that made the pipe.
    window: bool,
}

impl Connection {
    /// The file of the program on the other side.
    pub fn program(&self) -> Result<PathBuf> {
        let find = || {
            let process = self.other()?;
            let mut buffer = vec![0_u16; 32_768];
            let mut length = buffer.len() as u32;
            // SAFETY: `length` says how much fits in the buffer, and then how much Windows wrote.
            unsafe {
                QueryFullProcessImageNameW(
                    process.0,
                    PROCESS_NAME_WIN32,
                    PWSTR(buffer.as_mut_ptr()),
                    &mut length,
                )?;
            }
            Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])))
        };
        find().map_err(|e| failed(&e))
    }

    /// The account of the other side, as text (SID). The window may not be allowed to ask it about an administrator.
    pub fn account(&self) -> Result<String> {
        // SAFETY: the process stays open during the call.
        self.other().and_then(|process| unsafe { account_of(process.0) }).map_err(|e| failed(&e))
    }

    fn other(&self) -> WinResult<Handle> {
        let mut id = 0;
        // SAFETY: the pipe is open, and Windows writes the number.
        unsafe {
            if self.window {
                GetNamedPipeClientProcessId(self.pipe.0, &mut id)?;
            } else {
                GetNamedPipeServerProcessId(self.pipe.0, &mut id)?;
            }
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).map(Handle)
        }
    }

    /// One part to read and one to write, each for its own thread.
    pub fn split(self) -> (Reader, Writer) {
        (Reader(Arc::clone(&self.pipe)), Writer(self.pipe))
    }
}

pub struct Reader(Arc<Handle>);

impl Read for Reader {
    fn read(&mut self, buffer: &mut [u8]) -> IoResult<usize> {
        // SAFETY: `finish` does not return until Windows is done with `state` and the buffer.
        let done =
            finish(&self.0, |state| unsafe { ReadFile(self.0.0, Some(buffer), None, Some(state)) });
        match done {
            // the other side has closed: that is the end, not a failure
            Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
            other => other.map_err(IoError::from),
        }
    }
}

pub struct Writer(Arc<Handle>);

impl Write for Writer {
    fn write(&mut self, buffer: &[u8]) -> IoResult<usize> {
        // SAFETY: `finish` does not return until Windows is done with `state` and the buffer.
        finish(&self.0, |state| unsafe { WriteFile(self.0.0, Some(buffer), None, Some(state)) })
            .map_err(IoError::from)
    }

    fn flush(&mut self) -> IoResult<()> {
        Ok(())
    }
}

/// Starts something and waits for it. The pipe is overlapped because otherwise Windows does one thing at a time with it, and
/// nothing could be written while another thread waits to read.
fn finish(pipe: &Handle, start: impl FnOnce(*mut OVERLAPPED) -> WinResult<()>) -> WinResult<usize> {
    let event = new_event()?;
    let mut state = OVERLAPPED { hEvent: event.0, ..Default::default() };
    match start(&mut state) {
        Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return Err(e),
        _ => {}
    }
    let mut count = 0;
    // SAFETY: `state` is the one of the operation that has just started on this pipe.
    unsafe { GetOverlappedResult(pipe.0, &state, &mut count, true)? };
    Ok(count as usize)
}

fn new_event() -> WinResult<Handle> {
    // SAFETY: no pointers.
    unsafe { CreateEventW(None, true, false, None).map(Handle) }
}

fn path_of(name: &str) -> Result<HSTRING> {
    if is_pipe_name(name) {
        Ok(HSTRING::from(format!(r"\\.\pipe\{name}")))
    } else {
        Err(Error::new("El nombre del canal no es de OptiEleven."))
    }
}

fn failed(e: &WinError) -> Error {
    Error {
        message: format!("Las dos partes de OptiEleven no pueden hablar entre ellas: {}", why(e)),
        code: Some(e.code().0),
    }
}

/// Closed when it is dropped.
struct Handle(HANDLE);

// SAFETY: a handle of Windows can be used from any thread, and it is only closed once.
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this is the only owner.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The account whose desktop is on the screen, as text (SID): not always the one of this program.
pub fn person_at_the_desk() -> Result<String> {
    let find = || {
        let mut id = 0;
        // SAFETY: Windows writes the number, and the process stays open during the call.
        unsafe {
            GetWindowThreadProcessId(GetShellWindow(), Some(&mut id));
            let shell = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).map(Handle)?;
            account_of(shell.0)
        }
    };
    find().map_err(|e| failed(&e))
}
