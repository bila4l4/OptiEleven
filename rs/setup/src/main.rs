//! `OptiEleven-Setup.exe`. It has the release inside. Its window is the one of the app, from a temporary folder. The part that
//! writes in Program Files is this same program, with administrator rights, and it takes the release from itself: nothing
//! that a program of the person can change.
//!
//! `-Quiet` installs without a window, and `-Uninstall` takes OptiEleven out. It ends with one of `Ended`.

#![windows_subsystem = "windows"]

use std::io::Cursor;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use optieleven_core::install::removal::remove;
use optieleven_core::install::running::{is_administrator, open_as_administrator};
use optieleven_core::install::update::install;
use optieleven_core::install::{Ended, Paths, installed_app, place, task, unpack, user_copy};
use optieleven_core::link::new_pipe_name;
use optieleven_core::ours::Lock;
use optieleven_core::pipe::{person_at_the_desk, this_account};
use optieleven_core::real::RealSystem;
use optieleven_core::system::{Error, Result};
use optieleven_core::words::{Words, windows_language};
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_SETFOREGROUND, MessageBoxW};
use windows::core::{HSTRING, w};

static RELEASE: &[u8] = include_bytes!(env!("RELEASE"));

const ELEVATED: &str = "--elevated";
const FOR_ME: &str = "--for-me";
/// Of an update of Windows that is going on in the same disk.
const LONGEST: Duration = Duration::from_mins(15);

fn main() -> ExitCode {
    // before anything else: no library from the folder of the downloads
    // SAFETY: no pointers.
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_err() {
        return ExitCode::from(Ended::Failed as u8);
    }
    let words: Vec<String> = std::env::args().skip(1).map(|word| word.to_lowercase()).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let is_quiet = |word: &&str| matches!(*word, "-quiet" | "--quiet" | "/quiet");
    let ended = match words.as_slice() {
        [ELEVATED] => for_everybody(),
        [FOR_ME] => Ended::of(&user_copy().and_then(|app| put(&app))),
        [] => alone(window),
        [word] if is_quiet(word) => alone(quiet),
        ["-uninstall"] => alone(remove),
        ["-uninstall", word] if is_quiet(word) => alone(remove),
        _ => Ended::Failed,
    };
    ExitCode::from(ended as u8)
}

fn put(app: &Path) -> Result<()> {
    let paths = Paths::of(app).ok_or_else(|| Error::new("no folder"))?;
    install(Cursor::new(RELEASE), &paths)
}

fn for_everybody() -> Ended {
    let done = installed_app().and_then(|app| {
        put(&app)?;
        // the task is only for who said yes with their own account
        if let (Ok(person), Ok(me)) = (person_at_the_desk(), this_account()) {
            let mut sys = RealSystem::new(Box::new(|_, _| {}));
            let _ = task::sync(&mut sys, &app, &person, person == me);
        }
        Ok(())
    });
    Ended::of(&done)
}

fn alone(does: fn() -> Ended) -> Ended {
    match Lock::take("setup") {
        Some(_only) => does(),
        None => Ended::Second,
    }
}

fn quiet() -> Ended {
    let ended = if is_administrator() {
        for_everybody()
    } else {
        let Ok(me) = std::env::current_exe() else { return Ended::Failed };
        match open_as_administrator(&me, ELEVATED) {
            Ok(started) => Ended::from(started.wait(LONGEST)),
            Err(true) => Ended::Refused,
            Err(false) => Ended::Failed,
        }
    };
    if ended == Ended::Done {
        // the entry of Settings > Apps and the shortcut are of this account
        let _ = installed_app().and_then(|app| place::refresh(&app));
    }
    ended
}

/// The one of the app, from a folder that goes away after. If it cannot be shown, it installs the same, and a window of
/// Windows says how it went.
fn window() -> Ended {
    let folder = std::env::temp_dir().join(new_pipe_name());
    let shown = show(&folder);
    // the libraries of the window are let go a moment after it closes
    for _ in 0..20 {
        if std::fs::remove_dir_all(&folder).is_ok() || !folder.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if shown {
        return Ended::Done;
    }
    let ended = quiet();
    if ended == Ended::Done {
        if let Ok(app) = installed_app() {
            let _ = Command::new(app.join("OptiEleven.exe")).spawn();
        }
    } else {
        let text = HSTRING::from(Words::new(&windows_language()).t(ended.why()));
        // SAFETY: the texts live through the call.
        unsafe { MessageBoxW(None, &text, w!("OptiEleven"), MB_ICONWARNING | MB_SETFOREGROUND) };
    }
    ended
}

fn show(folder: &PathBuf) -> bool {
    let ready = std::fs::create_dir(folder).is_ok() && unpack(Cursor::new(RELEASE), folder).is_ok();
    let Ok(me) = std::env::current_exe() else { return false };
    let window = || {
        let mut window = Command::new(folder.join("OptiEleven.exe"));
        window.raw_arg(format!("--setup \"{}\"", me.display())).status()
    };
    ready && window().is_ok_and(|ended| ended.success())
}
