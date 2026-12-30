//! A minute of PresentMon. Windows only lets an administrator listen to what the others draw.

use std::fs::{File, OpenOptions};
use std::io::BufReader;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

use super::{Drawn, read};
use crate::files::read::fingerprint;
use crate::system::{Error, Result};

/// It comes with OptiEleven, beside its programs.
pub const PROGRAM: &str = "PresentMon-2.6.1-x64.exe";
const FINGERPRINT: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
/// The name of the session of Windows, to be able to close it.
const NAME: &str = "OptiEleven";

/// The time to go back to the game, and the time that is measured. In seconds.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub wait: u32,
    pub record: u32,
}

pub const PLAN: Plan = Plan { wait: 10, record: 60 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Wait,
    Record,
}

pub(super) fn could_not() -> Error {
    Error::new("PresentMon no pudo medir. Cierra otros programas que midan FPS y prueba otra vez.")
}

/// While it is open here, nobody can write, move or delete it: what runs is what was looked at.
pub(super) fn hold(program: &Path) -> Result<File> {
    let held = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(program).map_err(
        |_| Error::new("Falta PresentMon, el programa que mide. Instala OptiEleven otra vez."),
    )?;
    let seen = fingerprint(program, &|| false).map_err(|_| could_not())?;
    if seen.sha256 != FINGERPRINT {
        return Err(Error::new("El PresentMon que hay no es el de Intel, y no se ha usado."));
    }
    Ok(held)
}

/// Empty: it was stopped, or nothing was drawn. `left`: the stage and its seconds to go, each time that they change.
pub fn record(
    program: &Path,
    csv: &Path,
    plan: Plan,
    stop: &AtomicBool,
    left: &mut dyn FnMut(Stage, u32),
) -> Result<Vec<Drawn>> {
    let _held = hold(program)?;
    let _ = std::fs::remove_file(csv);
    let file = csv.to_string_lossy();
    let seconds = [plan.wait.to_string(), plan.record.to_string()];
    let mut child = run(
        program,
        &[
            "--output_file",
            &file,
            "--v1_metrics",
            "--no_track_input",
            "--no_console_stats",
            "--session_name",
            NAME,
            "--stop_existing_session",
            "--delay",
            &seconds[0],
            "--timed",
            &seconds[1],
            "--terminate_after_timed",
        ],
        Stdio::null(),
    )
    .map_err(|_| could_not())?;
    let ended = wait(&mut child, plan, stop, left);
    if ended.is_none() {
        // killed, it would leave its session open in Windows: it is asked to close it
        if let Ok(mut other) =
            run(program, &["--session_name", NAME, "--terminate_existing_session"], Stdio::null())
        {
            until(&mut other, Duration::from_secs(10));
        }
        until(&mut child, Duration::from_secs(5));
    }
    let drawn = match ended {
        Some(true) if csv.exists() => {
            File::open(csv).and_then(|file| read(BufReader::new(file))).map_err(|_| could_not())
        }
        // it only writes the file when something draws
        Some(true) => Ok(Vec::new()),
        None if stop.load(Relaxed) => Ok(Vec::new()),
        _ => Err(could_not()),
    };
    let _ = std::fs::remove_file(csv);
    drawn
}

pub(super) fn run(program: &Path, arguments: &[&str], out: Stdio) -> std::io::Result<Child> {
    let mut command = Command::new(program);
    command.args(arguments).creation_flags(CREATE_NO_WINDOW.0);
    command.stdin(Stdio::null()).stdout(out).stderr(Stdio::null()).spawn()
}

/// If it went well. `None`: it was stopped, or it does not end.
fn wait(
    child: &mut Child,
    plan: Plan,
    stop: &AtomicBool,
    left: &mut dyn FnMut(Stage, u32),
) -> Option<bool> {
    const MORE: u32 = 45;
    let start = Instant::now();
    let end = plan.wait + plan.record;
    let mut last = None;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status.success());
        }
        let now = start.elapsed().as_secs() as u32;
        if stop.load(Relaxed) || now > end + MORE {
            return None;
        }
        let stage = match now {
            now if now < plan.wait => (Stage::Wait, plan.wait - now),
            now => (Stage::Record, end.saturating_sub(now)),
        };
        if last != Some(stage) {
            last = Some(stage);
            left(stage.0, stage.1);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// It ends by itself in that time, or it is ended.
pub(super) fn until(child: &mut Child, limit: Duration) {
    let start = Instant::now();
    while start.elapsed() < limit {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}
