//! The installer for another PC: `OptiEleven-Apps.exe` with the list of its programs at its end.
//!
//! The list has only the ids of winget, one in each line, then its length in four bytes, and `MAGIC`. An id that is not in
//! `list` is left out, so the end of a file cannot make the program install something else.

use super::list::{self, App};

const MAGIC: &[u8] = b"OPTIELEVEN-APPS3";

pub fn with_list(program: &[u8], ids: &[String]) -> Vec<u8> {
    let list = ids.join("\n");
    let length = u32::try_from(list.len()).unwrap_or_default().to_le_bytes();
    [program, list.as_bytes(), &length, MAGIC].concat()
}

/// The programs that a file carries, each one once.
pub fn carried(file: &[u8]) -> Vec<&'static App> {
    let list = || {
        let rest = file.strip_suffix(MAGIC)?;
        let (rest, length) = rest.split_last_chunk::<4>()?;
        let start = rest.len().checked_sub(u32::from_le_bytes(*length) as usize)?;
        std::str::from_utf8(&rest[start..]).ok()
    };
    let mut apps: Vec<&App> = Vec::new();
    for app in list().unwrap_or_default().lines().filter_map(list::find) {
        if !apps.contains(&app) {
            apps.push(app);
        }
    }
    apps
}
