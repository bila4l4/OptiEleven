//! Where everything is, and the folder of the history and the preferences.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_ProgramData, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::GUID;

use crate::secure::{is_link, is_own, is_trusted, not_ours, protect, set_aside_if_not_ours};
use crate::system::{Error, Result, why};

pub struct Folders {
    /// The undo copies. Only administrators write, and only in the way of `secure`.
    pub secure: PathBuf,
    /// The log and the history. Only administrators write, and everyone reads.
    pub data: PathBuf,
    /// The preferences of this person.
    pub user: PathBuf,
}

impl Folders {
    /// Asked to Windows: the variables of the environment can be changed by the person.
    pub fn of_this_pc() -> Result<Self> {
        let shared = known(&FOLDERID_ProgramData)?;
        Ok(Self {
            secure: shared.join("OptiEleven.secure"),
            data: shared.join("OptiEleven"),
            user: known(&FOLDERID_LocalAppData)?.join("OptiEleven").join("data"),
        })
    }

    /// Where versions up to 2.3 kept the undo copies.
    pub fn old_secure(&self) -> PathBuf {
        self.data.join("secure")
    }
}

pub(crate) fn known(id: &GUID) -> Result<PathBuf> {
    // SAFETY: Windows gives a text that has to be freed, also when it fails.
    unsafe {
        let text = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)
            .map_err(|e| Error { message: why(&e), code: Some(e.code().0) })?;
        let path = text.to_string();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        path.map(PathBuf::from).map_err(|e| Error::new(e.to_string()))
    }
}

pub struct DataFolder {
    /// What the person should know about the folder.
    pub note: Option<String>,
    /// Why undo copies of an old version that were in it are not used.
    pub old: Option<String>,
}

const OLD_COPIES: &str = "oldsecure.txt";

/// Opens the folder of the history and the preferences, or makes it. Needs an administrator, and `open_secure_from` before,
/// which takes the old undo copies out of it.
///
/// If another account could change it, it is set aside and what the person had there goes on. That is read as text that
/// anyone may have written: no file is copied, no link is followed, and only what looks like ours is written again.
pub fn open_data(path: &Path) -> Result<DataFolder> {
    let secure = path.join("secure");
    let left = !is_link(path) && has_something(&secure);
    let mut ours = left && is_own(path)? && is_trusted(&secure);
    let from = set_aside_if_not_ours(path)?;
    protect(path)?;
    let mut note = None;
    if let Some(from) = &from {
        if left {
            // where the version that made them looks for them. If they can't be trusted, a note keeps undo from using the
            // defaults of Windows instead
            ours = ours && std::fs::rename(from.join("secure"), &secure).is_ok();
            if !ours {
                let place = from.join("secure");
                write(&path.join(OLD_COPIES), &place.to_string_lossy())?;
            }
        }
        bring_back(from, path);
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        note = Some(format!(
            "La carpeta de datos la podía cambiar otra cuenta. Se ha apartado como {name} y se ha creado una nueva con tus preferencias y tu historial."
        ));
    }
    Ok(DataFolder { note, old: old_copies(path) })
}

fn old_copies(path: &Path) -> Option<String> {
    let file = path.join(OLD_COPIES);
    if !is_trusted(&file) {
        return None;
    }
    let place = PathBuf::from(std::fs::read_to_string(file).ok()?);
    has_something(&place).then(|| not_ours(&place))
}

fn has_something(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some())
}

fn write(file: &Path, text: &str) -> Result<()> {
    std::fs::write(file, text).map_err(|e| Error { message: e.to_string(), code: e.raw_os_error() })
}

/// One that fails does not stop the rest: they are preferences.
fn bring_back(from: &Path, to: &Path) {
    const FILES: [&str; 7] = [
        "lang.txt",
        "theme.txt",
        "window.txt",
        "pro.txt",
        "warning.ok",
        "history.jsonl",
        "games.json",
    ];
    if is_link(from) {
        return;
    }
    for name in FILES {
        let (file, new) = (from.join(name), to.join(name));
        // the exe files of the list of games are opened by the panel: only if an administrator wrote it
        if is_link(&file) || (name == "games.json" && !is_trusted(&file)) {
            continue;
        }
        let Ok(about) = std::fs::metadata(&file) else { continue };
        if !about.is_file() || about.len() > 50 * 1024 * 1024 {
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        let Some(text) = clean(name, text.trim_start_matches('\u{feff}').trim()) else { continue };
        if std::fs::write(&new, text).is_ok()
            && let Ok(time) = about.modified()
        {
            // the panel uses the newest of the two places where a preference can be
            let _ = std::fs::File::options()
                .write(true)
                .open(&new)
                .and_then(|file| file.set_modified(time));
        }
    }
}

/// The text of a file, if it looks like ours.
fn clean(name: &str, text: &str) -> Option<String> {
    let letters = |t: &str| t.bytes().all(|b| b.is_ascii_alphabetic());
    let good = match name {
        "lang.txt" => {
            let (language, country) = text.split_once('-').unwrap_or((text, "xx"));
            language.len() == 2 && country.len() == 2 && letters(language) && letters(country)
        }
        "theme.txt" => {
            let theme = text.strip_suffix(" chosen").unwrap_or(text);
            (1..=20).contains(&theme.len()) && letters(theme)
        }
        "window.txt" => {
            let mut parts = text.split(' ');
            let state = parts.next();
            let numbers: Vec<_> = parts.map(str::parse::<i32>).collect();
            matches!(state, Some("Maximized" | "Normal"))
                && numbers.len() == 4
                && numbers.iter().all(|n| n.as_ref().is_ok_and(|n| n.abs() < 100_000))
        }
        "pro.txt" => matches!(text, "on" | "off"),
        "warning.ok" => {
            let of_ours = |c: char| c.is_alphanumeric() || "_:.-".contains(c);
            (1..=40).contains(&text.chars().count()) && text.chars().all(of_ours)
        }
        "history.jsonl" => return clean_history(text),
        "games.json" => return clean_games(text),
        _ => false,
    };
    good.then(|| text.into())
}

fn clean_history(text: &str) -> Option<String> {
    let ours = |line: &&str| {
        serde_json::from_str::<Value>(line).is_ok_and(|entry| {
            ["time", "source", "action"].iter().all(|key| entry[key].is_string())
        })
    };
    let lines: String = text.lines().filter(ours).flat_map(|line| [line, "\r\n"]).collect();
    (!lines.is_empty()).then_some(lines)
}

fn clean_games(text: &str) -> Option<String> {
    let games: Vec<Value> = match serde_json::from_str(text).ok()? {
        Value::Array(games) => games,
        one => vec![one],
    };
    let games: Vec<Value> =
        games.iter().map(|game| json!({ "Name": game["Name"], "Exe": game["Exe"] })).collect();
    serde_json::to_string(&games).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_looks_like_ours() {
        for (name, good) in [
            ("lang.txt", "es"),
            ("lang.txt", "pt-BR"),
            ("theme.txt", "Dark"),
            ("theme.txt", "Light chosen"),
            ("window.txt", "Normal -8 0 1200 800"),
            ("pro.txt", "on"),
            ("warning.ok", "2.9.0"),
        ] {
            assert_eq!(clean(name, good).as_deref(), Some(good), "{name}");
        }
        for (name, bad) in [
            ("lang.txt", r"..\x"),
            ("lang.txt", ""),
            ("theme.txt", "Dark; x"),
            ("window.txt", "Normal 1 2 3"),
            ("window.txt", "Normal 1 2 3 9999999"),
            ("pro.txt", "yes"),
            ("warning.ok", "a b"),
            ("other.txt", "on"),
        ] {
            assert_eq!(clean(name, bad), None, "{name}: {bad}");
        }
    }

    #[test]
    fn the_history_loses_only_the_lines_that_are_not_ours() {
        let ours = r#"{"time":"t","source":"tweak","action":"apply","id":"a"}"#;
        let text = format!("{ours}\n{{\"time\":1}}\nhola\n{ours}");
        assert_eq!(clean("history.jsonl", &text).unwrap(), format!("{ours}\r\n{ours}\r\n"));
        assert_eq!(clean("history.jsonl", "hola"), None);
    }

    #[test]
    fn the_games_keep_only_what_the_panel_uses() {
        let text = clean("games.json", r#"{"Name":"A","Exe":"C:\\a.exe","Args":"/x"}"#).unwrap();
        assert_eq!(text, r#"[{"Name":"A","Exe":"C:\\a.exe"}]"#);
    }

    #[test]
    fn it_keeps_the_dates_and_leaves_the_rest() {
        let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(from.path().join("lang.txt"), "\u{feff}fr\r\n").unwrap();
        std::fs::write(from.path().join("x.exe"), "x").unwrap();
        let date =
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let file = std::fs::File::options().write(true).open(from.path().join("lang.txt")).unwrap();
        file.set_modified(date).unwrap();
        drop(file);
        bring_back(from.path(), to.path());
        let new = to.path().join("lang.txt");
        assert_eq!(std::fs::read_to_string(&new).unwrap(), "fr");
        assert_eq!(std::fs::metadata(&new).unwrap().modified().unwrap(), date);
        assert_eq!(std::fs::read_dir(to.path()).unwrap().count(), 1);
    }
}
