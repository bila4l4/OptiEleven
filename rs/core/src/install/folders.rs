//! The folders of the app: the new one is put beside, checked, and takes the place of the old one in a moment.

use std::fs::{read_dir, remove_dir_all, rename};
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::time::Duration;

use windows::Win32::Storage::FileSystem::CreateDirectoryW;
use windows::core::HSTRING;

use super::unpack::{damaged, failed, unpack};
use super::{Paths, Version};
use crate::files::answer::Signature;
use crate::files::signature::signature;
use crate::secure::is_link;
use crate::security::Descriptor;
use crate::system::{Error, Result, why};

/// The programs of the app. The first two were there in all the versions.
pub const PROGRAMS: [&str; 4] =
    ["OptiEleven.exe", "OptiEleven-Admin.exe", "OptiEleven-Tray.exe", "OptiEleven-Console.exe"];

/// Administrators and SYSTEM do anything, the rest read. Who made it has no more than the rest: it can be the account of the
/// person, whose programs do not ask Windows.
const RIGHTS: &str =
    "O:BAG:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)";

pub const DOES_NOT_OPEN: &str =
    "La versión nueva no se abre en este PC. OptiEleven se queda como está.";

/// Unpacks a release beside the app and checks it. It gets the name of the one that waits only after `opens` said yes, so
/// one that was not tried never goes in, also if the PC is turned off in the middle. `version`: the one that it has to be, if that is known. `mine`: who signed the copy that is there. `guarded`: only administrators
/// can write in it.
pub fn stage(
    zip: impl Read + Seek,
    paths: &Paths,
    version: Option<Version>,
    mine: Option<&Signature>,
    guarded: bool,
    opens: &dyn Fn(&Path) -> bool,
) -> Result<()> {
    let part = paths.part();
    remove(&part)?;
    std::fs::create_dir_all(&paths.home).map_err(|e| failed(&e))?;
    if guarded {
        make_guarded(&part)?;
    } else {
        std::fs::create_dir(&part).map_err(|e| failed(&e))?;
    }
    let ready = unpack(zip, &part).and_then(|()| check(&part, version, mine)).and_then(|()| {
        if !opens(&part) {
            return Err(Error::new(DOES_NOT_OPEN));
        }
        remove_ours(&paths.next)?;
        // the program that was tried has just ended, and an antivirus looks at the new files
        with_patience(|| rename(&part, &paths.next)).map_err(|e| failed(&e))
    });
    if ready.is_err() {
        let _ = remove(&part);
    }
    ready
}

fn with_patience(does: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    for _ in 0..20 {
        if does().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    does()
}

fn make_guarded(folder: &Path) -> Result<()> {
    let make = || {
        let rights = Descriptor::new(RIGHTS)?;
        // SAFETY: the rights live through the call.
        unsafe { CreateDirectoryW(&HSTRING::from(folder), Some(&rights.attributes())) }
    };
    make().map_err(|e| Error { message: why(&e), code: Some(e.code().0) })
}

/// That it is whole, that it is the version that it says, and that who signed it can take the place of this one.
fn check(folder: &Path, version: Option<Version>, mine: Option<&Signature>) -> Result<()> {
    let files = files_of(folder).ok_or_else(damaged)?;
    let is_there = |name: &str| folder.join(name).is_file();
    let whole = files.iter().all(|name| is_there(name)) && PROGRAMS.iter().all(|p| is_there(p));
    let is = Version::at(folder);
    if !whole || is.is_none() || version.is_some_and(|wanted| is != Some(wanted)) {
        return Err(damaged());
    }
    let theirs = PROGRAMS.map(|name| signature(&folder.join(name)));
    if is_accepted(mine, &theirs) {
        Ok(())
    } else {
        Err(Error::new("La versión nueva de OptiEleven no está firmada por quien firmó esta."))
    }
}

/// All signed by the same one, who has to be who signed this copy. Nobody is fine while this copy is not signed either.
pub fn is_accepted(mine: Option<&Signature>, theirs: &[Signature]) -> bool {
    let Some(first) = theirs.first() else { return false };
    let together = theirs.iter().all(|one| one == first);
    let known = matches!(first, Signature::None | Signature::Valid(_));
    let follows = match mine {
        Some(Signature::Valid(_)) => mine == Some(first),
        _ => true,
    };
    together && known && follows
}

/// What the release says that it has. `None`: it does not say, or it names something outside.
fn files_of(folder: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(folder.join("files.txt")).ok()?;
    let names: Vec<String> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(|line| line.trim().replace('/', "\\"))
        .filter(|line| !line.is_empty())
        .collect();
    let inside =
        |name: &String| !name.contains(':') && !name.split('\\').any(|p| p == ".." || p.is_empty());
    (!names.is_empty() && names.iter().all(inside)).then_some(names)
}

/// Puts the one that waits in the place of the app, which stays in `previous`. If it cannot, all is as it was.
pub fn swap(paths: &Paths) -> Result<()> {
    if !is_ours(&paths.next) {
        return Err(damaged());
    }
    remove_ours(&paths.previous)?;
    let had = paths.app.exists();
    if had {
        move_folder(&paths.app, &paths.previous).map_err(|_| in_use())?;
    }
    if let Err(e) = move_folder(&paths.next, &paths.app) {
        if had {
            let _ = move_folder(&paths.previous, &paths.app);
        }
        return Err(failed(&e));
    }
    if had {
        keep_own(&paths.previous, &paths.app);
    }
    Ok(())
}

pub const IN_USE: &str =
    "Windows está usando los archivos de OptiEleven. Ciérralo y prueba otra vez.";

pub fn in_use() -> Error {
    Error::new(IN_USE)
}

/// A program that has just closed lets go of its files a moment later.
fn move_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    const TRIES: u32 = 20;
    let mut tries = 0;
    loop {
        match rename(from, to) {
            Err(_) if tries < TRIES => tries += 1,
            done => return done,
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// The files that the person put in the folder of the app are not of any release: they go to the new one.
fn keep_own(old: &Path, new: &Path) {
    const MOST: usize = 200;
    const MOST_BYTES: u64 = 50 << 20;
    let Some(files) = files_of(old) else { return };
    let released: std::collections::HashSet<String> =
        files.iter().map(|name| name.to_lowercase()).collect();
    let (mut count, mut bytes, mut left) = (0, 0, vec![old.to_path_buf()]);
    while let Some(folder) = left.pop() {
        for entry in read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(name) = path.strip_prefix(old) else { continue };
            if is_link(&path) || name.to_string_lossy().starts_with(".update") {
                continue;
            }
            if path.is_dir() {
                left.push(path);
                continue;
            }
            let to = new.join(name);
            if to.exists() || released.contains(&name.to_string_lossy().to_lowercase()) {
                continue;
            }
            count += 1;
            bytes += entry.metadata().map_or(0, |data| data.len());
            if count > MOST || bytes > MOST_BYTES {
                return;
            }
            if let Some(folder) = to.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let _ = std::fs::copy(&path, to);
        }
    }
}

/// A folder with a version of the app, and not a link to another place.
pub fn is_ours(folder: &Path) -> bool {
    let has = |name: &str| folder.join(name).is_file();
    !is_link(folder) && has("version.txt") && (has("OptiEleven.exe") || has("OptiEleven.ps1"))
}

/// Deletes a folder of a version. Anything else with that name is not touched, and stops who asked.
pub fn remove_ours(folder: &Path) -> Result<()> {
    if folder.exists() && !is_ours(folder) {
        return Err(Error::new(format!("Esta carpeta no es de OptiEleven: {}", folder.display())));
    }
    remove(folder)
}

/// Deletes what is inside, without following links.
fn remove(folder: &Path) -> Result<()> {
    match remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(failed(&e)),
        _ => Ok(()),
    }
}

/// What an update that did not end left in Program Files, also of the ones of 2.9. What is in use stays for another day.
pub fn tidy(paths: &Paths) {
    const STARTS: [&str; 4] = ["update-", "download-", "optieleven-update-", "optieleven-setup-"];
    let _ = remove(&paths.part());
    if !paths.trial().exists() {
        let _ = remove_ours(&paths.previous);
        let _ = remove_ours(&paths.failed);
    }
    for path in read_dir(&paths.home).into_iter().flatten().flatten().map(|entry| entry.path()) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if path.is_dir() && !is_link(&path) && STARTS.iter().any(|start| name.starts_with(start)) {
            let _ = remove(&path);
        }
    }
}

/// How much it weighs, in KB, as Settings > Apps wants it.
pub(super) fn weight(folder: &Path) -> u32 {
    let (mut bytes, mut left) = (0, vec![PathBuf::from(folder)]);
    while let Some(folder) = left.pop() {
        for entry in read_dir(folder).into_iter().flatten().flatten() {
            match entry.metadata() {
                Ok(data) if data.is_dir() => left.push(entry.path()),
                Ok(data) => bytes += data.len(),
                Err(_) => {}
            }
        }
    }
    u32::try_from(bytes / 1024).unwrap_or(u32::MAX)
}
