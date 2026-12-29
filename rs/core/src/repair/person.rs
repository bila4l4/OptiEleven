//! The repairs of what is of each account. They run as the person, in the window.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::FOLDERID_LocalAppData;
use windows::Win32::UI::WindowsAndMessaging::GetShellWindow;

use super::{Ending, Repair};
use crate::folders::known;
use crate::real::{run_program, system_folder};
use crate::system::{Error, Result};

pub fn run(repair: Repair) -> Result<Ending> {
    match repair {
        Repair::Store => {
            run_program(&system_folder()?.join("wsreset.exe"), &[])?;
            Ok(Ending::Done)
        }
        Repair::Icons => icons(),
        _ => Err(Error::new("Esa reparación necesita un administrador.")),
    }
}

fn icons() -> Result<Ending> {
    let local = known(&FOLDERID_LocalAppData)
        .map_err(|_| Error::new("No se encuentra tu carpeta de datos."))?;
    let files = pictures(&local);
    close_explorer();
    let stay = files.iter().filter(|file| std::fs::remove_file(file).is_err() && file.exists());
    let stay = stay.count();
    wait_for_explorer();
    if stay > 0 && stay == files.len() {
        return Err(Error::new(
            "Otro programa está usando los iconos. Ciérralo y prueba otra vez.",
        ));
    }
    Ok(Ending::Done)
}

/// The files where Windows keeps the icons of this account.
pub fn pictures(local: &Path) -> Vec<PathBuf> {
    let mut files = vec![local.join("IconCache.db")];
    let folder = local.join(r"Microsoft\Windows\Explorer");
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().to_lowercase();
        if name.starts_with("iconcache_") && name.ends_with(".db") {
            files.push(file.path());
        }
    }
    files.retain(|file| file.is_file());
    files
}

/// The ones of this session. Windows opens it again because it did not end by itself.
fn close_explorer() {
    const WAIT_MS: u32 = 5_000;
    let session = |id: u32| {
        let mut session = 0;
        // SAFETY: the place for the number lives through the call.
        unsafe { ProcessIdToSessionId(id, &mut session) }.ok().map(|()| session)
    };
    let own = session(std::process::id());
    for one in crate::processes::all() {
        if !one.name.eq_ignore_ascii_case("explorer.exe") || session(one.id) != own {
            continue;
        }
        // SAFETY: the handle is closed once.
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, one.id)
            {
                let _ = TerminateProcess(process, 1);
                WaitForSingleObject(process, WAIT_MS);
                let _ = CloseHandle(process);
            }
        }
    }
}

fn wait_for_explorer() {
    const LONGEST: Duration = Duration::from_secs(10);
    let start = Instant::now();
    // SAFETY: no arguments.
    while unsafe { GetShellWindow() }.is_invalid() {
        if start.elapsed() > LONGEST {
            let explorer = crate::games::library::windows_folder().join("explorer.exe");
            let _ = std::process::Command::new(explorer).spawn();
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}
