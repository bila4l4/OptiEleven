//! The folder of the undo copies, where only administrators and SYSTEM may write. The same rules as in 2.9.
//!
//! Any account can make folders in ProgramData. So this one counts only if this app made it: it says so first in HKLM,
//! where only administrators can write. Whatever is not ours is set aside, never deleted, and links are never followed.

use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde_json::Value;
use windows::Win32::Security::Authorization::{
    GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
};
use windows::Win32::Storage::FileSystem::CreateDirectoryW;
use windows::core::{BOOL, GUID, HSTRING, Result as WinResult};

use crate::security::{Descriptor, Local, sid_text, this_account};
use crate::store::Store;
use crate::system::{Error, Kind, Result, System};
use crate::time;

const MARK: (&str, &str) = (r"HKLM:\SOFTWARE\OptiEleven", "SecureFolder");
const ADMINISTRATORS: &str = "S-1-5-32-544";
const SYSTEM: &str = "S-1-5-18";
/// Owned by Administrators. Administrators and SYSTEM do anything, users read, nothing comes from the folder above.
const RIGHTS: &str = "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)";

pub struct SecureFolder {
    pub path: PathBuf,
    /// Where the folder that was in its place is now.
    pub set_aside: Option<PathBuf>,
    /// What the person should know.
    pub note: Option<String>,
    /// Why the undo copies of an old version are not used.
    pub old: Option<String>,
}

impl SecureFolder {
    /// The undo copies in it, if an administrator wrote them.
    pub fn store(&self) -> Result<Store> {
        let file = self.path.join("backup.json");
        if std::fs::symlink_metadata(&file).is_ok() && !is_own(&file)? {
            return Err(Error::new(
                "La copia de deshacer (backup.json) no la escribió el panel como administrador: no se usa ni se escribe.",
            ));
        }
        let mut store = Store::open(&file)?;
        store.lost.clone_from(&self.old);
        Ok(store)
    }
}

/// Opens the folder, or makes it. Needs an administrator.
pub fn open_secure(sys: &mut dyn System, path: &Path) -> Result<SecureFolder> {
    open_secure_from(sys, path, None)
}

/// The same, with what versions up to 2.3 kept in `old`, inside the data folder.
pub fn open_secure_from(
    sys: &mut dyn System,
    path: &Path,
    old: Option<&Path>,
) -> Result<SecureFolder> {
    let mut set_aside = None;
    let marked = sys.reg(MARK.0, MARK.1)?.value == Value::from(path.to_string_lossy());
    if exists(path) && !marked {
        set_aside = Some(put_aside(path)?);
    }
    if !marked {
        // before the folder exists: another panel that sees the folder has to find the mark
        sys.set_reg(MARK.0, MARK.1, &path.to_string_lossy().into(), Kind::String)?;
    }
    let open_folder = old.and_then(Path::parent);
    let old = old.map_or(Ok(None), |old| move_old(old, path))?;
    set_aside = set_aside_if_not_ours(path)?.or(set_aside);
    protect(path)?;
    let loose = open_folder.and_then(|folder| move_loose(folder, path));
    let note = set_aside.as_ref().map(|aside| {
        let name = aside.file_name().unwrap_or_default().to_string_lossy();
        format!(
            "La carpeta segura no era de fiar (la creó otra cuenta o tenía archivos ajenos). Se ha apartado como {name} y se ha creado una nueva."
        )
    });
    Ok(SecureFolder { path: path.into(), set_aside, note: loose.or(note), old })
}

/// Moves the old folder whole. The new place is checked after this, where nobody can swap it any more. Returns why if the
/// old one has something and is not used. If it cannot be moved it fails, because a new empty folder would hide its copies.
fn move_old(old: &Path, new: &Path) -> Result<Option<String>> {
    let is_empty = |folder: &Path| std::fs::read_dir(folder).map(|mut e| e.next().is_none());
    if is_empty(old).unwrap_or(true) {
        return Ok(None);
    }
    if !old.parent().map_or(Ok(false), is_own)? || !is_trusted(old) {
        return Ok(Some(not_ours(old)));
    }
    if exists(new) {
        if !is_empty(new).map_err(|e| failed(new, &e.into()))? {
            // an older OptiEleven was used after this one
            return Ok(Some(format!(
                "Hay copias de deshacer de una versión anterior que aquí no se usan ({}). Para deshacer esos cambios abre esa versión; si ya no te hacen falta, borra la carpeta.",
                old.display()
            )));
        }
        std::fs::remove_dir(new).map_err(|e| failed(new, &e.into()))?;
    }
    match std::fs::rename(old, new) {
        Ok(()) => Ok(None),
        // another panel has just done it
        Err(_) if exists(new) && !exists(old) => Ok(None),
        Err(e) => Err(Error {
            message: format!(
                "no se pudo mover la carpeta segura antigua; cierra otros paneles y vuelve a abrir OptiEleven. {e}"
            ),
            code: e.raw_os_error(),
        }),
    }
}

/// The first versions left `backup.json` in the open folder. It counts only if an administrator wrote it. Returns why not.
fn move_loose(folder: &Path, secure: &Path) -> Option<String> {
    let (file, new) = (folder.join("backup.json"), secure.join("backup.json"));
    if !exists(&file) || exists(&new) {
        return None;
    }
    if !is_own(folder).unwrap_or(false) || !is_trusted(&file) {
        return Some("La copia antigua (backup.json) de la carpeta abierta no la escribió el panel como administrador: no se usa.".into());
    }
    let error = std::fs::rename(&file, &new).err()?;
    Some(format!("No se pudo mover la copia antigua (backup.json): {error}"))
}

pub(crate) fn not_ours(old: &Path) -> String {
    format!(
        "La carpeta segura antigua no es de fiar, porque la pudo cambiar otra cuenta: no se usa ({}).",
        old.display()
    )
}

/// If the folder is not ours, or has something that is not. Returns where it is now.
pub(crate) fn set_aside_if_not_ours(path: &Path) -> Result<Option<PathBuf>> {
    if exists(path) && !all_own(path)? { put_aside(path).map(Some) } else { Ok(None) }
}

/// Of Administrators or SYSTEM, and neither it nor its folder is a link.
pub fn is_trusted(path: &Path) -> bool {
    let not_links = !is_link(path) && path.parent().is_none_or(|folder| !is_link(folder));
    not_links && owner(path).is_ok_and(|sid| sid == ADMINISTRATORS || sid == SYSTEM)
}

/// The same, or of this account: Windows can give it what it makes as administrator.
pub(crate) fn is_own(path: &Path) -> Result<bool> {
    if is_link(path) {
        return Ok(false);
    }
    let me = this_account().map_err(|e| failed(path, &e))?;
    Ok(owner(path).is_ok_and(|sid| sid == ADMINISTRATORS || sid == SYSTEM || sid == me))
}

/// The folder is trusted and all of what is inside is ours.
fn all_own(root: &Path) -> Result<bool> {
    if !is_trusted(root) {
        return Ok(false);
    }
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(_) if folder != root && is_gone(&folder) => continue,
            Err(e) => return Err(failed(&folder, &e.into())),
        };
        for entry in entries {
            let path = entry.map_err(|e| failed(&folder, &e.into()))?.path();
            if !is_own(&path)? {
                // a temporary file of another open panel, already renamed
                if is_gone(&path) {
                    continue;
                }
                return Ok(false);
            }
            if path.is_dir() && !is_payload(root, &path) {
                folders.push(path);
            }
        }
    }
    Ok(true)
}

/// `uninstall\<backup>\files`: files that the uninstaller moved. They keep their owner, and are never run or read.
fn is_payload(root: &Path, path: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(root) else { return false };
    let parts: Vec<String> =
        inside.iter().map(|part| part.to_string_lossy().to_lowercase()).collect();
    // up to 2.3 they were inside the data folder
    let parts = parts.strip_prefix(&["secure".to_string()][..]).unwrap_or(&parts);
    matches!(parts, [first, _, last] if first == "uninstall" && last == "files")
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok() || !is_gone(path)
}

/// Asked to the list of its folder: something that denies access to everyone must not pass for missing.
fn is_gone(path: &Path) -> bool {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return false };
    match std::fs::read_dir(folder) {
        Ok(entries) => !entries.flatten().any(|e| e.file_name().eq_ignore_ascii_case(name)),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Not being able to look counts as a link: it is not trusted.
pub(crate) fn is_link(path: &Path) -> bool {
    const REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path).map_or(true, |m| m.file_attributes() & REPARSE_POINT != 0)
}

fn put_aside(path: &Path) -> Result<PathBuf> {
    let date: String = time::now().chars().filter(char::is_ascii_digit).collect();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let aside = path.with_file_name(format!("{name}.untrusted-{date}"));
    std::fs::rename(path, &aside).map_err(|e| failed(path, &e.into()))?;
    Ok(aside)
}

pub(crate) fn protect(path: &Path) -> Result<()> {
    let rights = Rights::new().map_err(|e| failed(path, &e))?;
    if !exists(path) {
        // It is born protected, with a name that nobody can guess, and then takes its place. If someone makes one there
        // meanwhile, the move fails and nothing of theirs is used.
        let new = path.with_file_name(format!(
            "{}.new-{:?}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            GUID::new().map_err(|e| failed(path, &e))?
        ));
        rights.create(&new).map_err(|e| failed(path, &e))?;
        if let Err(e) = std::fs::rename(&new, path) {
            let _ = std::fs::remove_dir(&new);
            // another panel that opened at the same time may have made it: checked like any other
            if !exists(path) || !all_own(path)? {
                return Err(failed(path, &e.into()));
            }
        }
    }
    rights.set(path).map_err(|e| failed(path, &e))?;
    if is_trusted(path) {
        Ok(())
    } else {
        Err(Error::new(format!("La carpeta segura no quedó protegida: {}", path.display())))
    }
}

fn failed(path: &Path, e: &windows::core::Error) -> Error {
    Error {
        message: format!(
            "No se pudo proteger la carpeta segura ({}): {}",
            path.display(),
            e.message()
        ),
        code: Some(e.code().0),
    }
}

/// `RIGHTS`, as Windows wants them.
struct Rights(Descriptor);

impl Rights {
    fn new() -> WinResult<Self> {
        Descriptor::new(RIGHTS).map(Self)
    }

    fn create(&self, path: &Path) -> WinResult<()> {
        // SAFETY: the descriptor lives as long as `self`.
        unsafe { CreateDirectoryW(&HSTRING::from(path), Some(&self.0.attributes())) }
    }

    fn set(&self, path: &Path) -> WinResult<()> {
        let (mut owner, mut list) = (PSID::default(), std::ptr::null_mut());
        let (mut present, mut ignored) = (BOOL::default(), BOOL::default());
        // SAFETY: the owner and the list point inside the descriptor, which lives as long as `self`.
        unsafe {
            GetSecurityDescriptorOwner(self.0.raw(), &mut owner, &mut ignored)?;
            GetSecurityDescriptorDacl(self.0.raw(), &mut present, &mut list, &mut ignored)?;
            SetNamedSecurityInfoW(
                &HSTRING::from(path),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION
                    | DACL_SECURITY_INFORMATION
                    | PROTECTED_DACL_SECURITY_INFORMATION,
                Some(owner),
                None,
                Some(list),
                None,
            )
            .ok()
        }
    }
}

fn owner(path: &Path) -> WinResult<String> {
    let (mut sid, mut descriptor) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
    // SAFETY: `sid` points inside the descriptor, which `Local` frees after it was read.
    unsafe {
        GetNamedSecurityInfoW(
            &HSTRING::from(path),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut sid),
            None,
            None,
            None,
            &mut descriptor,
        )
        .ok()?;
        let _free = Local(descriptor);
        sid_text(sid)
    }
}
