//! Hears from Windows which windows appear, to note the ones that come by themselves and to close the ones that the person does
//! not want.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use optieleven_core::about::about;
use optieleven_core::real::system_folder;
use optieleven_core::time::now;
use optieleven_core::tools::popups::{self, Blocked, Fronts, Key, Notes, Shown};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, GA_ROOT, GetAncestor,
    GetForegroundWindow, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

/// A window writes its title a little after it appears.
const SETTLES: Duration = Duration::from_millis(400);
/// What one that was asked to close has to do it.
const CLOSES: Duration = Duration::from_secs(2);

/// Seconds since the person pressed something.
fn idle() -> u64 {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: the structure says its size.
    unsafe {
        if !GetLastInputInfo(&mut last).as_bool() {
            return u64::MAX;
        }
        u64::from(GetTickCount().wrapping_sub(last.dwTime)) / 1000
    }
}

/// While it lives, Windows tells `heard`.
struct Hooks(Vec<HWINEVENTHOOK>);

impl Drop for Hooks {
    fn drop(&mut self) {
        for hook in self.0.drain(..) {
            // SAFETY: it was put once, in this thread.
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

struct New {
    window: HWND,
    idle: u64,
    since: Instant,
}

pub struct Popups {
    _hooks: Hooks,
    folder: PathBuf,
    windows: PathBuf,
    ours: PathBuf,
    fronts: Fronts,
    blocked: Blocked,
    notes: Notes,
    new: Vec<New>,
    closing: Vec<(HWND, Key, Instant)>,
}

unsafe extern "system" fn heard(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    // SAFETY: no pointers.
    let is_whole = object == OBJID_WINDOW.0
        && child == CHILDID_SELF as i32
        && unsafe { GetAncestor(window, GA_ROOT) } == window;
    if is_whole {
        super::with(|tray| tray.appeared(window, event == EVENT_SYSTEM_FOREGROUND));
    }
}

impl Popups {
    /// `folder`: the one of the preferences of the person.
    pub fn start(folder: &Path) -> Option<Self> {
        let hook = |event: u32| {
            let how = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            // SAFETY: the function is of this program, and it is called in this thread.
            let hook = unsafe { SetWinEventHook(event, event, None, Some(heard), 0, 0, how) };
            (!hook.is_invalid()).then_some(hook)
        };
        let hooks = Hooks(
            [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_SHOW].into_iter().filter_map(hook).collect(),
        );
        if hooks.0.len() < 2 {
            return None;
        }
        let mut popups = Self {
            _hooks: hooks,
            folder: folder.into(),
            windows: system_folder().ok()?.parent()?.into(),
            ours: std::env::current_exe().ok()?.parent()?.into(),
            fronts: Fronts::default(),
            blocked: Blocked::load(folder),
            notes: Notes::load(folder),
            new: Vec::new(),
            closing: Vec::new(),
        };
        // SAFETY: no pointers.
        popups.came_front(unsafe { GetForegroundWindow() });
        Some(popups)
    }

    /// The person chose something in the page.
    pub fn read(&mut self) {
        self.blocked = Blocked::load(&self.folder);
        self.notes = Notes::load(&self.folder);
    }

    fn came_front(&mut self, window: HWND) {
        // one that cannot be looked at is of nobody, but it is in front
        let program = popups::program_of(window).unwrap_or_default();
        self.fronts.came(window.0 as isize, program);
    }

    /// Says if there is something to do later.
    pub fn appeared(&mut self, window: HWND, front: bool) -> bool {
        if front {
            self.came_front(window);
        } else if !self.new.iter().any(|new| new.window == window) {
            let idle = idle();
            // one that is known goes at once, before anybody reads it
            if !self.close(window, idle) {
                self.new.push(New { window, idle, since: Instant::now() });
            }
        }
        self.is_busy()
    }

    fn is_busy(&self) -> bool {
        !self.new.is_empty() || !self.closing.is_empty()
    }

    fn popup(&self, window: HWND, idle: u64) -> Option<Shown> {
        let shown = popups::look(window, &self.fronts, idle)?;
        shown.is_popup(&self.windows, &self.ours).then_some(shown)
    }

    fn close(&mut self, window: HWND, idle: u64) -> bool {
        if self.blocked.keys.is_empty() {
            return false;
        }
        let Some(shown) = self.popup(window, idle) else { return false };
        let key = shown.key();
        if !self.blocked.has(&key) {
            return false;
        }
        self.note(&shown);
        popups::close(window);
        self.closing.push((window, key, Instant::now()));
        true
    }

    fn note(&mut self, shown: &Shown) {
        let name = about(&shown.program).name.unwrap_or_else(|| shown.key().program);
        self.notes.note(shown, &name, &now(), &self.blocked);
        let _ = self.notes.save(&self.folder);
    }

    /// Says if there is still something to do.
    pub fn tick(&mut self) -> bool {
        let (ready, wait) = std::mem::take(&mut self.new)
            .into_iter()
            .partition(|new| new.since.elapsed() >= SETTLES);
        self.new = wait;
        let ready: Vec<New> = ready;
        for new in ready {
            // its title can have been missing the first time
            if !self.close(new.window, new.idle)
                && let Some(shown) = self.popup(new.window, new.idle)
            {
                self.note(&shown);
            }
        }
        let (ended, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.closing)
            .into_iter()
            .partition(|one| one.2.elapsed() >= CLOSES);
        self.closing = wait;
        for (window, key, _) in &ended {
            self.notes.closed(key, !popups::is_on_screen(*window));
        }
        if !ended.is_empty() {
            let _ = self.notes.save(&self.folder);
        }
        self.is_busy()
    }
}
