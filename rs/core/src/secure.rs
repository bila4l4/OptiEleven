//! The folder of the undo copies, where only administrators and SYSTEM may write. The same rules as in 2.9.
//!
//! Any account can make folders in ProgramData. So this one counts only if this app made it: it says so first in HKLM,
//! where only administrators can write. Whatever is not ours is set aside, never deleted, and links are never followed.

use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde_json::Value;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner,
    GetTokenInformation, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::CreateDirectoryW;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{BOOL, GUID, HSTRING, PWSTR, Result as WinResult};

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
        Store::open(&file)
    }
}

/// Opens the folder, or makes it. Needs an administrator.
pub fn open_secure(sys: &mut dyn System, path: &Path) -> Result<SecureFolder> {
    let mut set_aside = None;
    let marked = sys.reg(MARK.0, MARK.1)?.value == Value::from(path.to_string_lossy());
    if exists(path) && !marked {
        set_aside = Some(put_aside(path)?);
    }
    if !marked {
        // before the folder exists: another panel that sees the folder has to find the mark
        sys.set_reg(MARK.0, MARK.1, &path.to_string_lossy().into(), Kind::String)?;
    }
    if exists(path) && !all_own(path)? {
        set_aside = Some(put_aside(path)?);
    }
    protect(path)?;
    let note = set_aside.as_ref().map(|aside| {
        let name = aside.file_name().unwrap_or_default().to_string_lossy();
        format!(
            "La carpeta segura no era de fiar (la creó otra cuenta o tenía archivos ajenos). Se ha apartado como {name} y se ha creado una nueva."
        )
    });
    Ok(SecureFolder { path: path.into(), set_aside, note })
}

/// Of Administrators or SYSTEM, and neither it nor its folder is a link.
pub fn is_trusted(path: &Path) -> bool {
    let not_links = !is_link(path) && path.parent().is_none_or(|folder| !is_link(folder));
    not_links && owner(path).is_ok_and(|sid| sid == ADMINISTRATORS || sid == SYSTEM)
}

/// The same, or of this account: Windows can give it what it makes as administrator.
fn is_own(path: &Path) -> Result<bool> {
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
    matches!(&parts[..], [first, _, last] if first == "uninstall" && last == "files")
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
fn is_link(path: &Path) -> bool {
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

fn protect(path: &Path) -> Result<()> {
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
struct Rights(Local<PSECURITY_DESCRIPTOR>);

impl Rights {
    fn new() -> WinResult<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: Windows writes the pointer, and `Local` frees it.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(RIGHTS),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;
        }
        Ok(Self(Local(descriptor)))
    }

    fn create(&self, path: &Path) -> WinResult<()> {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0.0,
            bInheritHandle: false.into(),
        };
        // SAFETY: the descriptor lives as long as `self`.
        unsafe { CreateDirectoryW(&HSTRING::from(path), Some(&attributes)) }
    }

    fn set(&self, path: &Path) -> WinResult<()> {
        let (mut owner, mut list) = (PSID::default(), std::ptr::null_mut());
        let (mut present, mut ignored) = (BOOL::default(), BOOL::default());
        // SAFETY: the owner and the list point inside the descriptor, which lives as long as `self`.
        unsafe {
            GetSecurityDescriptorOwner(self.0.0, &mut owner, &mut ignored)?;
            GetSecurityDescriptorDacl(self.0.0, &mut present, &mut list, &mut ignored)?;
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

fn this_account() -> WinResult<String> {
    // SAFETY: the buffer is bigger than the longest TOKEN_USER (a SID has at most 68 bytes) and aligned for it.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let mut buffer = [0_u64; 32];
        let mut size = 0;
        let result = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            &mut size,
        );
        let _ = CloseHandle(token);
        result?;
        sid_text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

/// # Safety
/// `sid` must point to a valid SID.
unsafe fn sid_text(sid: PSID) -> WinResult<String> {
    let mut text = PWSTR::null();
    // SAFETY: the caller answers for `sid`; Windows writes the text, and `Local` frees it.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text)?;
        let text = Local(text);
        Ok(text.0.to_string()?)
    }
}

/// Memory that Windows gave and has to get back.
struct Local<T: Copy + Pointer>(T);

trait Pointer {
    fn raw(self) -> *mut core::ffi::c_void;
}

impl Pointer for PWSTR {
    fn raw(self) -> *mut core::ffi::c_void {
        self.0.cast()
    }
}

impl Pointer for PSECURITY_DESCRIPTOR {
    fn raw(self) -> *mut core::ffi::c_void {
        self.0
    }
}

impl<T: Copy + Pointer> Drop for Local<T> {
    fn drop(&mut self) {
        // SAFETY: only built with memory that Windows says to free this way.
        unsafe { LocalFree(Some(HLOCAL(self.0.raw()))) };
    }
}
