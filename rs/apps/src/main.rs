//! `OptiEleven-Apps.exe`: the installer for another PC. OptiEleven puts the list of its programs at its end
//! (`programs::carry`). It asks for an administrator once, installs them with winget one after another, and says how it went.
//!
//! `-Quiet` does it without a window, and ends with the number of programs that were not installed.

#![windows_subsystem = "windows"]

mod work;

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use optieleven_core::install::Ended;
use optieleven_core::install::running::{is_administrator, open_as_administrator};
use optieleven_core::programs::carry::carried;
use optieleven_core::programs::winget::install_code;
use optieleven_core::words::{Words, windows_language};
use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDI_APPLICATION, LoadIconW, SendMessageW};
use windows::core::{HRESULT, HSTRING, PCWSTR};

use work::{Job, WITHOUT_ADMINISTRATOR};

const ELEVATED: &str = "--elevated";
const NO_LIST: &str = "Este instalador no tiene programas. Créalo otra vez con OptiEleven.";
const AGAIN: i32 = 100;

fn main() -> ExitCode {
    // before anything else: no library from the folder of the downloads
    // SAFETY: no pointers.
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_err() {
        return ExitCode::FAILURE;
    }
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if let [WITHOUT_ADMINISTRATOR, id] = words.as_slice() {
        // all of the code, and not only its last byte
        std::process::exit(install_code(id));
    }
    let quiet = words.iter().any(|word| word.eq_ignore_ascii_case("-quiet"));
    let Ok(me) = std::env::current_exe() else { return ExitCode::FAILURE };
    let apps = std::fs::read(&me).map(|file| carried(&file)).unwrap_or_default();
    let language = Words::new(&windows_language());
    if apps.is_empty() {
        return stopped(language, quiet, NO_LIST);
    }
    if !is_administrator() && words.first() != Some(&ELEVATED) {
        // the one with the permission has its own window
        let more = if quiet { "--elevated -quiet" } else { ELEVATED };
        return match open_as_administrator(&me, more) {
            Ok(other) if quiet => {
                let left = other.wait(Duration::from_hours(12)).unwrap_or(u32::MAX);
                ExitCode::from(u8::try_from(left).unwrap_or(u8::MAX))
            }
            Ok(_) => ExitCode::SUCCESS,
            Err(true) => stopped(language, quiet, Ended::Refused.why()),
            Err(false) => stopped(language, quiet, Ended::Failed.why()),
        };
    }
    let job = Arc::new(Job::new(apps, language));
    if quiet {
        job.run();
    } else {
        show(&job);
    }
    ExitCode::from(u8::try_from(job.left()).unwrap_or(u8::MAX))
}

fn stopped(words: Words, quiet: bool, why: &str) -> ExitCode {
    if !quiet {
        let page = Page { title: words.t(why), rtl: words.right_to_left(), ..Page::default() };
        // SAFETY: the page is never freed.
        let _ = unsafe { TaskDialogIndirect(page.keep(0), None, None, None) };
    }
    ExitCode::from(u8::MAX)
}

/// What a page of the window of Windows says.
#[derive(Default)]
struct Page {
    title: String,
    text: String,
    /// The list that is folded, and the words that unfold it.
    all: Option<(String, String)>,
    /// It is working: it has a bar, and it can be stopped.
    works: bool,
    /// The words of the button that tries again.
    again: Option<String>,
    rtl: bool,
}

impl Page {
    /// Windows reads it while the page is there, and there are only a few in the life of the program: they are never freed.
    fn keep(self, window: isize) -> &'static TASKDIALOGCONFIG {
        let text = |text: String| PCWSTR(Box::leak(Box::new(HSTRING::from(text))).as_ptr());
        let mut flags = TDF_ALLOW_DIALOG_CANCELLATION
            | TDF_CAN_BE_MINIMIZED
            | TDF_SIZE_TO_CONTENT
            | TDF_USE_HICON_MAIN;
        if self.works {
            flags |= TDF_SHOW_PROGRESS_BAR | TDF_CALLBACK_TIMER;
        }
        if self.rtl {
            flags |= TDF_RTL_LAYOUT;
        }
        // SAFETY: the icon is the first of this program, and Windows frees it when it ends.
        let icon = unsafe {
            let me = GetModuleHandleW(None).unwrap_or_default();
            LoadIconW(Some(me.into()), PCWSTR(std::ptr::without_provenance(1)))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default()
        };
        let mut page = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            dwFlags: flags,
            dwCommonButtons: if self.works { TDCBF_CANCEL_BUTTON } else { TDCBF_CLOSE_BUTTON },
            pszWindowTitle: text("OptiEleven".into()),
            Anonymous1: TASKDIALOGCONFIG_0 { hMainIcon: icon },
            pszMainInstruction: text(self.title),
            pszContent: text(self.text),
            pfCallback: (window != 0).then_some(heard),
            lpCallbackData: window,
            ..Default::default()
        };
        if let Some((all, unfold)) = self.all {
            page.pszExpandedInformation = text(all);
            page.pszCollapsedControlText = text(unfold);
        }
        if let Some(again) = self.again {
            let button = TASKDIALOG_BUTTON { nButtonID: AGAIN, pszButtonText: text(again) };
            page.cButtons = 1;
            page.pButtons = Box::leak(Box::new(button));
        }
        Box::leak(Box::new(page))
    }
}

struct Window {
    job: Arc<Job>,
    works: Cell<bool>,
    shown: RefCell<String>,
}

impl Window {
    fn page(&self) -> &'static TASKDIALOGCONFIG {
        let works = self.works.get();
        let page = if works { self.job.working() } else { self.job.ended() };
        self.shown.replace(page.text.clone());
        page.keep(std::ptr::from_ref(self) as isize)
    }

    fn begin(&self) {
        self.works.set(true);
        self.job.again();
        let job = self.job.clone();
        std::thread::spawn(move || job.run());
    }

    fn go(&self, to: HWND) {
        send(to, TDM_NAVIGATE_PAGE, 0, std::ptr::from_ref(self.page()) as isize);
    }

    /// Several times each second.
    fn tick(&self, to: HWND) {
        if !self.works.get() {
            return;
        }
        if !self.job.is_working() {
            self.works.set(false);
            return self.go(to);
        }
        let text = self.job.working().text;
        if *self.shown.borrow() != text {
            let words = HSTRING::from(&text);
            send(to, TDM_SET_ELEMENT_TEXT, TDE_CONTENT.0 as usize, words.as_ptr() as isize);
            send(to, TDM_SET_PROGRESS_BAR_POS, self.job.gone(), 0);
            self.shown.replace(text);
        }
    }
}

fn send(to: HWND, what: TASKDIALOG_MESSAGES, first: usize, second: isize) {
    // SAFETY: the window is open, and what the numbers point to lives through the call.
    unsafe { SendMessageW(to, what.0 as u32, Some(WPARAM(first)), Some(LPARAM(second))) };
}

unsafe extern "system" fn heard(
    from: HWND,
    what: u32,
    first: WPARAM,
    _: LPARAM,
    window: isize,
) -> HRESULT {
    // SAFETY: it is the window of `show`, which waits until this one closes.
    let window = unsafe { &*(window as *const Window) };
    match TASKDIALOG_NOTIFICATIONS(what as i32) {
        TDN_CREATED | TDN_NAVIGATED if window.works.get() => {
            let all = window.job.all() as isize;
            send(from, TDM_SET_PROGRESS_BAR_RANGE, 0, all << 16);
        }
        TDN_TIMER => window.tick(from),
        TDN_BUTTON_CLICKED if first.0 == AGAIN as usize => {
            window.begin();
            window.go(from);
            return S_FALSE;
        }
        // half a program is worse: the one that is going on ends first
        TDN_BUTTON_CLICKED if first.0 == IDCANCEL.0 as usize && window.works.get() => {
            window.job.stop();
            return S_FALSE;
        }
        _ => {}
    }
    S_OK
}

fn show(job: &Arc<Job>) {
    let window =
        Window { job: job.clone(), works: Cell::new(true), shown: RefCell::new(String::new()) };
    window.begin();
    // SAFETY: the page is never freed, and the window lives through the call.
    let shown = unsafe { TaskDialogIndirect(window.page(), None, None, None) };
    if shown.is_err() {
        // without a window it installs them the same
        while job.is_working() {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}
