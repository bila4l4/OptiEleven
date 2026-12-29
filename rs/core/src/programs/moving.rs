//! Moves a file or a folder, and is sure of which one: what is opened is what moves, not what has that name later. Someone
//! could change a folder for a link to another place in the middle, and this can run as administrator.

use std::fs::{File, OpenOptions, read_dir};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_NOT_SAME_DEVICE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_RENAME_INFO, FILE_SHARE_READ, FILE_SHARE_WRITE, FileRenameInfo,
    SetFileInformationByHandle,
};

use crate::clean::remove::{Root, real_path};
use crate::clean::walk::{is_link, units};
use crate::system::{Error, Result, why};

const IN_USE: &str = "Está en uso.";
const IS_LINK: &str = "Es un enlace a otro sitio.";

/// The thing itself, without following links, and nobody can move it or change it for another while it is open.
fn hold(path: &Path, access: u32) -> Result<File> {
    let file = OpenOptions::new()
        .access_mode(access | FILE_READ_ATTRIBUTES.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        .custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS).0)
        .open(path)
        .map_err(|e| match e.raw_os_error() {
            Some(5 | 32) => Error { message: IN_USE.into(), code: e.raw_os_error() },
            code => Error { message: e.to_string(), code },
        })?;
    let is_itself = real_path(&file).is_some_and(|real| {
        real.strip_prefix(r"\\?\").unwrap_or(&real) == path.to_string_lossy().to_lowercase()
    });
    let about = file.metadata().map_err(|e| Error::new(e.to_string()))?;
    if is_link(&about) || !is_itself { Err(Error::new(IS_LINK)) } else { Ok(file) }
}

/// Neither it nor what it is in is a link.
pub fn is_itself(path: &Path) -> bool {
    hold(path, 0).is_ok()
}

/// To another name of the same disk. `Ok(false)`: it is another disk.
fn rename(from: &Path, to: &Path) -> Result<bool> {
    let file = hold(from, DELETE.0)?;
    let above = to.parent().ok_or_else(|| Error::new(IS_LINK))?;
    // while it moves, the folder where it goes stays the same
    let _above = hold(above, 0)?;
    let name: Vec<u16> = to.as_os_str().encode_wide().chain([0]).collect();
    let bytes = (name.len() - 1) * 2;
    let size = size_of::<FILE_RENAME_INFO>() + bytes;
    // aligned for the structure
    let mut place = vec![0_u64; size.div_ceil(8)];
    let info = place.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // SAFETY: `place` has the size of the structure and the name, the name ends in zero, and it lives through the call.
    let moved = unsafe {
        (&raw mut (*info).FileNameLength).write(bytes as u32);
        let text = (&raw mut (*info).FileName).cast::<u16>();
        std::ptr::copy_nonoverlapping(name.as_ptr(), text, name.len());
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileRenameInfo,
            info.cast_const().cast(),
            size as u32,
        )
    };
    match moved {
        Ok(()) => Ok(true),
        Err(e) if e.code() == ERROR_NOT_SAME_DEVICE.to_hresult() => Ok(false),
        // a folder does not move while something of it is open
        Err(e) if e.code().0.cast_unsigned() == 0x8007_0005 => Err(Error::new(IN_USE)),
        Err(e) => Err(Error { message: why(&e), code: Some(e.code().0) }),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Moved {
    Whole,
    /// All of it was copied to the other place, and something of the first one could not be deleted.
    Partly(String),
}

/// To another disk, everything is copied before the first one is deleted. An error: nothing has changed.
pub fn move_to(from: &Path, to: &Path) -> Result<Moved> {
    if to.exists() {
        return Err(Error::new("Ya hay algo con ese nombre."));
    }
    if rename(from, to)? {
        return Ok(Moved::Whole);
    }
    let _above = to.parent().map(|above| hold(above, 0)).transpose()?;
    if let Err(e) = copy(from, to) {
        let _ = delete(to);
        return Err(e);
    }
    Ok(match delete(from) {
        Ok(()) => Moved::Whole,
        Err(e) => Moved::Partly(e.message),
    })
}

fn failed(e: std::io::Error) -> Error {
    Error { code: e.raw_os_error(), message: e.to_string() }
}

/// Links are not followed, and stay out.
fn copy(from: &Path, to: &Path) -> Result<()> {
    let about = std::fs::symlink_metadata(from).map_err(failed)?;
    if !about.is_dir() {
        return copy_file(from, to);
    }
    std::fs::create_dir(to).map_err(failed)?;
    for entry in read_dir(from).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        if !is_link(&entry.metadata().map_err(failed)?) {
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// With its date. Never over another.
fn copy_file(from: &Path, to: &Path) -> Result<()> {
    let about = std::fs::symlink_metadata(from).map_err(failed)?;
    let mut source = File::open(from).map_err(failed)?;
    let mut new = OpenOptions::new().write(true).create_new(true).open(to).map_err(failed)?;
    std::io::copy(&mut source, &mut new).map_err(failed)?;
    if let Ok(time) = about.modified() {
        let _ = new.set_modified(time);
    }
    Ok(())
}

/// For good, by what is opened and not by its name.
pub fn delete(path: &Path) -> Result<()> {
    let above = path.parent().ok_or_else(|| Error::new(IS_LINK))?;
    let root = Root::open(above, &[]).ok_or_else(|| Error::new(IS_LINK))?;
    let about = std::fs::symlink_metadata(path).map_err(failed)?;
    if about.is_dir() && !is_link(&about) {
        for unit in units(path, None, &|_| true).map_err(failed)? {
            for (file, _) in &unit.files {
                root.remove(file);
            }
            for folder in unit.folders.iter().rev() {
                root.remove(folder);
            }
        }
        // the links that were inside: they go, and not where they point
        for entry in read_dir(path).into_iter().flatten().flatten() {
            root.remove(&entry.path());
        }
    }
    if root.remove(path) || !path.exists() { Ok(()) } else { Err(Error::new(IN_USE)) }
}

/// Puts back in `to` what is missing there, and never writes over anything. What is the same leaves the copy; what is not
/// stays in it. Says how many stay.
pub fn fill(from: &Path, to: &Path) -> Result<usize> {
    let mut stay = 0;
    let mut left = vec![PathBuf::new()];
    while let Some(inside) = left.pop() {
        let (source, target) = (from.join(&inside), to.join(&inside));
        if !target.exists() {
            std::fs::create_dir_all(&target).map_err(failed)?;
        }
        // nobody changes it for a link while it is written
        let Ok(_target) = hold(&target, 0) else {
            stay += 1;
            continue;
        };
        for entry in read_dir(&source).map_err(failed)?.flatten() {
            let about = entry.metadata().map_err(failed)?;
            if is_link(&about) {
                stay += 1;
                continue;
            }
            if about.is_dir() {
                left.push(inside.join(entry.file_name()));
                continue;
            }
            let there = target.join(entry.file_name());
            if !there.exists() && copy_file(&entry.path(), &there).is_err()
                || !is_same(&about, &there)
            {
                stay += 1;
            }
        }
    }
    Ok(stay)
}

/// The same size and the same date. Some disks keep the date in steps of two seconds.
fn is_same(about: &std::fs::Metadata, other: &Path) -> bool {
    let Ok(other) = std::fs::symlink_metadata(other) else { return false };
    let (Ok(a), Ok(b)) = (about.modified(), other.modified()) else { return false };
    let apart = a.duration_since(b).unwrap_or_else(|e| e.duration());
    !is_link(&other) && other.len() == about.len() && apart.as_secs() <= 2
}
