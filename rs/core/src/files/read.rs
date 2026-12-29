//! What a file of this PC says of itself. It is only read, never changed, moved or opened as a program.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash,
    BCryptFinishHash, BCryptHashData,
};
use windows::core::BSTR;

use super::answer::Defender;
use super::defender;
use crate::wmi;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    Missing,
    /// Another program does not let it be read.
    Busy,
    Denied,
    Folder,
    /// The antivirus of the PC stopped it.
    Virus,
    /// The person chose another file.
    Stopped,
    Other,
}

impl ReadError {
    /// From the number of Windows.
    pub fn of(code: i32) -> Self {
        match code {
            2 | 3 => Self::Missing,
            5 => Self::Denied,
            32 | 33 => Self::Busy,
            225 | 226 => Self::Virus,
            _ => Self::Other,
        }
    }
}

impl From<std::io::Error> for ReadError {
    fn from(error: std::io::Error) -> Self {
        error.raw_os_error().map_or(Self::Other, Self::of)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub sha256: String,
    pub size: u64,
    /// The first bytes, that say what it is.
    pub head: Vec<u8>,
}

pub(crate) struct Hash(BCRYPT_HASH_HANDLE);

impl Hash {
    pub(crate) fn new() -> Option<Self> {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        // SAFETY: Windows writes the handle, and `Drop` closes it.
        let done = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, None, None, 0) };
        done.is_ok().then_some(Self(hash))
    }

    pub(crate) fn add(&mut self, bytes: &[u8]) -> Option<()> {
        // SAFETY: the handle is open.
        unsafe { BCryptHashData(self.0, bytes, 0) }.is_ok().then_some(())
    }

    pub(crate) fn end(self) -> Option<String> {
        let mut sum = [0; 32];
        // SAFETY: the handle is open, and a SHA-256 has 32 bytes.
        let done = unsafe { BCryptFinishHash(self.0, &mut sum, 0) };
        done.is_ok().then(|| sum.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl Drop for Hash {
    fn drop(&mut self) {
        // SAFETY: opened by this type and closed only here.
        let _ = unsafe { BCryptDestroyHash(self.0) };
    }
}

/// `stop` is asked after each block, so that a file of many GB can be left.
pub fn fingerprint(path: &Path, stop: &dyn Fn() -> bool) -> Result<Seen, ReadError> {
    const BLOCK: usize = 1 << 20;
    const HEAD: usize = 512;
    if std::fs::metadata(path)?.is_dir() {
        return Err(ReadError::Folder);
    }
    // others can go on writing, moving or deleting it
    let mut file = File::open(path)?;
    let mut hash = Hash::new().ok_or(ReadError::Other)?;
    let mut block = vec![0; BLOCK];
    let (mut size, mut head) = (0, Vec::new());
    loop {
        if stop() {
            return Err(ReadError::Stopped);
        }
        let read = file.read(&mut block)?;
        if read == 0 {
            break;
        }
        let bytes = &block[..read];
        head.extend(bytes.iter().take(HEAD - head.len()));
        size += read as u64;
        hash.add(bytes).ok_or(ReadError::Other)?;
    }
    Ok(Seen { sha256: hash.end().ok_or(ReadError::Other)?, size, head })
}

// ---------- where it comes from

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    /// 0 is this PC, 1 the local network, 2 trusted, 3 the Internet and 4 the pages that Windows does not trust.
    pub zone: u8,
    pub host: Option<String>,
}

impl Origin {
    pub fn is_internet(&self) -> bool {
        self.zone >= 3
    }
}

/// The mark that browsers leave beside a download. `None`: there is none, or the disk cannot keep it.
pub fn origin(path: &Path) -> Option<Origin> {
    const MOST: u64 = 64 << 10;
    let mut mark = path.as_os_str().to_os_string();
    mark.push(":Zone.Identifier");
    let mut bytes = Vec::new();
    File::open(mark).ok()?.take(MOST).read_to_end(&mut bytes).ok()?;
    read_mark(&String::from_utf8_lossy(&bytes))
}

pub fn read_mark(text: &str) -> Option<Origin> {
    let value = |name: &str| {
        text.lines().find_map(|line| {
            let (found, value) = line.split_once('=')?;
            found.trim().eq_ignore_ascii_case(name).then(|| value.trim())
        })
    };
    let zone = value("ZoneId")?.parse().ok()?;
    let host = ["HostUrl", "ReferrerUrl"].into_iter().find_map(|name| host(value(name)?));
    Some(Origin { zone, host })
}

/// Only the name of the computer: the rest of an address can be private.
fn host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let place = rest.split(['/', '?', '#']).next()?;
    let place = place.rsplit('@').next()?;
    let name = place.split(':').next()?;
    let right = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    (!name.is_empty() && name.len() <= 253 && name.chars().all(right))
        .then(|| name.to_ascii_lowercase())
}

// ---------- Microsoft Defender

/// It only looks: `-DisableRemediation` leaves the file where it is. It needs no administrator.
pub fn scan(path: &Path, stop: &dyn Fn() -> bool) -> Defender {
    if !is_active() {
        return Defender::Off;
    }
    let Some(program) = program() else { return Defender::Failed };
    // the path is an argument of its own, never part of a command
    let what = [
        "-ScanType".as_ref(),
        "3".as_ref(),
        "-File".as_ref(),
        path.as_os_str(),
        "-DisableRemediation".as_ref(),
    ];
    let (code, output) = run(&program, &what, Duration::from_secs(10 * 60), stop);
    defender::read(code, &output)
}

/// The places where a virus usually is, as the button of Windows Security does. What it finds, Defender puts away by itself.
pub fn quick_scan(stop: &dyn Fn() -> bool) -> Defender {
    if !is_active() {
        return Defender::Off;
    }
    let Some(program) = program() else { return Defender::Failed };
    let what = ["-ScanType".as_ref(), "1".as_ref()];
    let (code, output) = run(&program, &what, Duration::from_secs(60 * 60), stop);
    defender::read(code, &output)
}

fn is_active() -> bool {
    let place = r"ROOT\Microsoft\Windows\Defender";
    let names = ["AntivirusEnabled", "AMRunningMode"];
    wmi::read(place, "MSFT_MpComputerStatus", names).is_ok_and(|[enabled, mode]| {
        let mode = BSTR::try_from(&mode).unwrap_or_default();
        let mode = String::from_utf16_lossy(&mode);
        defender::is_active(bool::try_from(&enabled).unwrap_or(false), &mode)
    })
}

/// The one of Defender for commands.
pub(crate) fn program() -> Option<PathBuf> {
    const NAME: &str = "MpCmdRun.exe";
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let first = folder("ProgramFiles")?.join("Windows Defender").join(NAME);
    if first.is_file() {
        return Some(first);
    }
    // the newer versions live in a folder with their number, that only administrators can write
    let all = folder("ProgramData")?.join(r"Microsoft\Windows Defender\Platform");
    let number = |path: &PathBuf| -> Vec<u32> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        name.split(['.', '-']).filter_map(|part| part.parse().ok()).collect()
    };
    let folders = std::fs::read_dir(all).ok()?.flatten().map(|entry| entry.path());
    let newest = folders.filter(|path| path.join(NAME).is_file()).max_by_key(number)?;
    Some(newest.join(NAME))
}

fn run(
    program: &Path,
    what: &[&OsStr],
    most: Duration,
    stop: &dyn Fn() -> bool,
) -> (Option<i32>, String) {
    const NO_WINDOW: u32 = 0x0800_0000;
    const EACH: Duration = Duration::from_millis(30);
    let started = Command::new(program)
        .arg("-Scan")
        .args(what)
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = started else { return (None, String::new()) };
    // read at the same time: a long list of threats would fill the pipe, and it would never end
    let reader = child.stdout.take().map(|mut output| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = output.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).to_string()
        })
    });
    let start = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) if !stop() && start.elapsed() < most => std::thread::sleep(EACH),
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    (code, reader.and_then(|reader| reader.join().ok()).unwrap_or_default())
}
