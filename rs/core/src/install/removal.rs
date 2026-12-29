//! Taking OptiEleven out of the PC. Windows deletes no program that is running, so none of the folder can do it all: a copy
//! of the icon in the temporary folder does the part of the person, and it asks the administrator program for the rest.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::folders::{in_use, remove_ours};
use super::running::{self, open_as_administrator};
use super::{Ended, Paths, installed_app, is_installed, place, user_copy};
use crate::link::new_pipe_name;
use crate::system::{Error, Result};

/// Takes out the folder where this program is. A program that is running cannot be deleted, but it can change its place: this
/// one goes to `outside`, which has to be in the same disk. Returns where it is.
pub fn take_out(paths: &Paths, outside: &Path) -> Result<PathBuf> {
    let failed = |e: std::io::Error| Error::new(e.to_string());
    running::close(&paths.app)?;
    let me = std::env::current_exe().map_err(failed)?;
    let own = outside.join(format!("{}.exe", new_pipe_name()));
    std::fs::rename(&me, &own).map_err(failed)?;
    if let Err(e) = remove_with_patience(paths) {
        // it stays whole: with a file less it could not be taken out again
        let _ = std::fs::rename(&own, me);
        return Err(e);
    }
    let _ = remove_ours(&paths.next);
    let _ = remove_ours(&paths.previous);
    Ok(own)
}

/// First out of its place in one go, so that it is all there or it is not.
fn remove_with_patience(paths: &Paths) -> Result<()> {
    remove_ours(&paths.failed)?;
    for _ in 0..20 {
        if std::fs::rename(&paths.app, &paths.failed).is_ok() {
            // the app is out already: a file that stays is no reason to leave the rest of it there
            let _ = remove_ours(&paths.failed);
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(in_use())
}

/// The words of the command line.
pub const REMOVE: &str = "--remove";
pub const QUIET: &str = "--quiet";

/// The part of the person, from outside of the folder: all of it.
pub fn remove() -> Ended {
    let copies = [installed_app(), user_copy()].into_iter().flatten();
    let Some(app) = copies.into_iter().find(|app| app.join("OptiEleven.exe").is_file()) else {
        return Ended::Done;
    };
    let ended = if is_installed(&app) {
        /// Of other programs that use the same disk.
        const LONGEST: Duration = Duration::from_mins(5);
        match open_as_administrator(&app.join("OptiEleven-Admin.exe"), REMOVE) {
            Ok(started) => Ended::from(started.wait(LONGEST)),
            Err(true) => Ended::Refused,
            Err(false) => Ended::Failed,
        }
    } else {
        let paths = Paths::of(&app).ok_or_else(in_use);
        Ended::of(&paths.and_then(|paths| {
            running::close(&paths.app)?;
            remove_with_patience(&paths)
        }))
    };
    if ended == Ended::Done {
        let _ = place::remove(&app);
    }
    ended
}

/// Goes on in a copy outside of the folder, and this program can end.
pub fn step_out(app: &Path, quiet: bool) -> Result<()> {
    let failed = |e: std::io::Error| Error::new(e.to_string());
    let folder = std::env::temp_dir().join(new_pipe_name());
    std::fs::create_dir(&folder).map_err(failed)?;
    let program = folder.join("OptiEleven-Tray.exe");
    std::fs::copy(app.join("OptiEleven-Tray.exe"), &program).map_err(failed)?;
    let mut helper = std::process::Command::new(program);
    helper.arg(REMOVE).current_dir(folder);
    if quiet {
        helper.arg(QUIET);
    }
    helper.spawn().map(drop).map_err(failed)
}
