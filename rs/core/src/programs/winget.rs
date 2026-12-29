//! winget, the installer of programs of Windows. Its codes:
//! <https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md>

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Management::Deployment::PackageManager;
use windows::Win32::UI::Shell::FOLDERID_ProgramFiles;
use windows::core::HSTRING;

use crate::folders::known;

const FAMILY: &str = "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe";
/// One that waits for an answer nobody can give would wait forever.
const LONGEST: Duration = Duration::from_mins(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Done,
    Already,
    Reboot,
    /// Its installer does not want an administrator: the window has to do it.
    AsPerson,
    Failed(Why),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    InUse,
    Busy,
    Disk,
    Network,
    NotFound,
    NoInstaller,
    Policy,
    Hash,
    /// This PC has no winget.
    Missing,
    Old,
    Slow,
    Code(i32),
}

impl Why {
    /// For the person. `None`: only the code is known.
    pub fn words(self) -> Option<&'static str> {
        Some(match self {
            Self::InUse => "Está abierto. Ciérralo y prueba otra vez.",
            Self::Busy => "Hay otra instalación en marcha. Espera a que termine.",
            Self::Disk => "No queda espacio en el disco.",
            Self::Network => "Sin conexión, o falló la descarga.",
            Self::NotFound => "winget no lo encuentra.",
            Self::NoInstaller => "No hay versión para este PC.",
            Self::Policy => "Lo bloquea una directiva de tu empresa o centro.",
            Self::Hash => "La descarga no coincide con la publicada, y no se ha instalado.",
            Self::Missing => {
                "Falta winget. Actualiza «Instalador de aplicación» en Microsoft Store."
            }
            Self::Old => {
                "winget es antiguo. Actualiza «Instalador de aplicación» en Microsoft Store."
            }
            Self::Slow => "Tardaba más de 30 minutos y se ha parado.",
            Self::Code(_) => return None,
        })
    }

    /// The text that goes from one program to the other: the words, or the code as Microsoft writes it.
    pub fn text(self) -> String {
        match self {
            Self::Code(code) => format!("0x{code:08X}"),
            _ => self.words().unwrap_or_default().into(),
        }
    }
}

pub fn outcome(code: i32) -> Outcome {
    match code.cast_unsigned() {
        0 => Outcome::Done,
        0x8A15_0061 | 0x8A15_010D | 0x8A15_002B => Outcome::Already,
        0x8A15_0109 | 0x8A15_010B => Outcome::Reboot,
        0x8A15_0056 | 0x8A15_007D => Outcome::AsPerson,
        0x8A15_0101 | 0x8A15_0103 | 0x8A15_0111 => Outcome::Failed(Why::InUse),
        0x8A15_0102 => Outcome::Failed(Why::Busy),
        0x8A15_0105 => Outcome::Failed(Why::Disk),
        0x8A15_0107 | 0x8A15_0008 => Outcome::Failed(Why::Network),
        0x8A15_0014 => Outcome::Failed(Why::NotFound),
        0x8A15_0010 => Outcome::Failed(Why::NoInstaller),
        0x8A15_010F | 0x8A15_003A => Outcome::Failed(Why::Policy),
        0x8A15_0011 => Outcome::Failed(Why::Hash),
        // older than 1.4: it does not know `--disable-interactivity`
        0x8A15_000F => Outcome::Failed(Why::Old),
        _ => Outcome::Failed(Why::Code(code)),
    }
}

/// Letters, digits and a few signs. Nothing else gets to winget: a text that begins with a dash would be an order.
pub fn is_id(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || ".+-_".contains(c))
}

/// In the folder of its package, that only Windows can write. The one of the PATH is in a folder of the person.
fn program() -> Option<PathBuf> {
    let packages = PackageManager::new()
        .and_then(|all| {
            all.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &FAMILY.into())
        })
        .ok()?;
    let folder = packages.into_iter().find_map(|package| package.InstalledPath().ok())?;
    let program = PathBuf::from(folder.to_os_string()).join("winget.exe");
    let safe = known(&FOLDERID_ProgramFiles).ok()?.join("WindowsApps");
    (program.starts_with(safe) && program.is_file()).then_some(program)
}

fn command(arguments: &[&str]) -> Result<Command, Why> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program().ok_or(Why::Missing)?);
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.creation_flags(NO_WINDOW);
    Ok(command)
}

fn run(arguments: &[&str]) -> Result<i32, Why> {
    let mut child = command(arguments)?.spawn().map_err(|_| Why::Missing)?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.code().unwrap_or(-1)),
            Ok(None) if start.elapsed() < LONGEST => {
                std::thread::sleep(Duration::from_millis(200));
            }
            _ => {
                let _ = child.kill();
                return Err(Why::Slow);
            }
        }
    }
}

const NO_QUESTIONS: [&str; 2] = ["--accept-source-agreements", "--disable-interactivity"];

pub fn install(id: &str) -> Outcome {
    change("install", id).map_or_else(Outcome::Failed, outcome)
}

/// The same, with the code as winget gives it: for a program that says it to another one with its own code.
pub fn install_code(id: &str) -> i32 {
    change("install", id).unwrap_or(-1)
}

pub fn upgrade(id: &str) -> Outcome {
    change("upgrade", id).map_or_else(Outcome::Failed, outcome)
}

fn change(verb: &str, id: &str) -> Result<i32, Why> {
    if !is_id(id) {
        return Err(Why::NotFound);
    }
    // only the source of winget: the one of the Store fails where it is blocked
    let mut all = vec![verb, "--id", id, "-e", "--silent", "--source", "winget"];
    all.push("--accept-package-agreements");
    all.extend(NO_QUESTIONS);
    run(&all)
}

/// The ones that this PC has, of the ones that winget knows.
pub fn installed() -> Result<Vec<String>, Why> {
    let file = std::env::temp_dir().join(format!("optieleven-winget-{}.json", std::process::id()));
    let path = file.to_string_lossy();
    let mut all = vec!["export", "-o", &path, "--source", "winget"];
    all.extend(NO_QUESTIONS);
    // it ends with an error when it does not know one of the programs, and the file is good
    let ended = run(&all);
    let text = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    match (text, ended) {
        (Ok(text), _) => Ok(exported(&text)),
        (Err(_), Err(why)) => Err(why),
        (Err(_), _) => Err(Why::Code(-1)),
    }
}

pub fn exported(text: &[u8]) -> Vec<String> {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    let all: serde_json::Value = serde_json::from_slice(text).unwrap_or_default();
    let sources = all["Sources"].as_array().into_iter().flatten();
    let packages = sources.flat_map(|source| source["Packages"].as_array().into_iter().flatten());
    packages.filter_map(|one| one["PackageIdentifier"].as_str().map(str::to_string)).collect()
}

/// A program with a newer version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub id: String,
    pub name: String,
    pub from: String,
    pub to: String,
}

pub fn updates() -> Result<Vec<Update>, Why> {
    let mut all = vec!["upgrade", "--source", "winget"];
    all.extend(NO_QUESTIONS);
    let mut command = command(&all)?;
    let ended = command.stdout(Stdio::piped()).output().map_err(|_| Why::Missing)?;
    let found = table(&String::from_utf8_lossy(&ended.stdout));
    match outcome(ended.status.code().unwrap_or(-1)) {
        Outcome::Failed(why) if found.is_empty() => Err(why),
        _ => Ok(found),
    }
}

/// winget only gives this list as a table for people, in the language of Windows: name, id, version, the new one and, with
/// several sources, the source. A row that does not fit is left out, and with it nothing is done.
pub fn table(text: &str) -> Vec<Update> {
    // it draws how it goes over the same line
    let lines: Vec<Vec<char>> = text
        .lines()
        .map(|line| line.rsplit('\r').next().unwrap_or(line).chars().collect())
        .collect();
    let is_rule = |line: &Vec<char>| line.len() > 20 && line.iter().all(|c| *c == '-');
    let mut found: Vec<Update> = Vec::new();
    let rules: Vec<usize> = (0..lines.len()).filter(|at| is_rule(&lines[*at])).collect();
    for (number, at) in rules.iter().copied().enumerate() {
        // up to the head of the next table
        let end = rules.get(number + 1).map_or(lines.len(), |next| next - 1);
        let Some(head) = at.checked_sub(1).map(|head| &lines[head]) else { continue };
        let starts: Vec<usize> = (0..head.len())
            .filter(|i| head[*i] != ' ' && (*i == 0 || head[i - 1] == ' '))
            .collect();
        if !(4..=5).contains(&starts.len()) {
            continue;
        }
        for line in &lines[at + 1..end.max(at + 1)] {
            // the text that goes after the table does not either
            let fits = starts[1..4].iter().all(|s| line.get(*s).is_some_and(|c| *c != ' '))
                && starts[1..4].iter().all(|s| line[s - 1] == ' ');
            if !fits {
                continue;
            }
            let end = starts.get(4).copied().unwrap_or(line.len()).min(line.len());
            let part = |from: usize, to: usize| {
                line[from..to].iter().collect::<String>().trim().to_string()
            };
            let [name, id, from, to] = [
                part(0, starts[1]),
                part(starts[1], starts[2]),
                part(starts[2], starts[3]),
                part(starts[3], end),
            ];
            if is_id(&id) && !to.is_empty() && !found.iter().any(|one| one.id == id) {
                found.push(Update { id, name, from, to });
            }
        }
    }
    found
}
