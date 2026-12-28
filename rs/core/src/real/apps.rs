//! Store apps and OneDrive.

use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::{DeploymentResult, PackageManager, RemovalOptions};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_LocalAppData, FOLDERID_Pictures,
    FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::{GUID, HRESULT, HSTRING, Result as WinResult};

use super::{Key, RealSystem, run_program, system_folder, windows_error};
use crate::system::{Error, Level, Result, System};

const CANNOT_READ: &str = "No se pudieron leer las aplicaciones";

/// None: part of Windows, which does not let anyone remove it, or not readable.
fn name(package: &Package) -> Option<String> {
    if package.SignatureKind() == Ok(PackageSignatureKind::System) {
        return None;
    }
    Some(package.Id().ok()?.Name().ok()?.to_string_lossy())
}

/// `person` is a SID; empty for this account.
pub fn installed(person: &str) -> Result<Vec<String>> {
    let packages =
        PackageManager::new().and_then(|m| m.FindPackagesByUserSecurityId(&HSTRING::from(person)));
    let packages = packages.map_err(|e| windows_error(CANNOT_READ, &e))?;
    Ok(packages.into_iter().filter_map(|package| name(&package)).collect())
}

pub fn remove(sys: &mut RealSystem, names: &[&str]) -> Result<Vec<Error>> {
    let cannot_read = |e| windows_error(CANNOT_READ, &e);
    let manager = PackageManager::new().map_err(cannot_read)?;
    let find = |package: &Package| {
        let name = name(package)?;
        names.iter().any(|n| n.eq_ignore_ascii_case(&name)).then_some(name)
    };
    let mut stay = Vec::new();
    for package in manager.FindPackages().map_err(cannot_read)? {
        let Some(name) = find(&package) else { continue };
        match remove_one(&manager, &package) {
            Ok(()) => sys.log(Level::Info, &format!("  quitada: {name}")),
            Err(e) => stay.push(windows_error(&format!("No se pudo quitar {name}"), &e)),
        }
    }
    // without this, each new account would get it again
    for package in manager.FindProvisionedPackages().map_err(cannot_read)? {
        let Some(name) = find(&package) else { continue };
        if let Err(e) = remove_for_new_accounts(&manager, &package) {
            let what = format!("No se pudo quitar {name} para las cuentas nuevas");
            stay.push(windows_error(&what, &e));
        }
    }
    Ok(stay)
}

fn remove_one(manager: &PackageManager, package: &Package) -> WinResult<()> {
    /// Gone with another package of the same app.
    const NOT_FOUND: HRESULT = HRESULT(0x8007_3CF1_u32.cast_signed());
    let full_name = package.Id()?.FullName()?;
    let removal =
        manager.RemovePackageWithOptionsAsync(&full_name, RemovalOptions::RemoveForAllUsers)?;
    match removal.join().and_then(|result| finished(&result)) {
        Err(e) if e.code() == NOT_FOUND => Ok(()),
        result => result,
    }
}

fn remove_for_new_accounts(manager: &PackageManager, package: &Package) -> WinResult<()> {
    let family = package.Id()?.FamilyName()?;
    finished(&manager.DeprovisionPackageForAllUsersAsync(&family)?.join()?)
}

fn finished(result: &DeploymentResult) -> WinResult<()> {
    result.ExtendedErrorCode()?.ok()
}

// ---------- OneDrive

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows gives a text that is freed after it was read.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_hstring();
        CoTaskMemFree(Some(path.0.cast()));
        Some(PathBuf::from(text.to_os_string()))
    }
}

/// It installs in the folder of each account, or in Program Files for all of them.
pub fn has_onedrive() -> bool {
    let places = [
        (FOLDERID_LocalAppData, r"Microsoft\OneDrive\OneDrive.exe"),
        (FOLDERID_ProgramFiles, r"Microsoft OneDrive\OneDrive.exe"),
    ];
    places.iter().any(|(id, file)| known_folder(id).is_some_and(|f| f.join(file).exists()))
}

pub fn why_onedrive_stays(sys: &RealSystem) -> Option<String> {
    let variables = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"];
    let mut roots: Vec<PathBuf> =
        variables.iter().filter_map(std::env::var_os).map(PathBuf::from).collect();
    let accounts = r"HKCU:\Software\Microsoft\OneDrive\Accounts";
    let names = match Key::open(accounts, false) {
        Ok(Some(key)) => key.names(),
        Ok(None) => Vec::new(),
        Err(_) => return Some(CANNOT_CHECK.into()),
    };
    for name in names {
        match sys.reg(&format!(r"{accounts}\{name}"), "UserFolder") {
            Ok(folder) => roots.extend(folder.value.as_str().map(PathBuf::from)),
            Err(_) => return Some(CANNOT_CHECK.into()),
        }
    }
    let personal = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Pictures];
    let folders: Vec<PathBuf> = personal.iter().filter_map(known_folder).collect();
    onedrive_block(&roots, &folders)
}

const CANNOT_CHECK: &str = "No se ha podido comprobar si todos los archivos de OneDrive están en este PC, así que no se quita.";
const FOLDERS_INSIDE: &str = "El Escritorio, Documentos o Imágenes están dentro de OneDrive. Antes, en OneDrive > Configuración > Copia de seguridad, deja de guardarlos allí.";
const ONLY_IN_THE_CLOUD: &str = "Hay archivos de OneDrive que solo están en la nube. Antes, en su carpeta, elige «Mantener siempre en este dispositivo» y espera a que se descarguen.";

/// Why OneDrive cannot be removed now: without it, a file that is only in the cloud can no longer be opened from this PC,
/// and a Desktop or Documents inside its folder stops syncing without notice. What cannot be checked counts as a reason.
pub fn onedrive_block(roots: &[PathBuf], folders: &[PathBuf]) -> Option<String> {
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    for root in roots.iter().filter(|root| root.is_dir()) {
        if folders.iter().any(|folder| lower(folder).starts_with(lower(root))) {
            return Some(FOLDERS_INSIDE.into());
        }
        match has_cloud_files(root) {
            Ok(false) => {}
            Ok(true) => return Some(ONLY_IN_THE_CLOUD.into()),
            Err(_) => return Some(CANNOT_CHECK.into()),
        }
    }
    None
}

/// Reading the attributes downloads nothing.
fn has_cloud_files(root: &Path) -> std::io::Result<bool> {
    /// Offline, recall on open, recall on data access.
    const CLOUD: u32 = 0x44_1000;
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            // a link leads out of OneDrive, or round in circles
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() && entry.metadata()?.file_attributes() & CLOUD != 0 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// With the uninstaller that Windows has, not with winget: that one is in a folder of the person, and this runs as
/// administrator.
pub fn remove_onedrive() -> Result<()> {
    let system = system_folder()?;
    let places = [
        system.join("OneDriveSetup.exe"),
        system.with_file_name("SysWOW64").join("OneDriveSetup.exe"),
    ];
    let Some(setup) = places.iter().find(|file| file.exists()) else {
        return Err(Error::new(
            "Windows no tiene aquí el desinstalador de OneDrive. Quítalo en Configuración > Aplicaciones.",
        ));
    };
    let result = run_program(setup, &["/uninstall"]);
    // what counts is whether it is still there, not the code it ends with
    match (has_onedrive(), result) {
        (false, _) => Ok(()),
        (true, Err(e)) => Err(e),
        (true, Ok(())) => Err(Error::new("El desinstalador de OneDrive no lo quitó.")),
    }
}
