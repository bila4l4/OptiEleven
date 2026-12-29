//! What is inside a folder, without ever going into a link: `C:\Windows\Temp` can be written by anyone, and a link there could
//! send the deletion to any other place.

use std::fs::{DirEntry, Metadata, OpenOptions, read_dir};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Something right inside the folder, with all that it has: it goes whole or it stays whole.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unit {
    pub files: Vec<(PathBuf, u64)>,
    /// Each one after the one it is in.
    pub folders: Vec<PathBuf>,
}

pub fn a_day_ago() -> SystemTime {
    SystemTime::now() - Duration::from_hours(24)
}

/// With a `limit`, what has something newer stays whole, and also what cannot be read or is running: who uses it needs all
/// its files. The date when it was made counts too, because installers take out files with their old date.
pub fn units(
    folder: &Path,
    limit: Option<SystemTime>,
    counts: &dyn Fn(&str) -> bool,
) -> std::io::Result<Vec<Unit>> {
    if is_link(&std::fs::symlink_metadata(folder)?) || folder.parent().is_none() {
        return Ok(Vec::new());
    }
    let inside = read_dir(folder)?.flatten();
    let inside = inside.filter(|entry| entry.file_name().to_str().is_none_or(counts));
    Ok(inside.filter_map(|entry| unit(entry, limit)).collect())
}

fn unit(first: DirEntry, limit: Option<SystemTime>) -> Option<Unit> {
    let mut unit = Unit::default();
    let mut left = vec![first];
    while let Some(entry) = left.pop() {
        // from the list of the folder: it does not follow links
        let about = match entry.metadata() {
            Ok(about) => about,
            Err(_) if limit.is_some() => return None,
            Err(_) => continue,
        };
        if limit.is_some_and(|limit| is_newer(&about, limit)) {
            return None;
        }
        if is_link(&about) {
            continue;
        }
        let path = entry.path();
        if !about.is_dir() {
            if limit.is_some() && is_running(&path) {
                return None;
            }
            unit.files.push((path, about.len()));
            continue;
        }
        match read_dir(&path) {
            Ok(inside) => left.extend(inside.flatten()),
            Err(_) if limit.is_some() => return None,
            Err(_) => continue,
        }
        unit.folders.push(path);
    }
    Some(unit)
}

fn is_newer(about: &Metadata, limit: SystemTime) -> bool {
    [about.modified(), about.created()].into_iter().any(|time| time.is_ok_and(|time| time > limit))
}

pub fn is_link(about: &Metadata) -> bool {
    const REPARSE_POINT: u32 = 0x400;
    about.file_attributes() & REPARSE_POINT != 0
}

/// Windows does not let anyone open to write what is running.
fn is_running(path: &Path) -> bool {
    const IN_USE: i32 = 32;
    let is_program = path
        .extension()
        .is_some_and(|end| ["exe", "dll"].iter().any(|program| end.eq_ignore_ascii_case(program)));
    is_program
        && OpenOptions::new()
            .write(true)
            .open(path)
            .is_err_and(|e| e.raw_os_error() == Some(IN_USE))
}
