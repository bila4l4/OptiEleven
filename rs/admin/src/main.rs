//! `OptiEleven-Admin.exe <name of the pipe of the window>`. It has no window and ends with the one that started it.

#![windows_subsystem = "windows"]

use std::io::{BufReader, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::channel;

use optieleven_admin::environment;
use optieleven_admin::opening::open;
use optieleven_core::link::{Event, Request, receive, send};
use optieleven_core::pipe::{Connection, connect};
use optieleven_core::system::{Error, Result};
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};

fn main() -> ExitCode {
    // before anything else: no DLL and no variable that a program of the person can put
    // SAFETY: no pointers.
    let safe = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .and_then(|()| environment::renew());
    let mut arguments = std::env::args().skip(1);
    let (Ok(()), Some(name), None) = (safe, arguments.next(), arguments.next()) else {
        return ExitCode::from(2);
    };
    match connect(&name).and_then(|window| Ok((is_ours(&window)?, window.account()?, window))) {
        Ok((true, person, window)) => {
            serve(window, person);
            ExitCode::SUCCESS
        }
        // another program made the pipe: it gets no answer
        _ => ExitCode::from(3),
    }
}

/// The window is the `OptiEleven.exe` beside this program.
fn is_ours(window: &Connection) -> Result<bool> {
    let me = std::env::current_exe().map_err(|e| Error::new(e.to_string()))?;
    Ok(same_file(&window.program()?, &me.with_file_name("OptiEleven.exe")))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a.as_os_str().eq_ignore_ascii_case(&b),
        _ => false,
    }
}

fn serve(window: Connection, person: String) {
    let (from, mut to) = window.split();
    let (mut work, note) = match open(person) {
        Ok(opened) => opened,
        Err(e) => {
            let _ = send(&mut to, &Event::CannotStart { why: e.message });
            return;
        }
    };
    let version = env!("CARGO_PKG_VERSION").into();
    if send(&mut to, &Event::Ready { version, note }).is_err() {
        return;
    }
    let (asked, requests) = channel();
    let stop = work.stop.clone();
    // apart, to hear that a measure has to stop while it is being made
    std::thread::spawn(move || {
        let mut from = BufReader::new(from);
        // what is not a request ends it, like the window closing
        while let Ok(Some(request)) = receive::<Request>(&mut from) {
            stop.store(request == Request::Stop, Relaxed);
            if request != Request::Stop && asked.send(request).is_err() {
                return;
            }
        }
        stop.store(true, Relaxed);
    });
    for request in requests {
        // if the window goes in the middle, what it asked for is finished: half a change is worse
        work.answer(request, &mut |event| {
            let _ = send(&mut to, &event);
        });
    }
    let _ = to.flush();
}
