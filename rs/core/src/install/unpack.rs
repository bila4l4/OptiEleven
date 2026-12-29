//! Opens the zip of a release. It is checked before, with its hash: what is looked at here is that it stays in its folder.

use std::fs::File;
use std::io::{Read, Seek, copy};
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::system::{Error, Result};

/// The folder that all of them have inside, since the first version.
const ROOT: &str = "OptiEleven/";
const MOST_BYTES: u64 = 1 << 30;
const MOST_FILES: usize = 5000;

/// `to` has to be new, or empty.
pub fn unpack(zip: impl Read + Seek, to: &Path) -> Result<()> {
    let mut zip = ZipArchive::new(zip).map_err(|_| damaged())?;
    if zip.len() > MOST_FILES {
        return Err(damaged());
    }
    let mut left = MOST_BYTES;
    for number in 0..zip.len() {
        let mut from = zip.by_index(number).map_err(|_| damaged())?;
        let name = from.name().map_err(|_| damaged())?.replace('\\', "/");
        if name == ROOT {
            continue;
        }
        let path = to.join(place(&name).ok_or_else(damaged)?);
        if name.ends_with('/') {
            std::fs::create_dir_all(&path).map_err(|e| failed(&e))?;
            continue;
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| failed(&e))?;
        }
        // the same name twice is not one of ours
        let mut file = File::create_new(&path).map_err(|e| failed(&e))?;
        // what the zip says of the size is not believed
        let wrote = copy(&mut from.by_ref().take(left + 1), &mut file).map_err(|e| failed(&e))?;
        left = left.checked_sub(wrote).ok_or_else(damaged)?;
    }
    Ok(())
}

/// Where a file of the zip goes, inside the folder of the app. `None`: outside, or a name that Windows changes.
fn place(name: &str) -> Option<PathBuf> {
    let inside = name.strip_prefix(ROOT)?;
    let is_good = |part: &str| {
        !part.is_empty()
            && !part.ends_with(['.', ' '])
            && !part.contains(['<', '>', ':', '"', '|', '?', '*'])
            && !part.contains(char::is_control)
    };
    let parts: Vec<&str> = inside.trim_end_matches('/').split('/').collect();
    parts.iter().all(|part| is_good(part)).then(|| parts.iter().collect())
}

pub(super) fn damaged() -> Error {
    Error::new("La descarga de OptiEleven está dañada.")
}

pub(super) fn failed(e: &std::io::Error) -> Error {
    Error { message: e.to_string(), code: e.raw_os_error() }
}
