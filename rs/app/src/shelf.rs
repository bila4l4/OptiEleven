//! The two threads of the games: `Shelf` reads and changes this PC, and `Asker` asks the store of Steam and the
//! list of covers of GOG, one question at a time. They are two so that a slow network never holds a switch.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use optieleven_core::games::answer::Pc;
use optieleven_core::games::library::{self, ByHand, Places};
use optieleven_core::games::settings::{self, Setting};
use optieleven_core::games::steam::{self, Details};
use optieleven_core::games::{covers, known, pc};
use optieleven_core::history::{Entry, History};
use optieleven_core::system::System;
use optieleven_core::time;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::games::{Ask, Finding, GameMessage, GameOrder, Who, plain, setting_id};
use crate::net::NetError;
use crate::picture::{Picture, thumbnail};
use crate::state::Message;
use crate::worker::Say;

pub type Get = Box<dyn FnMut(&str, usize) -> Result<Vec<u8>, NetError>>;

// ---------- this PC

/// Where the games of the stores are, with the ones added by hand.
pub type FindPlaces = dyn Fn(&dyn System, Vec<ByHand>) -> Places;

pub struct Shelf {
    pub sys: Box<dyn System>,
    /// The parts of this PC, and the free space of its emptiest disk.
    pub pc: Box<dyn Fn() -> (Pc, Option<u64>)>,
    pub places: Box<FindPlaces>,
    /// Asks the person for a program.
    pub pick: Box<dyn Fn() -> Option<PathBuf>>,
    /// Opens a page in the browser of the person.
    pub browse: Box<dyn Fn(&str)>,
    /// The folder of this person. `None`: Windows does not say where it is.
    pub user: Option<PathBuf>,
    /// Where 2.9 keeps its list and its undo copies. Only read.
    pub secure: Option<PathBuf>,
}

impl Shelf {
    pub fn answer(&mut self, order: GameOrder, say: &dyn Fn(GameMessage)) {
        match order {
            GameOrder::Find => say(self.find()),
            GameOrder::Look(game) => {
                let windows = library::windows_folder();
                let exe =
                    game.exe.clone().or_else(|| library::main_exe(game.folder.as_ref()?, &windows));
                let now =
                    exe.as_ref().map(|exe| settings::read(&*self.sys, exe)).unwrap_or_default();
                say(GameMessage::Looked { id: game.id, exe, now });
            }
            GameOrder::Set { exe, setting, on } => say(self.set(&exe, setting, on)),
            GameOrder::Pick => {
                let Some(exe) = (self.pick)() else { return };
                match self.add(&exe) {
                    Ok(()) => {
                        let found = self.find();
                        let id = match &found {
                            GameMessage::Found(found) => found
                                .games
                                .iter()
                                .find(|game| game.exe.as_ref() == Some(&exe))
                                .map(|game| game.id.clone()),
                            _ => None,
                        };
                        say(found);
                        say(GameMessage::Added(Ok(id.unwrap_or_default())));
                    }
                    Err(why) => say(GameMessage::Added(Err(why.into()))),
                }
            }
            GameOrder::Forget(exe) => {
                let mut games = self.by_hand().unwrap_or_default();
                games.retain(|game| !game.exe.eq_ignore_ascii_case(&exe.to_string_lossy()));
                // if it cannot be written, it is still in the list that is read now
                let _ = self.keep(&games);
                say(self.find());
            }
            GameOrder::Browse(url) => (self.browse)(&url),
            // the other thread
            GameOrder::Ask(_) => {}
        }
    }

    fn find(&mut self) -> GameMessage {
        let (pc, free) = (self.pc)();
        let places = (self.places)(&*self.sys, self.by_hand().unwrap_or_default());
        GameMessage::Found(Box::new(Finding { pc, free, games: library::find(&places) }))
    }

    fn list(&self) -> Option<PathBuf> {
        Some(self.user.as_ref()?.join("games.json"))
    }

    /// `None`: there is a list, but it cannot be read.
    fn by_hand(&self) -> Option<Vec<ByHand>> {
        let new = self.list().filter(|file| file.exists());
        let old = || Some(self.secure.as_ref()?.join("games.json"));
        new.or_else(old).map_or_else(|| Some(Vec::new()), |file| library::read_by_hand(&file))
    }

    fn keep(&self, games: &[ByHand]) -> Result<(), &'static str> {
        const WHY: &str = "No se pudo guardar la lista de juegos.";
        library::save_by_hand(&self.list().ok_or(WHY)?, games).map_err(|_| WHY)
    }

    fn add(&mut self, exe: &Path) -> Result<(), &'static str> {
        if !library::is_game_exe(exe, &library::windows_folder()) {
            return Err("Ese programa no se puede añadir. Elige el .exe de un juego de este PC.");
        }
        let mut games = self.by_hand().ok_or("No se pudo leer la lista de juegos.")?;
        let text = exe.to_string_lossy().to_string();
        if games.iter().any(|game| game.exe.eq_ignore_ascii_case(&text)) {
            return Ok(());
        }
        let name = exe.file_stem().unwrap_or_default().to_string_lossy().to_string();
        games.push(ByHand { name, exe: text });
        self.keep(&games)
    }

    fn set(&mut self, exe: &Path, setting: Setting, on: bool) -> GameMessage {
        let id = setting_id(setting, exe);
        let before = self.before(exe);
        let result = settings::set(&mut *self.sys, exe, setting, on, before.as_deref());
        if let Ok(Some(had)) = &result
            && let Some(user) = &self.user
        {
            // without the copy, turning it off only takes it away: that is how Windows has it by default
            let mut all = self.kept();
            all.insert(exe.to_string_lossy().to_lowercase(), had.clone());
            let _ = serde_json::to_vec_pretty(&all)
                .map(|bytes| library::write_whole(&user.join("games-before.json"), &bytes));
        }
        let error = result.err().map(|error| error.message);
        if let Some(user) = &self.user {
            History::open(&user.join("history.jsonl"), &[]).add(&Entry {
                time: time::now(),
                source: "games".into(),
                action: if on { "apply" } else { "revert" }.into(),
                id: id.clone(),
                text: String::new(),
                ok: error.is_none(),
                error: error.clone(),
                changes: Vec::new(),
                sent: None,
            });
        }
        let now = settings::read(&*self.sys, exe);
        let on = if setting == Setting::Gpu { now.gpu } else { now.screen };
        GameMessage::Set { id, on, error }
    }

    fn kept(&self) -> BTreeMap<String, String> {
        let file = self.user.as_ref().map(|user| user.join("games-before.json"));
        let text = file.and_then(|file| std::fs::read_to_string(file).ok());
        text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    /// The card that the person had chosen in Windows, also as 2.9 kept it.
    fn before(&self, exe: &Path) -> Option<String> {
        let exe = exe.to_string_lossy();
        self.kept().remove(&exe.to_lowercase()).or_else(|| {
            let text = std::fs::read_to_string(self.secure.as_ref()?.join("backup.json")).ok()?;
            let all: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
            let wanted = format!("game-gpu|{exe}");
            let (_, copy) =
                all.as_object()?.iter().find(|(id, _)| id.eq_ignore_ascii_case(&wanted))?;
            Some(copy.get("Pref")?.as_str()?.to_string())
        })
    }
}

/// What the real window uses: the disk, the registry and the window of Windows that asks for a file.
pub fn this_pc(user: Option<PathBuf>, secure: Option<PathBuf>) -> Shelf {
    Shelf {
        sys: Box::new(optieleven_core::real::RealSystem::new(Box::new(|_, _| {}))),
        pc: Box::new(|| (pc::read(), pc::most_free())),
        places: Box::new(Places::of_this_pc),
        pick: Box::new(crate::this_pc::pick_program),
        browse: Box::new(crate::this_pc::browse),
        user,
        secure,
    }
}

// ---------- the store

/// What is kept of each game, so that it is not asked every day.
#[derive(Serialize, Deserialize)]
struct Kept {
    /// The names of two games could give the same file.
    id: String,
    steam: Option<u32>,
    details: Option<Details>,
}

/// The same, of the pictures that the list of covers has of a game. `None`: it has none.
#[derive(Serialize, Deserialize)]
struct KeptArt {
    id: String,
    art: Option<covers::Art>,
}

/// The picture that is wanted.
struct Wanted {
    size: (u32, u32),
    wide: bool,
    name: String,
    steam: Option<u32>,
    /// The one that a store keeps on the disk.
    file: Option<PathBuf>,
    /// The last thing to try: it was not made to be a cover.
    other: Option<String>,
    net: bool,
}

pub struct Asker {
    get: Get,
    folder: Option<PathBuf>,
    /// Between two questions that nobody is waiting for. Steam closes the door to who asks a lot.
    pace: Duration,
    last: Option<Instant>,
}

const COVER: (u32, u32) = (240, 360);
/// The whole width of the page at the scale of most laptops.
const WIDE: (u32, u32) = (1452, 330);
const MOST_TEXT: usize = 2 << 20;
const MOST_PICTURE: usize = 8 << 20;

impl Asker {
    pub fn new(get: Get, folder: Option<PathBuf>, pace: Duration) -> Self {
        Self { get, folder, pace, last: None }
    }

    pub fn answer(&mut self, ask: Ask) -> GameMessage {
        match ask {
            Ask::About { id, who, hurry } => {
                let (steam, result) = match who {
                    Who::Known(name) => {
                        let game = known::known().into_iter().find(|game| game.id == name);
                        (None, Ok(game.map(|game| game.details())))
                    }
                    who => match self.about(&who, hurry) {
                        Ok(kept) => (kept.steam, Ok(kept.details)),
                        Err(error) => (None, Err(error)),
                    },
                };
                GameMessage::About { id, steam, result }
            }
            Ask::Cover { id, name, file, steam, other, net } => {
                let wanted = Wanted { size: COVER, wide: false, name, steam, file, other, net };
                GameMessage::Cover { id, picture: self.picture(wanted) }
            }
            Ask::Wide { id, name, file, steam, other, net } => {
                let wanted = Wanted { size: WIDE, wide: true, name, steam, file, other, net };
                GameMessage::Wide { id, picture: self.picture(wanted) }
            }
            Ask::Search(text) => {
                let result = self.search(&text);
                GameMessage::Searched { text, result }
            }
        }
    }

    fn text(&mut self, url: &str) -> Result<String, NetError> {
        let bytes = (self.get)(url, MOST_TEXT)?;
        self.last = Some(Instant::now());
        String::from_utf8(bytes).map_err(|_| NetError::Strange)
    }

    fn search(&mut self, text: &str) -> Result<Vec<steam::Found>, NetError> {
        let Some(url) = steam::search_url(text) else { return Ok(Vec::new()) };
        steam::read_search(&self.text(&url)?).ok_or(NetError::Strange)
    }

    fn about(&mut self, who: &Who, hurry: bool) -> Result<Kept, NetError> {
        let id = match who {
            Who::Steam(id) => id.to_string(),
            Who::Known(name) | Who::Name(name) => format!("name {}", plain(name)),
        };
        let file =
            self.folder.as_ref().map(|folder| folder.join(format!("{:016x}.json", mark(&id))));
        if let Some(kept) = file.as_ref().and_then(|file| read_kept(file, &id)) {
            return Ok(kept);
        }
        if let Some(last) = self.last.filter(|_| !hurry) {
            std::thread::sleep(self.pace.saturating_sub(last.elapsed()));
        }
        let steam = match who {
            Who::Steam(id) => Some(*id),
            Who::Known(name) | Who::Name(name) => {
                let found = self.search(name)?;
                found.into_iter().find(|game| plain(&game.name) == plain(name)).map(|game| game.id)
            }
        };
        let details = match steam {
            Some(id) => {
                let text = self.text(&steam::details_url(id))?;
                // what is not even an answer of the store is not that the game is not sold
                if !serde_json::from_str::<Value>(&text).is_ok_and(|value| value.is_object()) {
                    return Err(NetError::Strange);
                }
                steam::read_details(&text, id)
            }
            None => None,
        };
        let kept = Kept { id, steam, details };
        if let Some(file) = file
            && let Ok(bytes) = serde_json::to_vec(&kept)
        {
            let _ = library::write_whole(&file, &bytes);
        }
        Ok(kept)
    }

    /// The picture that Steam has in its usual place, then the one of the list of covers, then any other.
    fn picture(&mut self, wanted: Wanted) -> Option<Picture> {
        let (width, height) = wanted.size;
        let read = |file: &Path| {
            let small = std::fs::metadata(file).ok()?.len() <= MOST_PICTURE as u64;
            thumbnail(&small.then(|| std::fs::read(file).ok())??, width, height)
        };
        if let Some(picture) = wanted.file.as_deref().and_then(read) {
            return Some(picture);
        }
        let kind = if wanted.wide { "-wide" } else { "" };
        let name = match wanted.steam {
            Some(id) => format!("{id}{kind}.jpg"),
            None => format!("{:016x}{kind}.jpg", mark(&format!("name {}", plain(&wanted.name)))),
        };
        let own = self.folder.as_ref().map(|folder| folder.join(name));
        if let Some(picture) = own.as_deref().and_then(read) {
            return Some(picture);
        }
        if !wanted.net {
            return None;
        }
        let usual = if wanted.wide { steam::wide_url } else { steam::cover_url };
        for from in 0..3 {
            let url = match from {
                0 => wanted.steam.map(usual),
                1 => self
                    .art(wanted.steam, &wanted.name)
                    .and_then(|art| if wanted.wide { art.wide } else { art.cover }),
                _ => wanted.other.clone(),
            };
            let Some(Ok(bytes)) = url.map(|url| (self.get)(&url, MOST_PICTURE)) else { continue };
            if let Some(picture) = thumbnail(&bytes, width, height) {
                if let Some(own) = own {
                    let _ = library::write_whole(&own, &bytes);
                }
                return Some(picture);
            }
        }
        None
    }

    /// What the list of covers has of a game.
    fn art(&mut self, steam: Option<u32>, name: &str) -> Option<covers::Art> {
        let id = steam.map_or_else(|| format!("art {}", plain(name)), |id| format!("art {id}"));
        let file =
            self.folder.as_ref().map(|folder| folder.join(format!("{:016x}.json", mark(&id))));
        let kept = file.as_ref().and_then(|file| read_json::<KeptArt>(file));
        if let Some((kept, age)) = kept
            && kept.id == id
            && age < if kept.art.is_some() { DAY * 30 } else { DAY }
        {
            return kept.art;
        }
        let url = match steam {
            Some(id) => covers::url_of_steam(id),
            None => covers::url_of_name(name)?,
        };
        let art = match (self.get)(&url, MOST_TEXT) {
            Ok(bytes) => {
                let text = String::from_utf8(bytes).ok()?;
                // what is not even an answer is not that there is no cover
                serde_json::from_str::<Value>(&text).ok().filter(Value::is_object)?;
                match steam {
                    Some(_) => covers::read_release(&text),
                    None => covers::read_names(&text, name),
                }
            }
            Err(NetError::Missing) => None,
            Err(_) => return None,
        };
        let kept = KeptArt { id, art };
        if let Some(file) = file
            && let Ok(bytes) = serde_json::to_vec(&kept)
        {
            let _ = library::write_whole(&file, &bytes);
        }
        kept.art
    }
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// What is in a file, and how old it is.
fn read_json<T: serde::de::DeserializeOwned>(file: &Path) -> Option<(T, Duration)> {
    let written = std::fs::metadata(file).ok()?.modified().ok()?;
    let age = SystemTime::now().duration_since(written).ok()?;
    Some((serde_json::from_slice(&std::fs::read(file).ok()?).ok()?, age))
}

/// `None`: it is not there, it is of another game or it is old.
fn read_kept(file: &Path, id: &str) -> Option<Kept> {
    let (kept, age) = read_json::<Kept>(file)?;
    // one without requirements may have them soon
    let long = if kept.details.is_some() { DAY * 30 } else { DAY };
    (kept.id == id && age < long).then_some(kept)
}

/// The name of a file for any text (FNV-1a).
fn mark(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

// ---------- the threads

/// They end when the window drops the senders.
pub fn start(
    shelf: impl FnOnce() -> Shelf + Send + 'static,
    asker: impl FnOnce() -> Asker + Send + 'static,
    say: Say,
) -> (Sender<GameOrder>, Sender<Ask>) {
    let (orders, received) = channel();
    let (asks, asked) = channel();
    let heard = say.clone();
    std::thread::spawn(move || {
        let mut shelf = shelf();
        for order in received {
            shelf.answer(order, &|message| heard(Message::Games(message)));
        }
    });
    std::thread::spawn(move || {
        let mut asker = asker();
        for ask in asked {
            say(Message::Games(asker.answer(ask)));
        }
    });
    (orders, asks)
}
