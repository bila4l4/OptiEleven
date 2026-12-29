//! The apps of the Store of this person. Windows takes them away whole, and they leave nothing behind.

use std::path::{Path, PathBuf};

use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;

use crate::system::{Error, Result, why};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreApp {
    /// The whole name of its package.
    pub id: String,
    pub name: String,
    pub maker: String,
    pub picture: Option<PathBuf>,
}

/// Without the parts of Windows, which cannot go, and what other apps need.
pub fn all() -> Vec<StoreApp> {
    let packages = PackageManager::new()
        .and_then(|all| all.FindPackagesByUserSecurityId(&HSTRING::new()))
        .map(|all| all.into_iter().filter_map(|package| read(&package)).collect());
    packages.unwrap_or_default()
}

fn read(package: &Package) -> Option<StoreApp> {
    let is = |answer: windows::core::Result<bool>| answer.unwrap_or(false);
    if package.SignatureKind().ok()? == PackageSignatureKind::System
        || is(package.IsFramework())
        || is(package.IsResourcePackage())
        || is(package.IsOptional())
    {
        return None;
    }
    let name = package.DisplayName().ok()?.to_string_lossy();
    // parts without a name to show are not for the person
    if name.is_empty() || name.starts_with("ms-resource:") {
        return None;
    }
    let logo = package.Logo().and_then(|logo| logo.RawUri()).ok();
    Some(StoreApp {
        id: package.Id().ok()?.FullName().ok()?.to_string_lossy(),
        name,
        maker: package.PublisherDisplayName().map(|m| m.to_string_lossy()).unwrap_or_default(),
        picture: logo.and_then(|logo| logo_file(&logo.to_string_lossy())),
    })
}

/// `file:///C:/…/Logo.png`, or the path. The file that is there has its size in its name: `Logo.scale-200.png`.
fn logo_file(logo: &str) -> Option<PathBuf> {
    let text = logo.strip_prefix("file:///").unwrap_or(logo).replace("%20", " ");
    let path = PathBuf::from(text.replace('/', "\\"));
    if path.is_file() {
        return Some(path);
    }
    let start = format!("{}.", path.file_stem()?.to_string_lossy()).to_lowercase();
    let end = format!(".{}", path.extension()?.to_string_lossy()).to_lowercase();
    let files = std::fs::read_dir(path.parent()?).ok()?.flatten().map(|entry| entry.path());
    let is_one = |file: &Path| {
        let name = file.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        name.starts_with(&start) && name.ends_with(&end) && !name.contains("contrast")
    };
    files.filter(|file| is_one(file)).min()
}

/// Only for this person.
pub fn remove(id: &str) -> Result<()> {
    let removed = PackageManager::new()
        .and_then(|all| all.RemovePackageAsync(&HSTRING::from(id)))
        .and_then(|going| going.join())
        .and_then(|result| result.ExtendedErrorCode()?.ok());
    removed.map_err(|e| Error { message: why(&e), code: Some(e.code().0) })
}
