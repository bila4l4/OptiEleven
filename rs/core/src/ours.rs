//! The windows of OptiEleven that are open. A copy in another folder is another program, and has its own.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW,
    EnumWindows, GetMessageW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, PostMessageW,
    RegisterClassW, RegisterWindowMessageW, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    WINDOW_EX_STYLE, WM_CLOSE, WNDCLASSW, WS_OVERLAPPED,
};
use windows::core::{BOOL, HSTRING, w};

use crate::processes::Handle;

/// The titles of each one, the same in every language.
pub const WINDOW: &str = "OptiEleven";
pub const SMALL: &str = "OptiEleven Boost";
/// The one over the games, that takes no clicks.
pub const METER: &str = "OptiEleven Meter";
/// Nobody sees this one either: through it, the small window tells the whole one what to show.
const PLACES: &str = "OptiEleven Places";
/// Nobody sees this window: it is the one that has the icon.
pub const ICON: &str = "OptiEleven Icon";

fn folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(PathBuf::from)
}

/// While it lives, nobody else in this folder can have the one with the same name.
pub struct Lock(HANDLE);

impl Lock {
    pub fn take(name: &str) -> Option<Self> {
        let folder = folder().unwrap_or_default().to_string_lossy().to_lowercase();
        // short, and without the bars that Windows does not take in a name
        let folder = folder.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        let name = HSTRING::from(format!(r"Local\OptiEleven-{folder:x}-{name}"));
        // SAFETY: the name lives through the calls, and the handle is closed with the lock.
        unsafe {
            let handle = CreateMutexW(None, false, &name).ok()?;
            let was_there = GetLastError() == ERROR_ALREADY_EXISTS;
            let lock = Self(handle);
            (!was_there).then_some(lock)
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: it is open, and nobody uses it after this.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window(isize);

/// The one with that title, of a program in the same folder as this one.
pub fn find(title: &str) -> Option<Window> {
    find_in(&folder()?, title)
}

/// The same, of a program in that folder.
pub fn find_in(folder: &Path, title: &str) -> Option<Window> {
    struct Search<'a> {
        title: &'a str,
        folder: &'a Path,
        found: Option<Window>,
    }
    unsafe extern "system" fn one(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: it is the one of below, that waits until this ends.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut text = [0; 64];
        // SAFETY: the text lives through the call.
        let length = unsafe { GetWindowTextW(window, &mut text) }.max(0) as usize;
        if String::from_utf16_lossy(&text[..length]) != search.title {
            return true.into();
        }
        let mut process = 0;
        // SAFETY: the place lives through the call.
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        let program = Handle::to_look(process).and_then(|handle| handle.path());
        let is_ours = program.as_deref().and_then(|program| program.parent()).is_some_and(|own| {
            own.to_string_lossy().eq_ignore_ascii_case(&search.folder.to_string_lossy())
        });
        if is_ours {
            search.found = Some(Window(window.0 as isize));
        }
        (!is_ours).into()
    }
    let mut search = Search { title, folder, found: None };
    // SAFETY: the search lives through the call. That it stops before the end is not a failure.
    let _ = unsafe { EnumWindows(Some(one), LPARAM(&raw mut search as isize)) };
    search.found
}

/// The one that has the lock can be still opening.
pub fn show_soon(title: &str) -> bool {
    const LONG: Duration = Duration::from_secs(10);
    let start = Instant::now();
    loop {
        if let Some(window) = find(title) {
            window.show();
            return true;
        }
        if start.elapsed() > LONG {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The window that is open already goes to that place. `place`: its number, that both know.
pub fn go_soon(place: usize) -> bool {
    const LONG: Duration = Duration::from_secs(10);
    let start = Instant::now();
    loop {
        if let Some(window) = find(PLACES) {
            window.post(to_place(), place);
            return true;
        }
        if start.elapsed() > LONG {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Hears `go_soon` while the program lives. Any program of the person can send one, so it only chooses a page.
pub fn hear_places(says: impl Fn(usize) + Send + 'static) {
    type Says = Box<dyn Fn(usize)>;
    thread_local! { static SAYS: RefCell<Option<Says>> = const { RefCell::new(None) }; }
    unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if message == to_place() {
            SAYS.with_borrow(|says| says.iter().for_each(|says| says(w.0)));
            return LRESULT(0);
        }
        // SAFETY: what Windows gave, as it came.
        unsafe { DefWindowProcW(window, message, w, l) }
    }
    std::thread::spawn(move || {
        SAYS.set(Some(Box::new(says)));
        let class = w!("OptiElevenPlaces");
        // SAFETY: the texts and the function live as long as the program, and the window is of this thread.
        unsafe {
            let about =
                WNDCLASSW { lpfnWndProc: Some(heard), lpszClassName: class, ..Default::default() };
            RegisterClassW(&about);
            let title = HSTRING::from(PLACES);
            let look = WINDOW_EX_STYLE(0);
            let window = CreateWindowExW(
                look,
                class,
                &title,
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            );
            let mut message = Default::default();
            while window.is_ok() && GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
        }
    });
}

fn to_place() -> u32 {
    // SAFETY: the text is fixed.
    unsafe { RegisterWindowMessageW(w!("OptiEleven.Place")) }
}

/// The program that this one opens now can put its window in front.
pub fn let_others_show() {
    // SAFETY: no pointers. If Windows says no, the window opens behind.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

/// The preferences changed: the icon reads them again.
pub fn tell_icon() {
    if let Some(window) = find(ICON) {
        window.post(changed(), 0);
    }
}

/// Memory was freed: the icon shows it on the desktop. Any program of the person can send one, so it only shows a number.
pub fn tell_freed(bytes: u64) {
    if let Some(window) = find(ICON) {
        window.post(freed(), usize::try_from(bytes).unwrap_or(usize::MAX));
    }
}

/// The number of the message that `tell_freed` sends.
pub fn freed() -> u32 {
    // SAFETY: the text is fixed.
    unsafe { RegisterWindowMessageW(w!("OptiEleven.Freed")) }
}

/// The number of the message that `tell_icon` sends.
pub fn changed() -> u32 {
    // SAFETY: the text is fixed.
    unsafe { RegisterWindowMessageW(w!("OptiEleven.Changed")) }
}

impl Window {
    fn handle(self) -> HWND {
        HWND(self.0 as _)
    }

    /// In front of the rest, also if it was minimized.
    pub fn show(self) {
        // SAFETY: a window that is not there any more only makes them fail.
        unsafe {
            let how = if IsIconic(self.handle()).as_bool() { SW_RESTORE } else { SW_SHOW };
            let _ = ShowWindow(self.handle(), how);
            let _ = SetForegroundWindow(self.handle());
        }
    }

    /// As its X does.
    pub fn close(self) {
        self.post(WM_CLOSE, 0);
    }

    fn post(self, message: u32, what: usize) {
        // SAFETY: a window that is not there any more only makes it fail.
        let _ = unsafe { PostMessageW(Some(self.handle()), message, WPARAM(what), LPARAM(0)) };
    }
}
