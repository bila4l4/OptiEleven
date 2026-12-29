//! The command that takes a program away, and the one that does it without its window.
//!
//! Only what is known for sure: what the program itself says, Windows Installer, Inno Setup, NSIS, Squirrel, winget and a
//! few with a documented order. An unknown one never gets an invented order: it could ignore it, or do something else.

use std::io::Read;
use std::path::{Path, PathBuf};

use regex_lite::Regex;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_System};

use super::installed::{Program, Root, is_guid};
use crate::check::expand;
use crate::folders::known;

/// A program and what goes after it, as it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub file: String,
    pub arguments: String,
}

impl Line {
    fn new(file: impl Into<String>, arguments: impl Into<String>) -> Self {
        Self { file: file.into(), arguments: arguments.into() }
    }
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).is_ok_and(|regex| regex.is_match(text))
}

fn msi() -> Option<String> {
    Some(known(&FOLDERID_System).ok()?.join("msiexec.exe").to_string_lossy().into_owned())
}

/// `"C:\Program Files\App\un.exe" /S`, also without quotation marks. What is of Windows Installer always takes away.
pub fn split(command: &str) -> Option<Line> {
    let command = expand(command.trim());
    let lower = command.to_ascii_lowercase();
    if let Some(at) = lower.find("msiexec") {
        let guid = command[at..].find('{').map(|start| &command[at + start..]);
        let guid = guid.and_then(|text| text.get(..38)).filter(|guid| is_guid(guid));
        if let Some(guid) = guid {
            return Some(Line::new(msi()?, format!("/x {guid}")));
        }
    }
    if let Some(rest) = command.strip_prefix('"') {
        let (file, arguments) = rest.split_once('"')?;
        return (!file.is_empty()).then(|| Line::new(file, arguments.trim()));
    }
    let end = [".exe", ".com", ".bat", ".cmd"].iter().flat_map(|ending| {
        lower.match_indices(ending).map(|(at, found)| at + found.len()).collect::<Vec<_>>()
    });
    let is_end = |end: &usize| lower[*end..].chars().next().is_none_or(char::is_whitespace);
    let end = end.filter(is_end).min().filter(|end| command.is_char_boundary(*end))?;
    Some(Line::new(&command[..end], command[end..].trim()))
}

/// `read` gives the beginning of a file, or nothing if it is not there. `None`: it can only be done with its window.
pub fn quiet(program: &Program, read: &dyn Fn(&Path) -> Option<Vec<u8>>) -> Option<Line> {
    const MSI: &str = "/qn /norestart";
    let msi = msi()?;
    if program.msi {
        return Some(Line::new(msi, format!("/x {} {MSI}", program.key)));
    }
    let own = split(&program.command);
    if let Some(line) = own.as_ref().filter(|line| line.file == msi) {
        return Some(Line::new(msi, format!("{} {MSI}", line.arguments)));
    }
    // the portable ones of winget: only of the person, because its winget is in a folder that the person can write
    if program.root == Root::Person
        && let Some(code) = program.command.strip_prefix("winget uninstall --product-code ")
        && super::winget::is_id(code.trim())
    {
        let winget = known(&FOLDERID_LocalAppData).ok()?.join(r"Microsoft\WindowsApps\winget.exe");
        let orders = "--silent --disable-interactivity --accept-source-agreements";
        let arguments = format!("uninstall --product-code {} {orders}", code.trim());
        return Some(Line::new(winget.to_string_lossy(), arguments));
    }
    let is_there = |line: &Line| read(Path::new(&line.file)).is_some();
    if let Some(line) = split(&program.quiet) {
        if line.file == msi {
            return Some(Line::new(msi, format!("{} {MSI}", line.arguments)));
        }
        if is_there(&line) {
            let shows_how_it_goes = matches(r"(?i)/SILENT\b", &line.arguments);
            return Some(if shows_how_it_goes && is_of_inno(&line.file) {
                inno(&line)
            } else {
                line
            });
        }
    }
    let line = own.filter(|line| line.file.to_ascii_lowercase().ends_with(".exe"))?;
    let bytes = read(Path::new(&line.file))?;
    let file = line.file.as_str();
    let with = |more: &str| Some(Line::new(file, format!("{} {more}", line.arguments).trim()));
    if matches(r"(?i)\\Update\.exe$", file) && matches(r"(?i)^--uninstall\b", &line.arguments) {
        return with("-s");
    }
    // Chrome, Edge, Brave and the others made with the same
    if matches(r"(?i)\\Application\\[\d.]+\\Installer\\setup\.exe$", file)
        && line.arguments.contains("--uninstall")
    {
        return with("--force-uninstall");
    }
    if program.maker.starts_with("win.rar GmbH") && matches(r"(?i)\\uninstall\.exe$", file) {
        return Some(Line::new(file, "/S"));
    }
    if matches(r"(?i)\\Microsoft Visual Studio\\Installer\\setup\.exe$", file)
        && line.arguments.starts_with("uninstall --installPath")
    {
        return with("--quiet --norestart");
    }
    if matches(r"(?i)\\Docker Desktop Installer\.exe$", file) {
        return Some(Line::new(file, "uninstall --quiet"));
    }
    // what made it writes its name inside
    if has(&bytes, b"Nullsoft.NSIS.exehead") || has(&bytes, b"Nullsoft Install System") {
        return with("/S");
    }
    let wide: Vec<u8> = "Inno Setup".bytes().flat_map(|b| [b, 0]).collect();
    let made_by_inno = has(&bytes, b"Inno Setup") || has(&bytes, &wide);
    (made_by_inno && is_of_inno(file)).then(|| inno(&line))
}

fn is_of_inno(file: &str) -> bool {
    matches(r"(?i)\\unins\d+\.exe$", file)
}

fn inno(line: &Line) -> Line {
    let silent = Regex::new(r"(?i)\s*/(VERY)?SILENT\b").expect("it is well written");
    let rest = silent.replace_all(&line.arguments, "");
    let orders = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART";
    Line::new(line.file.as_str(), format!("{} {orders}", rest.trim()).trim())
}

fn has(bytes: &[u8], wanted: &[u8]) -> bool {
    let first = wanted[0];
    let mut from = 0;
    while let Some(at) = bytes[from..].iter().position(|b| *b == first) {
        let start = from + at;
        if bytes[start..].starts_with(wanted) {
            return true;
        }
        from = start + 1;
    }
    false
}

/// The beginning of a file, where the name of what made it is.
pub fn beginning(path: &Path) -> Option<Vec<u8>> {
    const ENOUGH: u64 = 8 << 20;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(ENOUGH).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The file of a command of a service, of a task or of what opens with Windows.
pub fn file_of(command: &str) -> Option<PathBuf> {
    let command = expand(command.trim());
    let command = command.strip_prefix(r"\??\").unwrap_or(&command);
    let lower = command.to_ascii_lowercase();
    let command = match lower.strip_prefix(r"\systemroot\") {
        Some(rest) => {
            let windows = known(&windows::Win32::UI::Shell::FOLDERID_Windows).ok()?;
            windows.join(rest).to_string_lossy().into_owned()
        }
        None => command.to_string(),
    };
    if let Some(rest) = command.strip_prefix('"') {
        return super::installed::whole(rest.split('"').next()?);
    }
    let lower = command.to_ascii_lowercase();
    let endings = [".exe", ".dll", ".sys", ".com", ".bat", ".cmd", ".ocx"];
    let ends = endings.iter().flat_map(|ending| {
        lower.match_indices(ending).map(|(at, found)| at + found.len()).collect::<Vec<_>>()
    });
    let is_end = |end: &usize| !lower[*end..].starts_with(|c: char| c.is_alphanumeric());
    let end = ends.filter(is_end).min().filter(|end| command.is_char_boundary(*end));
    super::installed::whole(end.map_or(command.as_str(), |end| &command[..end]))
}
