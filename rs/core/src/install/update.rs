//! Bringing this copy up to date. The administrator program looks for the version, downloads it and checks it by itself: it
//! believes nothing that the window says. The new one has to open here before it takes the place of this one.

use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::time::Duration;

use super::folders::{self, stage, swap};
use super::release::{self, Release, hash_of, tag_of};
use super::running::{self, close, open_as_person};
use super::unpack::{damaged, failed};
use super::{Paths, Version, is_installed};
use crate::files::read::Hash;
use crate::files::signature::signature;
use crate::ours::{SMALL, WINDOW, find_in};
use crate::system::{Error, Result};
use crate::web::{self, NetError, Question};

/// Where the releases come from.
pub trait Source {
    /// The address of the page of the newest one.
    fn latest(&self) -> Result<String>;
    /// Gives the pieces of a file, and how many bytes it has if that is known. It stops when `got` says no.
    fn read(&self, url: &str, got: &mut dyn FnMut(Option<u64>, &[u8]) -> bool) -> Result<()>;
}

/// The page of the project.
pub struct Internet;

const MOST: usize = 200 << 20;

impl Source for Internet {
    fn latest(&self) -> Result<String> {
        web::redirect(&release::latest()).map_err(why)
    }

    fn read(&self, url: &str, got: &mut dyn FnMut(Option<u64>, &[u8]) -> bool) -> Result<()> {
        const LONGEST: Duration = Duration::from_mins(30);
        // the page sends to the place where GitHub keeps the files
        let question = Question { most: MOST, all: LONGEST, follow: true, ..Question::default() };
        match web::read(url, &question, got).map_err(why)? {
            200 => Ok(()),
            _ => Err(why(NetError::Strange)),
        }
    }
}

fn why(error: NetError) -> Error {
    Error::new(match error {
        NetError::Offline => "No hay conexión con GitHub. Comprueba tu Internet y prueba otra vez.",
        NetError::Slow => "GitHub tarda demasiado en responder. Prueba otra vez.",
        NetError::Proxy => {
            "Tu red pide una contraseña para salir a Internet, y OptiEleven no la usa."
        }
        _ => "GitHub ha respondido algo que OptiEleven no entiende.",
    })
}

/// Of a folder of this PC. Only the package of the tests has it: with it an update can be tried before there is a release.
#[cfg(feature = "local-releases")]
pub struct Local;

#[cfg(feature = "local-releases")]
impl Source for Local {
    fn latest(&self) -> Result<String> {
        let tag = std::fs::read_to_string(r"C:\OptiEleven-releases\latest.txt");
        let tag = tag.map_err(|e| failed(&e))?;
        Ok(format!("https://github.com/bila4l4/OptiEleven/releases/tag/{}", tag.trim()))
    }

    fn read(&self, url: &str, got: &mut dyn FnMut(Option<u64>, &[u8]) -> bool) -> Result<()> {
        let name = url.rsplit('/').next().unwrap_or_default();
        let bytes = std::fs::read(Path::new(r"C:\OptiEleven-releases").join(name));
        let bytes = bytes.map_err(|e| failed(&e))?;
        got(Some(bytes.len() as u64), &bytes);
        Ok(())
    }
}

#[cfg(not(feature = "local-releases"))]
pub fn source() -> impl Source {
    Internet
}

#[cfg(feature = "local-releases")]
pub fn source() -> impl Source {
    Local
}

/// The newest one, if it is newer than this copy and did not fail here before.
pub fn newer(from: &dyn Source, paths: &Paths) -> Result<Option<Release>> {
    let tag = tag_of(&from.latest()?).ok_or_else(|| why(NetError::Strange))?;
    let release = Release::of(&tag).ok_or_else(damaged)?;
    let here = Version::at(&paths.app).ok_or_else(damaged)?;
    let failed = skipped(paths).is_some_and(|version| version == release.version);
    Ok((release.version > here && !failed).then_some(release))
}

/// The version that did not open here. 2.9 writes it too.
pub fn skipped(paths: &Paths) -> Option<Version> {
    let text = std::fs::read_to_string(paths.skip()).ok()?;
    let note: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    Version::parse(note.get("Version")?.as_str()?)
}

/// The version that waits beside this one, already checked.
pub fn waiting(paths: &Paths) -> Option<Version> {
    let here = Version::at(&paths.app)?;
    Version::at(&paths.next).filter(|next| *next > here && folders::is_ours(&paths.next))
}

/// A file of a release, with the hash that the release says that it has. `say`: from 0 to 100.
pub fn download(
    from: &dyn Source,
    sums: &str,
    url: &str,
    to: &mut (impl Write + Seek),
    say: &mut dyn FnMut(u8),
) -> Result<()> {
    let mut text = Vec::new();
    from.read(sums, &mut |_, part| {
        text.extend_from_slice(part);
        text.len() < 64 * 1024
    })?;
    let name = url.rsplit('/').next().unwrap_or_default();
    let wanted = hash_of(&String::from_utf8_lossy(&text), name).ok_or_else(damaged)?;
    let mut hash = Hash::new().ok_or_else(damaged)?;
    let (mut got, mut said, mut broken) = (0_u64, 0, None);
    from.read(url, &mut |all, part| {
        let hashed = hash.add(part).is_some();
        got += part.len() as u64;
        if let Err(e) = to.write_all(part) {
            broken = Some(failed(&e));
        }
        let percent = all.filter(|all| *all > 0).map_or(0, |all| (got * 100 / all).min(100) as u8);
        if percent > said {
            said = percent;
            say(percent);
        }
        hashed && broken.is_none()
    })
    .map_err(|e| broken.take().unwrap_or(e))?;
    to.rewind().map_err(|e| failed(&e))?;
    if hash.end() == Some(wanted) { Ok(()) } else { Err(damaged()) }
}

/// Leaves the newest version beside this one, ready to go in. `None`: there is none. Needs an administrator, for a copy in
/// Program Files.
pub fn prepare(
    from: &dyn Source,
    paths: &Paths,
    opens: &dyn Fn(&Path) -> bool,
    say: &mut dyn FnMut(u8),
) -> Result<Option<Version>> {
    if let Some(version) = waiting(paths) {
        return Ok(Some(version));
    }
    let Some(release) = newer(from, paths)? else { return Ok(None) };
    let folder = paths.home.join(format!("download-{}", crate::link::new_pipe_name()));
    std::fs::create_dir_all(&folder).map_err(|e| failed(&e))?;
    let done = download_and_stage(from, paths, &release, &folder, say);
    let _ = std::fs::remove_dir_all(&folder);
    done?;
    if !opens(&paths.next) {
        let note = serde_json::json!({ "Version": format!("v{}", release.version) });
        let _ = std::fs::write(paths.skip(), note.to_string());
        let _ = folders::remove_ours(&paths.next);
        return Err(Error::new(
            "La versión nueva no se abre en este PC. OptiEleven se queda como está.",
        ));
    }
    Ok(Some(release.version))
}

fn download_and_stage(
    from: &dyn Source,
    paths: &Paths,
    release: &Release,
    folder: &Path,
    say: &mut dyn FnMut(u8),
) -> Result<()> {
    let file = folder.join(release::ZIP);
    let mut zip = File::options().read(true).write(true).create_new(true).open(file);
    let zip = zip.as_mut().map_err(|e| failed(e))?;
    download(from, &release.sums, &release.zip, zip, say)?;
    let mine = signature(&paths.app.join("OptiEleven.exe"));
    stage(zip, paths, Some(release.version), Some(&mine), is_installed(&paths.app))
}

/// Opens its window where nobody sees it, and it says if it could.
pub fn opens(app: &Path) -> bool {
    const LONGEST: Duration = Duration::from_secs(60);
    let Ok(window) = open_as_person(&app.join("OptiEleven.exe"), "--check") else { return false };
    let code = window.wait(LONGEST);
    if code.is_none() {
        window.end();
    }
    code == Some(0)
}

/// The one that has just closed takes a moment. Another one can be open, like the small one: it is not closed for this.
fn windows_are_closed(app: &Path) -> bool {
    let is_open = || [WINDOW, SMALL].iter().any(|title| find_in(app, title).is_some());
    for _ in 0..20 {
        if !is_open() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

/// Puts the one that waits in its place, when the windows are closed. The icon opens again, and the window if the person
/// asked for it. `false`: it was not possible now, and it will be another day.
pub fn go_in(paths: &Paths, window: bool) -> bool {
    if !window && !windows_are_closed(&paths.app) {
        return false;
    }
    let icon = running::from(&paths.app).iter().any(|one| one.name == "optieleven-tray.exe");
    let done = close(&paths.app).and_then(|()| swap(paths)).is_ok();
    if done {
        let _ = folders::remove_ours(&paths.previous);
    }
    if window {
        let _ = open_as_person(&paths.app.join("OptiEleven.exe"), "");
    } else if icon {
        let _ = open_as_person(&paths.app.join("OptiEleven-Tray.exe"), "");
    }
    done
}

pub const NEWER: &str = "Ya tienes una versión más nueva de OptiEleven.";

/// Puts a release in `app`, in the place of the version that is there.
pub fn install(zip: impl Read + Seek, paths: &Paths) -> Result<()> {
    stage(zip, paths, None, None, is_installed(&paths.app))?;
    let (here, new) = (Version::at(&paths.app), Version::at(&paths.next));
    if here > new {
        let _ = folders::remove_ours(&paths.next);
        return Err(Error::new(NEWER));
    }
    close(&paths.app)?;
    swap(paths)?;
    folders::tidy(paths);
    Ok(())
}
