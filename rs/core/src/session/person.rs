//! The programs of the person: which ones are open, closing them and opening them again. All of it without rights.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{GetCurrentProcessId, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SW_SHOWMINNOACTIVE,
    WM_CLOSE,
};
use windows::core::{BOOL, HSTRING, w};

use super::{APPS, App};
use crate::folders::known;
use crate::processes::{self, Handle, Process};

/// How long they have to save what they had.
const GRACE: Duration = Duration::from_secs(5);

/// One that is open now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub name: &'static str,
    /// The memory that all its processes use.
    pub bytes: u64,
}

/// One that was closed, and what opens it again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    pub name: String,
    pub opens: Vec<PathBuf>,
}

/// What the window keeps of the session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub since: String,
    pub apps: Vec<Closed>,
    /// The memory that it gave, in bytes.
    pub freed: u64,
}

pub const FILE: &str = "session.json";

impl Mine {
    pub fn load(file: &Path) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(file).ok()?).ok()
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = file.with_extension("json.new");
        std::fs::write(&new, serde_json::to_vec(self)?)?;
        std::fs::rename(new, file)
    }
}

/// The processes of each program, of this session of Windows only.
fn of(app: &App, all: &[Process], windows: &BTreeSet<u32>) -> Vec<Process> {
    let mine: Vec<_> = all.iter().filter(|one| app.has(&one.name)).cloned().collect();
    let is_open = !app.needs_window || mine.iter().any(|one| windows.contains(&one.id));
    if is_open { mine } else { Vec::new() }
}

fn mine() -> Vec<Process> {
    let session = |process: u32| {
        let mut session = 0;
        // SAFETY: the place lives through the call.
        unsafe { ProcessIdToSessionId(process, &mut session) }.ok().map(|()| session)
    };
    // SAFETY: no arguments.
    let here = session(unsafe { GetCurrentProcessId() });
    processes::all().into_iter().filter(|one| session(one.id) == here).collect()
}

pub fn running() -> Vec<Running> {
    let (all, windows) = (mine(), windows());
    let owners = windows.iter().map(|(_, process)| *process).collect();
    let bytes = |one: &Process| Handle::to_look(one.id).map_or(0, |handle| handle.memory());
    let open = APPS.iter().map(|app| (app, of(app, &all, &owners)));
    open.filter(|(_, all)| !all.is_empty())
        .map(|(app, all)| Running { name: app.name, bytes: all.iter().map(bytes).sum() })
        .collect()
}

/// As the X of their window does, so that they can save what they had. What is still there after some seconds, or has no window,
/// is ended. `before` writes down what is going to be closed: without that, nothing is.
pub fn close(
    apps: &[&App],
    before: &dyn Fn(&[Closed]) -> std::io::Result<()>,
) -> std::io::Result<Vec<Closed>> {
    let (all, windows) = (mine(), windows());
    let owners = windows.iter().map(|(_, process)| *process).collect();
    let mut closed = Vec::new();
    let mut ids = BTreeSet::new();
    for app in apps {
        let processes = of(app, &all, &owners);
        if processes.is_empty() {
            continue;
        }
        ids.extend(processes.iter().map(|one| one.id));
        closed.push(Closed { name: app.name.into(), opens: ways(app, &processes, &owners) });
    }
    if closed.is_empty() {
        return Ok(closed);
    }
    before(&closed)?;
    for (window, process) in &windows {
        if ids.contains(process) {
            // SAFETY: a window that is not there any more only makes it fail.
            let _ =
                unsafe { PostMessageW(Some(HWND(*window as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }
    let start = Instant::now();
    // the number of one that ended could be of another program now: the name is looked at too
    let still = || -> Vec<u32> {
        let is_one = |one: &Process| apps.iter().any(|app| app.has(&one.name));
        mine()
            .into_iter()
            .filter(|one| ids.contains(&one.id) && is_one(one))
            .map(|p| p.id)
            .collect()
    };
    while start.elapsed() < GRACE && !still().is_empty() {
        std::thread::sleep(Duration::from_millis(200));
    }
    for id in still() {
        if let Some(handle) = Handle::open(id, PROCESS_TERMINATE) {
            // SAFETY: the handle is open.
            let _ = unsafe { TerminateProcess(handle.0, 0) };
        }
    }
    Ok(closed)
}

/// The files that open it again. If several of its programs were open with a window, each one.
fn ways(app: &App, processes: &[Process], owners: &BTreeSet<u32>) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for (name, _) in app.opens {
        let mut of_this = processes.iter().filter(|one| one.name == *name);
        let one = if app.needs_window {
            of_this.find(|one| owners.contains(&one.id))
        } else {
            of_this.next()
        };
        all.extend(one.and_then(|one| Handle::to_look(one.id)?.path()));
    }
    all
}

/// Says the ones that could not be opened.
pub fn open_again(all: &[Closed]) -> Vec<String> {
    let mut problems = Vec::new();
    for one in all {
        let Some(app) = App::find(&one.name) else { continue };
        for path in &one.opens {
            let Some((program, arguments)) = way(app, path) else { continue };
            let arguments = HSTRING::from(arguments);
            // SAFETY: the texts live until the call ends.
            let done = unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    &HSTRING::from(program.as_path()),
                    &arguments,
                    None,
                    SW_SHOWMINNOACTIVE,
                )
            };
            // it is a number: from 32 down, it is an error
            if done.0 as usize <= 32 {
                problems.push(one.name.clone());
            }
        }
    }
    problems.dedup();
    problems
}

/// What to open and with what. The programs of the Store cannot be opened from their folder: they have another door.
fn way(app: &App, path: &Path) -> Option<(PathBuf, &'static str)> {
    let name = path.file_name()?.to_str()?.to_lowercase();
    let (_, arguments) = app.opens.iter().find(|(one, _)| *one == name)?;
    let of_store = path.components().any(|one| one.as_os_str().eq_ignore_ascii_case("WindowsApps"));
    let door = if of_store {
        known(&FOLDERID_LocalAppData).ok()?.join(r"Microsoft\WindowsApps").join(name)
    } else {
        path.into()
    };
    // a door of the Store is not a file that can be opened, but it is there
    std::fs::symlink_metadata(&door).is_ok().then_some((door, *arguments))
}

/// The windows that are seen, and the process of each one.
fn windows() -> Vec<(isize, u32)> {
    unsafe extern "system" fn one(window: HWND, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the list of below, which waits for `EnumWindows`.
        unsafe {
            if IsWindowVisible(window).as_bool() {
                let mut process = 0;
                GetWindowThreadProcessId(window, Some(&mut process));
                (*(all.0 as *mut Vec<(isize, u32)>)).push((window.0 as isize, process));
            }
        }
        true.into()
    }
    let mut all: Vec<(isize, u32)> = Vec::new();
    // SAFETY: the list lives through the call, and nobody else has it.
    let _ = unsafe { EnumWindows(Some(one), LPARAM(&raw mut all as isize)) };
    all
}

/// Asks the programs of the person for the memory that they are not using. Windows gives it back to who needs it.
/// The same, and how much memory there is of more after it.
pub fn free() -> u64 {
    let before = crate::live::memory().free;
    trim();
    crate::live::memory().free.saturating_sub(before)
}

pub fn trim() {
    // the game, or whatever is in front, is left alone: it would have to ask for it again at once
    let front = crate::live::front();
    let families: BTreeMap<u32, Process> = mine().into_iter().map(|one| (one.id, one)).collect();
    for id in families.keys().filter(|id| Some(**id) != front) {
        if let Some(handle) = Handle::to_trim(*id) {
            handle.trim();
        }
    }
}
