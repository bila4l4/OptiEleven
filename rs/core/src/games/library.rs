//! The games of this PC: the ones of Steam, Epic and GOG, and the ones that the person added. Their files can be changed by
//! any program of the person, so a path that comes in them counts only if it is a full one of a disk of this PC.

use std::collections::HashSet;
use std::io::Result;
use std::path::{Component, Path, PathBuf, Prefix};

use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::steam::name as one_line;
use crate::real::subkeys;
use crate::system::System;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    Steam,
    Epic,
    Gog,
    /// Added by the person.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    /// It is the same every time that it is found.
    pub id: String,
    pub name: String,
    pub store: Store,
    /// Its number in Steam.
    pub steam: Option<u32>,
    pub folder: Option<PathBuf>,
    /// `None`: not known without looking inside its folder. `main_exe` does.
    pub exe: Option<PathBuf>,
    /// The pictures that Steam keeps on the disk.
    pub cover: Option<PathBuf>,
    pub wide: Option<PathBuf>,
    pub by_hand: bool,
    /// The last time, in seconds since 1970. 0: never, or its store does not say.
    pub played: u64,
}

#[derive(Clone, Debug)]
pub struct Installed {
    pub name: String,
    pub exe: PathBuf,
    pub folder: PathBuf,
}

/// As 2.9 writes them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ByHand {
    pub name: String,
    pub exe: String,
}

/// Where to look.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub steam: Option<PathBuf>,
    /// The folder with one `.item` file for each game.
    pub epic: PathBuf,
    pub gog: Vec<Installed>,
    pub by_hand: Vec<ByHand>,
    /// No game is in here.
    pub windows: PathBuf,
}

impl Places {
    pub fn of_this_pc(sys: &dyn System, by_hand: Vec<ByHand>) -> Self {
        let text = |path: &str, name: &str| {
            let value = sys.reg(path, name).ok()?.value;
            value.as_str().filter(|text| !text.is_empty()).map(str::to_string)
        };
        const GOG: &str = r"HKLM:\SOFTWARE\WOW6432Node\GOG.com\Games";
        let gog = subkeys(GOG).into_iter().filter_map(|key| {
            let get = |name| text(&format!(r"{GOG}\{key}"), name);
            let folder = PathBuf::from(get("path")?);
            let exe = get("exe").map(PathBuf::from).or_else(|| Some(folder.join(get("exeFile")?)));
            Some(Installed { name: get("gameName")?, exe: exe.unwrap_or_default(), folder })
        });
        let program_data = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_default();
        Self {
            steam: text(r"HKCU:\Software\Valve\Steam", "SteamPath")
                .map(|path| path.replace('/', r"\").into()),
            epic: program_data.join(r"Epic\EpicGamesLauncher\Data\Manifests"),
            gog: gog.collect(),
            by_hand,
            windows: windows_folder(),
        }
    }
}

pub fn windows_folder() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from)
}

/// The settings of a program are found by the text of its path: with a `/` in it, Windows would not see them.
fn as_windows(path: &Path) -> PathBuf {
    path.to_string_lossy().replace('/', r"\").into()
}

pub fn find(places: &Places) -> Vec<Game> {
    let mut games = Vec::new();
    if let Some(steam) = places.steam.as_deref().filter(|steam| is_local(steam)) {
        of_steam(steam, &mut games);
    }
    of_epic(&places.epic, &mut games);
    for game in &places.gog {
        let folder = Some(game.folder.clone()).filter(|folder| is_local(folder));
        let id = format!("gog:{}", game.folder.to_string_lossy().to_lowercase());
        games.push(Game {
            folder,
            exe: Some(game.exe.clone()),
            ..Game::new(id, &game.name, Store::Gog)
        });
    }
    games.retain(|game| !game.name.is_empty());
    for game in &mut games {
        game.folder = game.folder.take().map(|folder| as_windows(&folder));
        let exe = game.exe.take().map(|exe| as_windows(&exe));
        game.exe = exe.filter(|exe| is_game_exe(exe, &places.windows));
    }
    for added in &places.by_hand {
        let exe = as_windows(Path::new(&added.exe));
        if !is_game_exe(&exe, &places.windows) {
            continue;
        }
        let inside =
            |game: &&mut Game| game.folder.as_ref().is_some_and(|folder| is_inside(&exe, folder));
        if let Some(game) = games.iter_mut().find(inside) {
            game.exe = Some(exe);
            continue;
        }
        let id = format!("exe:{}", added.exe.to_lowercase());
        let folder = exe.parent().map(Into::into);
        let game = Game::new(id, &added.name, Store::Other);
        games.push(Game { folder, exe: Some(exe), by_hand: true, ..game });
    }
    let mut seen = HashSet::new();
    games.retain(|game| seen.insert(game.id.clone()));
    games.sort_by_key(|game| game.name.to_lowercase());
    games
}

impl Game {
    fn new(id: String, name: &str, store: Store) -> Self {
        let name = one_line(name);
        Self {
            id,
            name,
            store,
            steam: None,
            folder: None,
            exe: None,
            cover: None,
            wide: None,
            by_hand: false,
            played: 0,
        }
    }
}

fn of_steam(steam: &Path, games: &mut Vec<Game>) {
    let value = |text: &str, name: &str| {
        let regex = Regex::new(&format!("\"{name}\"\\s+\"([^\"]+)\"")).expect("written here");
        regex.captures_iter(text).map(|found| found[1].replace(r"\\", r"\")).collect::<Vec<_>>()
    };
    let mut libraries = vec![steam.to_path_buf()];
    if let Some(list) = read_text(&steam.join(r"steamapps\libraryfolders.vdf")) {
        libraries.extend(value(&list, "path").into_iter().map(PathBuf::from));
    }
    libraries.retain(|library| is_local(library));
    for library in libraries {
        for file in files(&library.join("steamapps"), "acf") {
            let Some(text) = read_text(&file) else { continue };
            let first = |name| value(&text, name).into_iter().next();
            let (Some(id), Some(name), Some(folder)) =
                (first("appid"), first("name"), first("installdir"))
            else {
                continue;
            };
            let Ok(id) = id.parse::<u32>() else { continue };
            const NOT_GAMES: [&str; 4] =
                ["Steamworks", "Redistributable", "Proton", "Steam Linux Runtime"];
            if NOT_GAMES.iter().any(|other| name.contains(other))
                || folder.contains(['\\', '/', ':'])
                || folder.starts_with("..")
            {
                continue;
            }
            games.push(Game {
                steam: Some(id),
                played: first("LastPlayed").and_then(|time| time.parse().ok()).unwrap_or(0),
                folder: Some(library.join("steamapps/common").join(folder)),
                cover: picture(steam, id, &["library_600x900.jpg", "library_capsule.jpg"]),
                wide: picture(steam, id, &["library_hero.jpg"]),
                ..Game::new(format!("steam:{id}"), &name, Store::Steam)
            });
        }
    }
}

/// Steam has kept them in three ways: `1_name`, `1\name` and `1\something\name`.
fn picture(steam: &Path, id: u32, names: &[&str]) -> Option<PathBuf> {
    let all = steam.join(r"appcache\librarycache");
    let own = all.join(id.to_string());
    let below = std::fs::read_dir(&own).into_iter().flatten().flatten().map(|entry| entry.path());
    let folders: Vec<PathBuf> =
        std::iter::once(own.clone()).chain(below.filter(|path| path.is_dir())).collect();
    let paths = |name: &&str| {
        let mut paths: Vec<PathBuf> = folders.iter().map(|folder| folder.join(name)).collect();
        paths.push(all.join(format!("{id}_{name}")));
        paths
    };
    names.iter().flat_map(paths).find(|path| path.is_file())
}

fn of_epic(folder: &Path, games: &mut Vec<Game>) {
    for file in files(folder, "item") {
        let Some(item) =
            read_text(&file).and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            continue;
        };
        let text =
            |name: &str| item.get(name).and_then(Value::as_str).filter(|text| !text.is_empty());
        let (Some(name), Some(folder)) = (text("DisplayName"), text("InstallLocation")) else {
            continue;
        };
        let app = text("AppName").unwrap_or(name);
        // what is added to a game has its own file
        if text("MainGameAppName").is_some_and(|main| main != app) {
            continue;
        }
        let folder = PathBuf::from(folder);
        if !is_local(&folder) {
            continue;
        }
        let exe = text("LaunchExecutable").map(|exe| folder.join(exe.replace('/', r"\")));
        let game = Game::new(format!("epic:{app}"), name, Store::Epic);
        games.push(Game { folder: Some(folder), exe, ..game });
    }
}

/// The files of a folder with this ending.
fn files(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    all.filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending))).collect()
}

fn read_text(file: &Path) -> Option<String> {
    const MOST: u64 = 4 << 20;
    if std::fs::metadata(file).ok()?.len() > MOST {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
    Some(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').into())
}

/// A full path of a disk of this PC, without `..`.
fn is_local(path: &Path) -> bool {
    let mut parts = path.components();
    let disk = matches!(parts.next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)));
    disk && path.has_root() && !parts.any(|part| part == Component::ParentDir)
}

fn is_inside(path: &Path, folder: &Path) -> bool {
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    lower(path).starts_with(lower(folder))
}

pub fn is_game_exe(path: &Path, windows: &Path) -> bool {
    is_local(path)
        && path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("exe"))
        && !is_inside(path, windows)
        && path.is_file()
}

/// The biggest program of its folder that is not an installer, a crash reporter or the like.
pub fn main_exe(folder: &Path, windows: &Path) -> Option<PathBuf> {
    const DEEPEST: usize = 3;
    const OTHERS: [&str; 26] = [
        "unins",
        "crash",
        "setup",
        "redist",
        "dxsetup",
        "vcredist",
        "vc_redist",
        "easyanticheat",
        "eac_",
        "beservice",
        "battleye",
        "report",
        "helper",
        "uploader",
        "cef",
        "ue4prereq",
        "dotnet",
        "installer",
        "update",
        "touchup",
        "launcherpatcher",
        "7z",
        "python",
        "eaanticheat",
        "benchmark",
        "subprocess",
    ];
    let mut best: Option<(u64, PathBuf)> = None;
    let mut waiting = vec![(folder.to_path_buf(), 0)];
    while let Some((folder, deep)) = waiting.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            if kind.is_dir() && deep < DEEPEST {
                waiting.push((path, deep + 1));
            } else if kind.is_file() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                let Some(name) = name.strip_suffix(".exe") else { continue };
                let size = entry.metadata().map_or(0, |data| data.len());
                let bigger = best.as_ref().is_none_or(|(most, _)| size > *most);
                if bigger && !OTHERS.iter().any(|other| name.contains(other)) {
                    best = Some((size, path));
                }
            }
        }
    }
    best.map(|(_, path)| path).filter(|path| is_game_exe(path, windows))
}

/// `None`: there is a list, but it cannot be read, so nobody should write over it.
pub fn read_by_hand(file: &Path) -> Option<Vec<ByHand>> {
    if !file.exists() {
        return Some(Vec::new());
    }
    let list = match serde_json::from_str(&read_text(file)?).ok()? {
        Value::Array(list) => list,
        one => vec![one],
    };
    Some(list.into_iter().filter_map(|entry| serde_json::from_value(entry).ok()).collect())
}

pub fn save_by_hand(file: &Path, games: &[ByHand]) -> Result<()> {
    write_whole(file, &serde_json::to_vec_pretty(games)?)
}

/// Whole or nothing: a power cut must not leave half a file.
pub fn write_whole(file: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut new = file.as_os_str().to_owned();
    new.push(".new");
    std::fs::write(&new, bytes)?;
    std::fs::rename(new, file)
}
