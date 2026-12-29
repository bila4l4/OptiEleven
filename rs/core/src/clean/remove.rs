//! Deletes one file, and is sure of which one. Between looking and deleting, someone could change a folder for a link to
//! another place, and this can run as administrator. So the file is opened, Windows says where it really is, and what is
//! deleted is what was opened, not what has that name.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    DELETE, FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
    FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX,
    FILE_DISPOSITION_INFO_EX_FLAGS, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_INFO_BY_HANDLE_CLASS, FILE_READ_ATTRIBUTES, FileDispositionInfo, FileDispositionInfoEx,
    GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW, SetFileInformationByHandle,
};

use super::walk::is_link;

pub struct Root {
    folder: PathBuf,
    /// The same one, as Windows says it: without short names nor links before it.
    real: String,
}

impl Root {
    /// `None`: it is a link, a whole drive, or it has one of `never` inside.
    pub fn open(folder: &Path, never: &[PathBuf]) -> Option<Self> {
        let file = open(folder, FILE_READ_ATTRIBUTES.0)?;
        let about = file.metadata().ok()?;
        if is_link(&about) || !about.is_dir() {
            return None;
        }
        let real = real_path(&file)?;
        // `\\?\C:\` ends so, and the others do not
        let inside = |path: &PathBuf| {
            let path = open(path, FILE_READ_ATTRIBUTES.0).and_then(|file| real_path(&file));
            path.is_some_and(|path| path == real || path.starts_with(&format!("{real}\\")))
        };
        if real.ends_with('\\') || never.iter().any(inside) {
            return None;
        }
        Some(Self { folder: folder.into(), real })
    }

    /// `path` is inside the folder, as the walk found it. Says if it is gone: one that is being used stays, and so does a
    /// folder with something in it.
    pub fn remove(&self, path: &Path) -> bool {
        let Ok(inside) = path.strip_prefix(&self.folder) else { return false };
        let Some(inside) = inside.to_str().filter(|inside| !inside.is_empty()) else {
            return false;
        };
        let wanted = format!("{}\\{}", self.real, inside.to_lowercase());
        let Some(file) = open(path, DELETE.0 | FILE_READ_ATTRIBUTES.0) else { return false };
        real_path(&file) == Some(wanted) && delete(&file)
    }
}

/// The thing itself: if it is a link, the link.
fn open(path: &Path, access: u32) -> Option<File> {
    OpenOptions::new()
        .access_mode(access)
        .custom_flags((FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS).0)
        .open(path)
        .ok()
}

/// In lower case.
pub fn real_path(file: &File) -> Option<String> {
    let mut name = vec![0_u16; 1024];
    loop {
        // SAFETY: the file is open and the buffer lives through the call.
        let length = unsafe {
            GetFinalPathNameByHandleW(handle(file), &mut name, GETFINALPATHNAMEBYHANDLE_FLAGS(0))
        } as usize;
        match length {
            0 => return None,
            _ if length < name.len() => {
                return Some(String::from_utf16_lossy(&name[..length]).to_lowercase());
            }
            _ => name.resize(length + 1, 0),
        }
    }
}

fn delete(file: &File) -> bool {
    let flags = [
        FILE_DISPOSITION_FLAG_DELETE,
        FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
        FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
    ];
    let flags = flags.iter().fold(0, |all, flag| all | flag.0);
    let new = FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_INFO_EX_FLAGS(flags) };
    // disks that are not NTFS only know the old way
    let old = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    set(file, FileDispositionInfoEx, &new) || set(file, FileDispositionInfo, &old)
}

fn set<T>(file: &File, class: FILE_INFO_BY_HANDLE_CLASS, what: &T) -> bool {
    let size = size_of::<T>() as u32;
    // SAFETY: the file is open, and `what` has the size that is said and lives through the call.
    unsafe { SetFileInformationByHandle(handle(file), class, (&raw const *what).cast(), size) }
        .is_ok()
}

fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}
