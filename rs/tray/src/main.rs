//! `OptiEleven-Tray.exe`: the icon next to the clock. It has no administrator rights, draws nothing and stays small: its window
//! is `OptiEleven.exe --small`, another program that only lives while it is open.

#![windows_subsystem = "windows"]

mod menu;
mod watch;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use optieleven_bar::moment::{self, Moment};
use optieleven_bar::{Bar, Button, Place, Said};
use optieleven_core::folders::Folders;
use optieleven_core::icon::{
    Screen, Wants, Watch, set_start, set_task, starts, startup_folder, task_starts,
};
use optieleven_core::install::removal::{QUIET, REMOVE, remove};
use optieleven_core::install::{Ended, is_installed};
use optieleven_core::live::memory;
use optieleven_core::ours::{self, Lock};
use optieleven_core::real::{RealSystem, system_folder};
use optieleven_core::session::person;
use optieleven_core::size::growing;
use optieleven_core::tools::defaults::{self, Kept, Kind};
use optieleven_core::tools::toolbox::Tool;
use optieleven_core::words::{Words, language, windows_language};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_NONE, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFY_ICON_DATA_FLAGS,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use menu::Choice;
use watch::Popups;

/// The Store installs and removes it, and only the package sees a link to open with Windows.
const STORE: bool = cfg!(feature = "store");

/// What the icon sends to its window.
const ICON: u32 = WM_APP + 1;
/// The same as `NIN_SELECT`, with the keyboard.
const KEY_SELECT: u32 = NIN_SELECT | 1;
const TIMER: usize = 1;
/// While there are windows to look at.
const SOON: usize = 2;
/// While the bar is there.
const PULSE: usize = 3;
const KEYS: i32 = 1;

struct Tray {
    window: HWND,
    words: Words,
    folder: Option<PathBuf>,
    watch: Watch,
    wants: Wants,
    since: Instant,
    /// Windows sends it when the taskbar starts again, without any icon.
    taskbar: u32,
    changed: u32,
    freed: u32,
    popups: Option<Popups>,
    /// With what it says of each button.
    bar: Option<(Bar, [String; 3])>,
    /// The page that a click on the last notice opens.
    about: Option<&'static str>,
}

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}

/// Taking OptiEleven out: this is a copy outside of its folder.
fn take_out(quiet: bool) {
    let ended = remove();
    // who said no to Windows knows it
    if quiet || matches!(ended, Ended::Done | Ended::Refused) {
        return;
    }
    let why = if ended == Ended::Open {
        ended.why()
    } else {
        "No se pudo quitar OptiEleven. Reinicia el PC y prueba otra vez."
    };
    let text = HSTRING::from(Words::new(&windows_language()).t(why));
    // SAFETY: the texts live through the call.
    unsafe { MessageBoxW(None, &text, w!("OptiEleven"), MB_ICONWARNING | MB_SETFOREGROUND) };
}

fn main() -> windows::core::Result<()> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if !STORE && words.first().is_some_and(|word| word == REMOVE) {
        take_out(words.get(1).is_some_and(|word| word == QUIET));
        return Ok(());
    }
    let Some(_only) = Lock::take(ours::ICON) else { return Ok(()) };
    // Windows does not let anybody rename the folder where a program is, and an update has to
    if let Ok(folder) = system_folder() {
        let _ = std::env::set_current_dir(folder);
    }
    let class = w!("OptiElevenTray");
    // SAFETY: the texts are fixed, and the window lives until its messages end.
    unsafe {
        let program: HINSTANCE = GetModuleHandleW(None)?.into();
        let about = WNDCLASSW {
            lpfnWndProc: Some(heard),
            hInstance: program,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&about);
        // Hidden, and not one of only messages: those do not hear that the taskbar started again.
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(ours::ICON),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(program),
            None,
        )?;
        let mut tray = Tray::new(window);
        tray.read();
        tray.add();
        tray.welcome();
        TRAY.set(Some(tray));
        SetTimer(Some(window), TIMER, 60_000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

unsafe extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_DESTROY => {
            // SAFETY: no pointers.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        WM_CLOSE => {
            with(|tray| tray.leave());
            // SAFETY: it is the one of this program.
            let _ = unsafe { DestroyWindow(window) };
            return LRESULT(0);
        }
        // the low part is what happened
        ICON => match l.0 as u32 & 0xffff {
            NIN_SELECT | KEY_SELECT => open(&["--small"]),
            NIN_BALLOONUSERCLICK => {
                let mut page = None;
                with(|tray| page = tray.about.take());
                if let Some(page) = page {
                    open(&["--page", page]);
                }
            }
            WM_CONTEXTMENU => {
                let at = (w.0 as u16 as i16, (w.0 >> 16) as u16 as i16);
                ask(window, at.0.into(), at.1.into());
            }
            _ => {}
        },
        WM_HOTKEY => open(&["--small"]),
        WM_TIMER => with(|tray| match w.0 {
            SOON => tray.soon(),
            PULSE => tray.pulse(),
            _ => tray.look(),
        }),
        _ => with(|tray| {
            if message == tray.taskbar {
                tray.add();
            } else if message == tray.changed {
                tray.read();
            } else if message == tray.freed {
                tray.show_freed(w.0 as u64);
            }
        }),
    }
    // SAFETY: what Windows sent goes on to Windows.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// Nothing while the window is being made, or if a menu is open and this came in the middle.
fn with(what: impl FnOnce(&mut Tray)) {
    TRAY.with(|tray| {
        if let Ok(mut tray) = tray.try_borrow_mut()
            && let Some(tray) = tray.as_mut()
        {
            what(tray);
        }
    });
}

/// The menu, and what the person chose in it.
fn ask(window: HWND, x: i32, y: i32) {
    let link = if STORE {
        task_starts()
    } else {
        startup_folder().is_ok_and(|folder| starts(&system(), &folder))
    };
    let mut lines = None;
    with(|tray| lines = Some((menu::lines(&tray.words, link), tray.words.right_to_left())));
    let Some((lines, right_to_left)) = lines else { return };
    // without keeping the tray: while the menu is open, other messages come
    match menu::open(window, &lines, right_to_left, x, y) {
        Some(Choice::Small) => open(&["--small"]),
        Some(Choice::Whole) => open(&[]),
        Some(Choice::Start) => {
            let program = std::env::current_exe().unwrap_or_default();
            let done = if STORE {
                set_task(!link)
            } else {
                startup_folder()
                    .and_then(|folder| set_start(&mut system(), &folder, &program, !link))
            };
            if let Err(e) = done {
                with(|tray| {
                    let text = tray.words.t("No se pudo cambiar el inicio con Windows.");
                    tray.say(&format!("{text}\n{}", tray.words.t(&e.message)));
                });
            }
        }
        Some(Choice::Exit) => {
            for title in [ours::SMALL, ours::WINDOW, ours::METER] {
                if let Some(window) = ours::find(title) {
                    window.close();
                }
            }
            // SAFETY: it is the one of this program.
            let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        None => {}
    }
}

fn system() -> RealSystem {
    RealSystem::new(Box::new(|_, _| {}))
}

/// If it is open already, the new one brings it to the front and leaves.
fn open(which: &[&str]) {
    ours::let_others_show();
    let program = std::env::current_exe().map(|own| own.with_file_name("OptiEleven.exe"));
    if let Ok(program) = program {
        let _ = Command::new(program).args(which).spawn();
    }
}

impl Tray {
    fn new(window: HWND) -> Self {
        // SAFETY: the text is fixed.
        let taskbar = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        Self {
            window,
            words: Words::new("en"),
            folder: Folders::of_this_pc().ok().map(|folders| folders.user),
            watch: Watch::default(),
            wants: Wants::default(),
            since: Instant::now(),
            taskbar,
            changed: ours::changed(),
            freed: ours::freed(),
            popups: None,
            bar: None,
            about: None,
        }
    }

    /// The preferences, at the start and when the window changes them.
    fn read(&mut self) {
        self.wants = self.folder.as_deref().map(Wants::load).unwrap_or_default();
        self.words = Words::new(language(self.wants.language.as_deref(), &windows_language()));
        // SAFETY: the window is of this thread.
        unsafe {
            let _ = UnregisterHotKey(Some(self.window), KEYS);
            if self.wants.keys {
                // if another program has them already, they stay with it
                let both = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
                let _ = RegisterHotKey(Some(self.window), KEYS, both, 'B'.into());
            }
        }
        self.start_popups();
        self.start_bar();
        // it reads the preferences by itself, and leaves when it is not wanted. If there is one, the new one leaves
        if self.wants.meter && ours::find(ours::METER).is_none() {
            open(&["--meter"]);
        }
        self.look_at_defaults();
    }

    fn start_popups(&mut self) {
        let Some(folder) = self.folder.as_deref().filter(|_| self.wants.popups) else {
            self.popups = None;
            return;
        };
        match &mut self.popups {
            Some(popups) => popups.read(),
            none => *none = Popups::start(folder),
        }
    }

    /// One that has just appeared, or that came to the front.
    fn appeared(&mut self, window: HWND, front: bool) {
        if self.popups.as_mut().is_some_and(|popups| popups.appeared(window, front)) {
            // SAFETY: the window is of this thread.
            unsafe { SetTimer(Some(self.window), SOON, 250, None) };
        }
    }

    fn soon(&mut self) {
        if !self.popups.as_mut().is_some_and(Popups::tick) {
            // SAFETY: the window is of this thread.
            let _ = unsafe { KillTimer(Some(self.window), SOON) };
        }
    }

    fn start_bar(&mut self) {
        if !self.wants.bar {
            self.bar = None;
            // SAFETY: the window is of this thread.
            let _ = unsafe { KillTimer(Some(self.window), PULSE) };
            return;
        }
        let texts = ["Liberar memoria", "Recortar la pantalla", "Abrir la ventana pequeña"]
            .map(|text| self.words.t(text));
        // another language
        if self.bar.as_ref().is_some_and(|(_, old)| *old == texts) {
            return;
        }
        self.bar = None;
        let file = self.folder.as_deref().map(|folder| folder.join("bar.json"));
        let place: Option<Place> = file
            .as_deref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok());
        let say = move |said| match said {
            Said::Pressed(Button::Free) => {
                // `spawn` would end the icon when there is no memory for a thread, and that is when this is pressed
                let _ = std::thread::Builder::new().spawn(|| ours::tell_freed(person::free()));
            }
            Said::Pressed(Button::Cut) => {
                Tool::Cut.open();
            }
            Said::Pressed(Button::Open) => open(&["--small"]),
            Said::Moved(place) => {
                if let (Some(file), Ok(text)) = (&file, serde_json::to_string(&place)) {
                    let _ = std::fs::write(file, text);
                }
            }
        };
        let bar = Bar::open(place, texts.clone(), used(), Box::new(say)).ok();
        self.bar = bar.map(|bar| (bar, texts));
        // SAFETY: the window is of this thread.
        unsafe { SetTimer(Some(self.window), PULSE, 2_000, None) };
        self.pulse();
    }

    fn pulse(&self) {
        if let Some((bar, _)) = &self.bar {
            bar.hide(Screen::now() == Screen::Busy);
            bar.tell(used());
        }
    }

    /// Whether another app opens now what one that the person chose opened.
    fn look_at_defaults(&mut self) {
        let Some(folder) = self.folder.clone().filter(|_| self.wants.defaults) else { return };
        let mut kept = Kept::load(&folder);
        let old = kept.clone();
        let now = defaults::read();
        let changed = kept.look(&now, &defaults::is_there);
        if kept != old {
            let _ = kept.save(&folder);
        }
        let text = |kind: &Kind| {
            let (now, before) = (now.get(kind)?, kept.before.get(kind)?);
            let what = self.words.t(kind.name());
            Some(
                self.words
                    .with("{0}: ahora es {1}. Antes era {2}.", &[&what, &now.name, &before.name]),
            )
        };
        let texts: Vec<_> = changed.iter().filter_map(text).collect();
        if !texts.is_empty() {
            self.say(&texts.join("\n"));
            self.about = Some("tools");
        }
    }

    fn data(&self, flags: NOTIFY_ICON_DATA_FLAGS) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: flags,
            uCallbackMessage: ICON,
            ..Default::default()
        }
    }

    fn add(&self) {
        let mut data = self.data(NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP);
        write(&mut data.szTip, "OptiEleven");
        // SAFETY: the picture is inside of this program, and `data` lives through the calls.
        unsafe {
            let (width, height) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let program = GetModuleHandleW(None).unwrap_or_default();
            // the number that the build gives to the icon of a program
            let name = PCWSTR(std::ptr::without_provenance(1));
            let picture =
                LoadImageW(Some(program.into()), name, IMAGE_ICON, width, height, LR_SHARED);
            data.hIcon = picture.map(|picture| HICON(picture.0)).unwrap_or_default();
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    fn say(&mut self, text: &str) {
        self.about = None;
        let mut data = self.data(NIF_INFO);
        write(&mut data.szInfoTitle, "OptiEleven");
        write(&mut data.szInfo, text);
        data.dwInfoFlags = NIIF_NONE;
        // SAFETY: `data` lives through the call.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    /// Only once, also for who comes from 2.9: the same file says so.
    fn welcome(&mut self) {
        let Some(folder) = self.folder.as_deref().and_then(|folder| folder.parent()) else {
            return;
        };
        let note = folder.join("tray.txt");
        if !note.exists() {
            let _ = std::fs::create_dir_all(folder);
            let _ = std::fs::write(note, "");
            let mut text = self.words.t("Haz clic en este icono para liberar memoria. Si no lo ves, está dentro de la flecha junto al reloj: arrástralo fuera.");
            let own = std::env::current_exe().ok();
            if own.as_deref().and_then(Path::parent).is_some_and(is_installed) {
                let more =
                    self.words.t("Se abre con Windows: puedes quitarlo con el botón derecho.");
                text = format!("{text} {more}");
            }
            self.say(&text);
        }
    }

    /// Each minute.
    fn look(&mut self) {
        self.look_at_defaults();
        if !self.wants.low_memory {
            self.watch = Watch::default();
            return;
        }
        if self.watch.is_due(used(), Screen::now(), self.since.elapsed()) {
            // it looks at every program: the menu does not wait for that
            let _ = std::thread::Builder::new().spawn(|| {
                // nobody asked for it: only what is worth a look
                let bytes = person::free();
                if bytes >= 200 << 20 {
                    ours::tell_freed(bytes);
                }
            });
        }
    }

    /// Not over a game, a video or a presentation.
    fn show_freed(&self, bytes: u64) {
        if Screen::now() == Screen::Busy {
            return;
        }
        let now = memory();
        // so little comes and goes by itself: how much there is says more
        let (bytes, label) = if bytes < 50_000_000 {
            (now.free, "Memoria libre ahora")
        } else {
            (bytes.min(now.total), "Memoria liberada")
        };
        let language = self.words.language();
        moment::show(Moment {
            number: Box::new(move |part| growing(bytes, part.into(), language)),
            label: self.words.t(label),
            right_to_left: self.words.right_to_left(),
            light: None,
            still: false,
        });
    }

    fn leave(&self) {
        // SAFETY: `data` lives through the call.
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data(NOTIFY_ICON_DATA_FLAGS(0))) };
    }
}

/// The part of the memory in use, from 0 to 1.
fn used() -> f64 {
    let memory = memory();
    if memory.total == 0 { 0.0 } else { 1.0 - memory.free as f64 / memory.total as f64 }
}

/// What fits, and a zero at the end.
fn write(place: &mut [u16], text: &str) {
    let most = place.len() - 1;
    let text: Vec<u16> = text.encode_utf16().take(most).collect();
    place[..text.len()].copy_from_slice(&text);
    place[text.len()] = 0;
}
