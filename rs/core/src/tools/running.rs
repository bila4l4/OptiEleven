//! The programs that the person has open, with a window: how much memory they use, and closing them. Without rights.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::System::Threading::{PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

use super::popups;
use crate::about::about;
use crate::processes::{self, Handle};
use crate::real::system_folder;

/// How long they have to save what they had.
const GRACE: Duration = Duration::from_secs(4);

/// One that is open, with all its windows and processes together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub program: PathBuf,
    pub name: String,
    pub bytes: u64,
}

/// Neither Windows nor ours: closing those would break something.
fn is_of_the_person(program: &Path, windows: &Path, ours: &Path) -> bool {
    !popups::is_inside(program, windows) && !popups::is_inside(program, ours)
}

/// The windows of each program that can be closed. One with administrator rights is not here: Windows does not let us close it.
fn windows() -> BTreeMap<PathBuf, Vec<isize>> {
    unsafe extern "system" fn one(window: HWND, all: LPARAM) -> BOOL {
        // SAFETY: `all` is the list of below, which waits for `EnumWindows`.
        unsafe { (*(all.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the list lives through the call, and nobody else has it.
    let _ = unsafe { EnumWindows(Some(one), LPARAM(&raw mut all as isize)) };
    let windows = system_folder().ok().and_then(|folder| Some(folder.parent()?.to_path_buf()));
    let ours = std::env::current_exe().ok().and_then(|own| Some(own.parent()?.to_path_buf()));
    let mut programs: BTreeMap<PathBuf, Vec<isize>> = BTreeMap::new();
    let Some((windows, ours)) = windows.zip(ours) else { return programs };
    for window in all.into_iter().filter(|window| is_on_the_taskbar(*window)) {
        let program = popups::program_of(window);
        if let Some(program) = program.filter(|one| is_of_the_person(one, &windows, &ours)) {
            programs.entry(program).or_default().push(window.0 as isize);
        }
    }
    programs
}

fn is_on_the_taskbar(window: HWND) -> bool {
    let mut hidden = 0_u32;
    let size = size_of::<u32>() as u32;
    // SAFETY: the place has the size that is said, and a window that is gone only gives errors.
    unsafe {
        let place = std::ptr::from_mut(&mut hidden).cast();
        // the ones of the Store stay asleep behind, without being seen
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, place, size);
        IsWindowVisible(window).as_bool()
            && hidden == 0
            && GetWindowTextLengthW(window) > 0
            && GetWindow(window, GW_OWNER).ok().is_none_or(|owner| owner.is_invalid())
            && GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
    }
}

/// The processes of those programs, and the memory of each one.
fn processes_of(programs: &BTreeSet<&Path>) -> Vec<(PathBuf, u32, u64)> {
    processes::all()
        .into_iter()
        .filter_map(|one| {
            let handle = Handle::to_look(one.id)?;
            let program = handle.path().filter(|path| programs.contains(path.as_path()))?;
            Some((program, one.id, handle.memory()))
        })
        .collect()
}

/// The ones that use more memory first.
pub fn all() -> Vec<Open> {
    let programs = windows();
    let mut bytes: BTreeMap<PathBuf, u64> = BTreeMap::new();
    for (program, _, memory) in processes_of(&programs.keys().map(PathBuf::as_path).collect()) {
        *bytes.entry(program).or_default() += memory;
    }
    let mut all: Vec<Open> = programs
        .into_keys()
        .map(|program| {
            let file = || program.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let name = about(&program).name.unwrap_or_else(file);
            Open { name, bytes: bytes.get(&program).copied().unwrap_or(0), program }
        })
        .collect();
    all.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    all
}

/// As the X of its windows does. Says if they are gone: one can stay to ask if something is saved.
pub fn close(program: &Path) -> bool {
    let start = Instant::now();
    for window in windows().remove(program).unwrap_or_default() {
        popups::close(HWND(window as _));
    }
    loop {
        if !windows().contains_key(program) {
            return true;
        }
        if start.elapsed() > GRACE {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Ends all its processes. What was not saved is lost: only when the person says so, after `close`.
pub fn end(program: &Path) -> bool {
    // only one that is in the list: never Windows, ours, or one with administrator rights
    if windows().contains_key(program) {
        for (_, id, _) in processes_of(&BTreeSet::from([program])) {
            if let Some(handle) = Handle::open(id, PROCESS_TERMINATE) {
                // SAFETY: the handle is open.
                let _ = unsafe { TerminateProcess(handle.0, 1) };
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    !windows().contains_key(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_and_ours_are_never_there() {
        let is = |program: &str| {
            let (windows, ours) = (r"C:\Windows", r"C:\Program Files\OptiEleven");
            is_of_the_person(Path::new(program), Path::new(windows), Path::new(ours))
        };
        assert!(!is(r"C:\WINDOWS\explorer.exe"));
        assert!(!is(r"C:\Program Files\OptiEleven\OptiEleven.exe"));
        assert!(is(r"C:\Program Files\Mozilla Firefox\firefox.exe"));
    }

    #[test]
    fn the_list_is_in_order_and_has_names() {
        let all = all();
        assert!(all.is_sorted_by(|a, b| a.bytes >= b.bytes), "{all:?}");
        assert!(all.iter().all(|one| !one.name.is_empty() && one.program.is_absolute()));
    }

    #[test]
    fn one_that_is_not_open_is_already_closed() {
        let nobody = Path::new(r"C:\nobody\nobody.exe");
        assert!(close(nobody) && end(nobody));
    }
}
