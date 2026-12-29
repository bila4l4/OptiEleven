//! The repairs that need an administrator, and what the programs of Windows say while they work.

use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::{Ending, Going, Repair};
use crate::real::{is_service_running, start_service, stop_service, system_folder};
use crate::system::{Error, Result};

const NO_WINDOW: u32 = 0x0800_0000;

/// Finds how much is done in what a program writes, in any language and with letters of one or two bytes.
#[derive(Default)]
pub struct Percent {
    /// What could be the start of a number.
    number: String,
}

impl Percent {
    /// The last one in this piece.
    pub fn feed(&mut self, piece: &[u8]) -> Option<u8> {
        let mut last = None;
        for byte in piece {
            match byte {
                0 => {}
                b'0'..=b'9' | b'.' | b',' | b' ' => self.number.push(char::from(*byte)),
                b'%' => {
                    let whole =
                        self.number.trim().split(['.', ',', ' ']).next().unwrap_or_default();
                    last = whole.parse().ok().filter(|percent| *percent <= 100).or(last);
                    self.number.clear();
                }
                _ => self.number.clear(),
            }
        }
        last
    }
}

/// Runs a program of Windows without a window, and says how far it is. The answer is its code.
fn follow(name: &str, arguments: &[&str], going: &mut dyn FnMut(u8)) -> Result<i32> {
    let program = system_folder()?.join(name);
    let cannot = |_| Error::new("No se pudo abrir la herramienta de Windows que lo hace.");
    let mut child = Command::new(&program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(cannot)?;
    let mut output = child.stdout.take().expect("asked above");
    let mut percent = Percent::default();
    let mut said = None;
    let mut piece = [0; 256];
    loop {
        match output.read(&mut piece) {
            Ok(0) => break,
            Ok(length) => {
                let now = percent.feed(&piece[..length]);
                if now.is_some() && now != said {
                    said = now;
                    going(now.unwrap_or(0));
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    let status = child.wait().map_err(cannot)?;
    Ok(status.code().unwrap_or(-1))
}

/// As an administrator.
pub fn run(repair: Repair, going: &mut dyn FnMut(Going)) -> Result<Ending> {
    let mut one = |percent| going(Going { step: 1, steps: 1, percent });
    match repair {
        Repair::Files => files(going),
        Repair::Disk => {
            let windows = system_folder()?;
            let disk = windows.to_string_lossy().chars().take(2).collect::<String>();
            Ok(scanned(follow("chkdsk.exe", &[&disk, "/scan"], &mut one)?))
        }
        Repair::Components => {
            dism(&["/Online", "/Cleanup-Image", "/StartComponentCleanup"], &mut one)
                .map(|()| Ending::Done)
        }
        Repair::Network => network(),
        Repair::Names => crate::network::dns::forget_names().map(|()| Ending::Done),
        Repair::Updates => updates(&crate::games::library::windows_folder()),
        Repair::Store | Repair::Icons => Err(Error::new("Esa reparación no es de Windows.")),
    }
}

fn files(going: &mut dyn FnMut(Going)) -> Result<Ending> {
    // first the store of good files, and then the ones in use are compared with it
    let image = dism(&["/Online", "/Cleanup-Image", "/RestoreHealth"], &mut |percent| {
        going(Going { step: 1, steps: 2, percent });
    });
    let log = crate::games::library::windows_folder().join(r"Logs\CBS\CBS.log");
    let before = std::fs::metadata(&log).map_or(0, |file| file.len());
    let code = follow("sfc.exe", &["/scannow"], &mut |percent| {
        going(Going { step: 2, steps: 2, percent });
    })?;
    // without good files, what the second one says about the first is not the whole truth
    image?;
    if code != 0 {
        return Err(Error {
            message: "Windows no pudo comprobar sus archivos. Reinicia y prueba otra vez.".into(),
            code: Some(code),
        });
    }
    Ok(sfc(&written_since(&log, before)))
}

/// What a log has since it was that long. When it is shorter, Windows began a new one.
fn written_since(log: &Path, before: u64) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = File::open(log)?;
        let from = if file.metadata()?.len() < before { 0 } else { before };
        file.seek(SeekFrom::Start(from))?;
        let mut text = Vec::new();
        file.read_to_end(&mut text)?;
        Ok(text)
    };
    String::from_utf8_lossy(&read().unwrap_or_default()).into_owned()
}

/// SFC only says how it went in the log, in English in every Windows, with its mark in each line.
pub fn sfc(log: &str) -> Ending {
    let own = || log.lines().filter_map(|line| line.split_once("[SR] ").map(|(_, text)| text));
    let begins = |all: &[&str]| own().any(|text| all.iter().any(|one| text.starts_with(one)));
    if begins(&["Cannot repair member file", "Could not reproject corrupted file"]) {
        Ending::Stays
    } else if begins(&["Repairing corrupted file", "Repairing file", "Repaired file"]) {
        Ending::Fixed
    } else {
        Ending::Nothing
    }
}

/// The code of `chkdsk /scan`. What it cannot fix with Windows running, Windows fixes when it starts.
pub fn scanned(code: i32) -> Ending {
    match code {
        0 | 2 => Ending::Nothing,
        1 => Ending::Fixed,
        _ => Ending::Restart,
    }
}

fn dism(arguments: &[&str], going: &mut dyn FnMut(u8)) -> Result<()> {
    const RESTART: i32 = 3010;
    let code = follow("Dism.exe", arguments, going)?;
    let why = match code.cast_unsigned() {
        0 => return Ok(()),
        _ if code == RESTART => return Ok(()),
        0x800F_081F | 0x800F_0906 | 0x800F_0907 | 0x800F_0950 | 0x8024_402C | 0x8007_2EE7 => {
            "Windows no encontró archivos buenos con los que reparar. Comprueba tu Internet y prueba otra vez."
        }
        0x800F_0806 | 0x800F_082F | 0x8007_0BC2 => {
            "Windows tiene cambios a medias. Reinicia y prueba otra vez."
        }
        112 | 0x8007_0070 => "No queda sitio en el disco.",
        _ => "Windows no pudo reparar sus archivos. Reinicia y prueba otra vez.",
    };
    Err(Error { message: why.into(), code: Some(code) })
}

fn network() -> Result<Ending> {
    let mut silent = |_| {};
    let sockets = follow("netsh.exe", &["winsock", "reset"], &mut silent)?;
    // it answers 1 when one of its keys is only for the system, and the rest is done
    let addresses = follow("netsh.exe", &["int", "ip", "reset"], &mut silent)?;
    let _ = crate::network::dns::forget_names();
    if sockets != 0 || !matches!(addresses, 0 | 1) {
        let code = Some(if sockets == 0 { addresses } else { sockets });
        return Err(Error { message: "Windows no pudo restablecer la red.".into(), code });
    }
    Ok(Ending::Restart)
}

/// Windows makes the folders again when it looks for updates.
fn updates(windows: &Path) -> Result<Ending> {
    let services = ["wuauserv", "bits", "cryptsvc", "msiserver"];
    let running: Vec<&str> = services.into_iter().filter(|name| is_service_running(name)).collect();
    let folders = [windows.join("SoftwareDistribution"), windows.join(r"System32\catroot2")];
    let all_aside = set_all_aside(&folders, &mut || {
        for name in services {
            let _ = stop_service(name);
        }
    });
    for name in running {
        let _ = start_service(name);
    }
    if !all_aside {
        return Err(Error::new(
            "Windows estaba usando esas carpetas. Reinicia y, antes de abrir nada, prueba otra vez.",
        ));
    }
    Ok(Ending::Done)
}

/// Windows starts those services again whenever a program needs them, so once is not always enough. The folders that are
/// done are not touched again: by then there can be a new one in their place.
pub fn set_all_aside(folders: &[PathBuf], stop: &mut dyn FnMut()) -> bool {
    const TIMES: u32 = 8;
    let mut left: Vec<&PathBuf> = folders.iter().collect();
    for time in 0..TIMES {
        if time > 0 {
            std::thread::sleep(Duration::from_millis(500));
        }
        stop();
        left.retain(|folder| set_aside(folder).is_err());
        if left.is_empty() {
            return true;
        }
    }
    false
}

/// Gives it the name `.old`. The one of the last time goes only when the new one is safe.
pub fn set_aside(folder: &Path) -> std::io::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    let named = |end: &str| {
        let mut name = folder.as_os_str().to_owned();
        name.push(end);
        PathBuf::from(name)
    };
    let (new, old) = (named(".new-old"), named(".old"));
    std::fs::rename(folder, &new)?;
    // the standard library does not go into the links
    if old.exists() && std::fs::remove_dir_all(&old).is_err() {
        // one more folder is better than half of one
        return std::fs::rename(
            &new,
            named(&format!(".old-{}", crate::time::now().replace(':', ""))),
        );
    }
    std::fs::rename(&new, &old)
}
