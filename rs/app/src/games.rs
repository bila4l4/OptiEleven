//! What the window knows of the games, and what it asks next. Part of the state: no window code, no disk and no network.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use optieleven_core::games::answer::{Answer, Line, Part, Pc, Quality, answer};
use optieleven_core::games::known::{Known, known};
use optieleven_core::games::library::Game;
use optieleven_core::games::settings::{self, OfGame, Setting};
use optieleven_core::games::steam::{Details, Found};

use crate::net::NetError;
use crate::picture::Picture;

#[derive(Clone, Debug)]
pub enum GameMessage {
    // ---------- of the threads
    Found(Box<Finding>),
    /// The program of a game and how its settings are.
    Looked {
        id: String,
        exe: Option<PathBuf>,
        now: OfGame,
    },
    /// A setting that needs no administrator was changed, or not.
    Set {
        id: String,
        on: Option<bool>,
        error: Option<String>,
    },
    /// `None` as a result: the store has nothing of it.
    About {
        id: String,
        steam: Option<u32>,
        result: Result<Option<Details>, NetError>,
    },
    Cover {
        id: String,
        picture: Option<Picture>,
    },
    Wide {
        id: String,
        picture: Option<Picture>,
    },
    Searched {
        text: String,
        result: Result<Vec<Found>, NetError>,
    },
    /// The id of the one that the person added, or why not.
    Added(Result<String, String>),
    // ---------- of the person
    Open(String),
    Back,
    Type(String),
    /// Enter, with what is written in the box.
    Search(String),
    CloseSearch,
    Retry,
    Allow(bool),
    Add,
    /// A page of a store, in the browser of the person.
    Browse(String),
    /// Starts one of Steam, by its number.
    Play(u32),
    /// Out of the list. Nothing of the game is deleted.
    Forget(String),
}

#[derive(Clone, Debug, Default)]
pub struct Finding {
    pub pc: Pc,
    /// Of the disk that has the most.
    pub free: Option<u64>,
    pub games: Vec<Game>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GameOrder {
    Find,
    Look(Box<Game>),
    Set {
        exe: PathBuf,
        setting: Setting,
        on: bool,
    },
    /// Ask the person for a program and add it.
    Pick,
    Forget(PathBuf),
    Browse(String),
    Ask(Ask),
}

/// How a game is found in the store.
#[derive(Clone, Debug, PartialEq)]
pub enum Who {
    Steam(u32),
    /// One of the few that Steam does not sell. Without network.
    Known(String),
    Name(String),
}

/// One question. Only `Cover` and `Wide` without `net`, and `Who::Known`, can go without the permission of the person.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    About {
        id: String,
        who: Who,
        hurry: bool,
    },
    Cover {
        id: String,
        /// For the games that Steam does not have.
        name: String,
        file: Option<PathBuf>,
        steam: Option<u32>,
        other: Option<String>,
        net: bool,
    },
    Wide {
        id: String,
        name: String,
        file: Option<PathBuf>,
        steam: Option<u32>,
        other: Option<String>,
        net: bool,
    },
    Search(String),
}

/// One of the grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub who: Who,
    /// A small picture, for when there is no cover.
    picture: Option<String>,
    /// `None`: it is not in this PC.
    pub game: Option<Game>,
}

/// What is known of what a game asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum About {
    Asking,
    Answer {
        details: Details,
        answer: Answer,
    },
    /// The store does not have it, or does not say what it needs.
    Nothing,
    Failed(NetError),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Search {
    Asking,
    Found(Vec<Card>),
    Failed(NetError),
}

#[derive(Default)]
pub struct Games {
    allowed: bool,
    pc: Pc,
    free: Option<u64>,
    /// `None`: they are being looked for.
    cards: Option<Vec<Card>>,
    /// The ones that were opened or found and are not in this PC.
    others: BTreeMap<String, Card>,
    about: BTreeMap<String, About>,
    steam: BTreeMap<String, u32>,
    /// `None` inside: there is none.
    covers: BTreeMap<String, Option<Picture>>,
    /// Only the one of the open page: they are big.
    wide: Option<(String, Picture)>,
    exes: BTreeMap<String, PathBuf>,
    open: Option<String>,
    typed: String,
    search: Option<(String, Search)>,
    asking: Option<Ask>,
    first: VecDeque<Ask>,
    later: VecDeque<Ask>,
    entered: bool,
    /// The first page is seen: it shows the last game.
    home: bool,
}

/// What Steam understands, with the number of a game after it.
pub const START: &str = "steam://rungameid/";

// ---------- the ids of the settings of a game

const GPU: &str = "game-gpu|";
const SCREEN: &str = "game-screen|";

pub const SETTINGS: [Setting; 3] = [Setting::Gpu, Setting::Screen, Setting::Priority];

pub fn setting_id(setting: Setting, exe: &Path) -> String {
    let exe = exe.to_string_lossy();
    match setting {
        Setting::Gpu => format!("{GPU}{exe}"),
        Setting::Screen => format!("{SCREEN}{exe}"),
        Setting::Priority => {
            let program = exe.rsplit('\\').next().unwrap_or_default();
            format!("{}{}", settings::PRIORITY, program.to_lowercase())
        }
    }
}

/// The setting of an id, and its program: the whole path, or only its name for the priority.
pub fn setting_of(id: &str) -> Option<(Setting, &str)> {
    let kinds =
        [(GPU, Setting::Gpu), (SCREEN, Setting::Screen), (settings::PRIORITY, Setting::Priority)];
    kinds.into_iter().find_map(|(start, setting)| Some((setting, id.strip_prefix(start)?)))
}

/// Its name and what it does, in Spanish.
pub fn setting_words(setting: Setting) -> [&'static str; 2] {
    match setting {
        Setting::Gpu => {
            ["Usar la gráfica más potente", "Para un PC con dos gráficas, como muchos portátiles."]
        }
        Setting::Screen => [
            "Pantalla completa sin optimizaciones",
            "Solo si notas tirones o retraso a pantalla completa.",
        ],
        Setting::Priority => {
            ["Prioridad alta", "Windows atiende antes a este juego que a lo que haya abierto."]
        }
    }
}

// ---------- the words of an answer

/// The page of a game says it whole; a cover, only the quality.
pub fn verdict(quality: Option<Quality>) -> [&'static str; 2] {
    match quality {
        None => ["No se puede comparar", "Sin datos"],
        Some(Quality::NotEnough) => ["Tu PC no llega a lo que pide", "No llega"],
        Some(Quality::Low) => ["Te va, solo en calidad baja", "Baja"],
        Some(Quality::Medium) => ["Te va bien en calidad media", "Media"],
        Some(Quality::High) => ["Te va bien en calidad alta", "Alta"],
        Some(Quality::VeryHigh) => ["Te va muy bien en calidad muy alta", "Muy alta"],
    }
}

/// The studio says it, and it is the part of this PC that has no points.
fn is_ours_unknown(line: &Line) -> bool {
    line.mine.is_none() && line.min.or(line.rec).is_some()
}

pub fn holds_back(answer: &Answer) -> &'static str {
    match answer.limit {
        None if answer.quality.is_none() && answer.lines.iter().any(is_ours_unknown) => {
            "OptiEleven no conoce alguna pieza de este PC."
        }
        None if answer.quality.is_none() => {
            "Lo que pide está escrito de una forma que no se puede comparar."
        }
        None => "Nada te frena en este juego.",
        Some(Part::Gpu) => "La gráfica es lo que te frena.",
        Some(Part::Cpu) => "El procesador es lo que te frena.",
        Some(Part::Ram) => "La memoria es lo que te frena.",
        Some(Part::Windows) => "Pide un Windows más nuevo.",
    }
}

impl Games {
    pub fn new(allowed: bool) -> Self {
        Self { allowed, ..Self::default() }
    }

    // ---------- what the window draws

    pub fn allowed(&self) -> bool {
        self.allowed
    }

    pub fn pc(&self) -> &Pc {
        &self.pc
    }

    pub fn free(&self) -> Option<u64> {
        self.free
    }

    pub fn cards(&self) -> Option<&[Card]> {
        self.cards.as_deref()
    }

    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// What was looked for, and what came out.
    pub fn found(&self) -> Option<&(String, Search)> {
        self.search.as_ref()
    }

    pub fn opened(&self) -> Option<&Card> {
        self.card(self.open.as_ref()?)
    }

    pub fn about(&self, id: &str) -> Option<&About> {
        self.about.get(id)
    }

    pub fn quality(&self, id: &str) -> Option<Quality> {
        match self.about.get(id)? {
            About::Answer { answer, .. } => answer.quality,
            _ => None,
        }
    }

    pub fn cover(&self, id: &str) -> Option<&Picture> {
        self.covers.get(id)?.as_ref()
    }

    pub fn wide(&self, id: &str) -> Option<&Picture> {
        self.wide.as_ref().filter(|(of, _)| of == id).map(|(_, picture)| picture)
    }

    /// The one that the person played last, if its store says it.
    pub fn last(&self) -> Option<&Card> {
        self.recent().first().copied()
    }

    /// The ones that the person has played, the last one first.
    pub fn recent(&self) -> Vec<&Card> {
        let played = |card: &&Card| card.game.as_ref().map_or(0, |game| game.played);
        let mut all: Vec<_> = self.cards.iter().flatten().filter(|card| played(card) > 0).collect();
        all.sort_by_key(|card| std::cmp::Reverse(played(card)));
        all
    }

    /// The program of a game of this PC.
    pub fn exe(&self, id: &str) -> Option<&Path> {
        self.exes.get(id).map(PathBuf::as_path)
    }

    /// The page of the store, or the one of its maker.
    pub fn link(&self, card: &Card) -> Option<String> {
        match &card.who {
            Who::Known(id) => known().into_iter().find(|game| game.id == *id).map(|game| game.link),
            Who::Steam(id) => Some(optieleven_core::games::steam::store_url(*id)),
            Who::Name(_) => {
                self.steam.get(&card.id).map(|id| optieleven_core::games::steam::store_url(*id))
            }
        }
    }

    /// The name of the game that has this setting.
    pub fn owner(&self, setting: &str) -> Option<&str> {
        let own = |(_, exe): &(&String, &PathBuf)| {
            SETTINGS.iter().any(|kind| setting_id(*kind, exe) == setting)
        };
        let (id, _) = self.exes.iter().find(own)?;
        self.card(id).map(|card| card.name.as_str())
    }

    fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().flatten().find(|card| card.id == id).or_else(|| self.others.get(id))
    }

    // ---------- what happens

    /// The first page only needs the last game. The list is read again: another may have been played.
    pub(crate) fn enter_home(&mut self) -> Vec<GameOrder> {
        self.home = true;
        self.open = None;
        // the first time, it is already being read
        let orders = self.cards.iter().map(|_| GameOrder::Find).collect();
        self.ask_last();
        self.with_next(orders)
    }

    fn ask_last(&mut self) {
        /// As many as the widest window shows on the first page.
        const SHOWN: usize = 7;
        if let Some(card) = self.last().filter(|card| self.wide(&card.id).is_none()).cloned() {
            self.ask_wide(&card);
        }
        for card in self.recent().into_iter().take(SHOWN).cloned().collect::<Vec<_>>() {
            self.queue_cover(&card);
        }
    }

    /// The person comes to the page. The list is read again: a game may have been installed.
    pub fn enter(&mut self) -> Vec<GameOrder> {
        self.entered = true;
        self.home = false;
        // the ones that were not there: perhaps it was the network
        self.covers.retain(|_, cover| cover.is_some());
        self.open = None;
        self.wide = None;
        self.queue_all();
        self.with_next(vec![GameOrder::Find])
    }

    pub fn update(&mut self, message: GameMessage) -> Vec<GameOrder> {
        let mut orders = Vec::new();
        match message {
            GameMessage::Found(found) => {
                (self.pc, self.free) = (found.pc, found.free);
                for about in self.about.values_mut() {
                    if let About::Answer { details, answer: old } = about {
                        *old = answer(&self.pc, &details.asks());
                    }
                }
                let known = known();
                let mut cards: Vec<Card> =
                    found.games.into_iter().map(|game| card_of(game, &known)).collect();
                cards.sort_by_cached_key(|card| plain(&card.name));
                self.cards = Some(cards);
                if self.entered {
                    self.queue_all();
                }
                if self.home && self.open.is_none() {
                    self.ask_last();
                }
            }
            GameMessage::Looked { id, exe, .. } => {
                match exe {
                    Some(exe) => self.exes.insert(id, exe),
                    None => self.exes.remove(&id),
                };
            }
            GameMessage::About { id, steam, result } => {
                self.ended(|ask| matches!(ask, Ask::About { id: asked, .. } if *asked == id));
                if let Some(steam) = steam {
                    self.steam.insert(id.clone(), steam);
                }
                self.hold(&result);
                let about = match result {
                    Ok(Some(details)) => {
                        let answer = answer(&self.pc, &details.asks());
                        About::Answer { details, answer }
                    }
                    Ok(None) => About::Nothing,
                    Err(error) => About::Failed(error),
                };
                self.about.insert(id.clone(), about);
                // now there may be another picture to try
                if self.covers.get(&id).is_none_or(Option::is_none)
                    && let Some(card) = self.card(&id).cloned()
                    && self.other(&card).is_some()
                {
                    self.covers.remove(&id);
                    self.queue_cover(&card);
                }
            }
            GameMessage::Cover { id, picture } => {
                self.ended(|ask| matches!(ask, Ask::Cover { id: asked, .. } if *asked == id));
                self.covers.insert(id, picture);
            }
            GameMessage::Wide { id, picture } => {
                self.ended(|ask| matches!(ask, Ask::Wide { id: asked, .. } if *asked == id));
                let is_last = || self.home && self.last().is_some_and(|card| card.id == id);
                if self.open.as_ref().map_or_else(is_last, |open| *open == id) {
                    self.wide = picture.map(|picture| (id, picture));
                }
            }
            GameMessage::Searched { text, result } => {
                self.ended(|ask| matches!(ask, Ask::Search(asked) if *asked == text));
                // the person may have looked for another one since
                if self.search.as_ref().is_some_and(|(wanted, _)| *wanted == text) {
                    self.searched(text, result);
                }
            }
            GameMessage::Open(id) => orders = self.open(&id),
            GameMessage::Back => {
                self.open = None;
                self.wide = None;
            }
            GameMessage::Type(text) => self.typed = text,
            GameMessage::Search(text) => {
                self.typed = text;
                let text = self.typed.trim().to_string();
                if !text.is_empty() {
                    self.look_for(text);
                }
            }
            GameMessage::CloseSearch => {
                self.search = None;
                self.typed.clear();
                self.first.retain(|ask| !matches!(ask, Ask::Search(_)));
            }
            GameMessage::Retry => {
                if let Some(card) = self.opened().cloned() {
                    self.ask_about(&card);
                } else if let Some((text, _)) = self.search.take() {
                    self.look_for(text);
                }
            }
            GameMessage::Allow(yes) => {
                self.allowed = yes;
                if yes {
                    self.queue_all();
                    if let Some(card) = self.opened().cloned() {
                        self.ask_about(&card);
                        self.ask_wide(&card);
                    }
                    if let Some((text, Search::Failed(_))) = self.search.clone() {
                        self.look_for(text);
                    }
                } else {
                    let stays = |ask: &Ask| !needs_network(ask);
                    self.first.retain(stays);
                    self.later.retain(stays);
                }
            }
            GameMessage::Add => orders.push(GameOrder::Pick),
            GameMessage::Browse(url) => orders.push(GameOrder::Browse(url)),
            GameMessage::Play(id) => orders.push(GameOrder::Browse(format!("{START}{id}"))),
            GameMessage::Forget(id) => {
                if let Some(exe) = self.card(&id).and_then(|card| card.game.as_ref()?.exe.clone()) {
                    self.open = None;
                    orders.push(GameOrder::Forget(exe));
                }
            }
            // the state does the rest
            GameMessage::Set { .. } | GameMessage::Added(_) => {}
        }
        self.with_next(orders)
    }

    fn open(&mut self, id: &str) -> Vec<GameOrder> {
        let Some(card) = self.card(id).cloned() else { return Vec::new() };
        self.open = Some(card.id.clone());
        self.wide = None;
        if !matches!(self.about.get(id), Some(About::Answer { .. } | About::Nothing)) {
            self.ask_about(&card);
        }
        self.ask_wide(&card);
        card.game.map(|game| GameOrder::Look(Box::new(game))).into_iter().collect()
    }

    /// Before everything else, because the person is waiting for it.
    fn ask_about(&mut self, card: &Card) {
        if !self.allowed && !matches!(card.who, Who::Known(_)) {
            return;
        }
        let same = |ask: &Ask| matches!(ask, Ask::About { id, .. } if *id == card.id);
        self.later.retain(|ask| !same(ask));
        self.about.insert(card.id.clone(), About::Asking);
        if !self.asking.as_ref().is_some_and(same) && !self.first.iter().any(same) {
            self.first.push_back(Ask::About {
                id: card.id.clone(),
                who: card.who.clone(),
                hurry: true,
            });
        }
    }

    fn ask_wide(&mut self, card: &Card) {
        // only for the page that is open
        self.first.retain(|ask| !matches!(ask, Ask::Wide { .. }));
        let file = card.game.as_ref().and_then(|game| game.wide.clone());
        let steam = self.steam_of(card);
        if file.is_some() || self.allowed {
            let (id, name, other) = (card.id.clone(), card.name.clone(), self.other(card));
            self.first.push_back(Ask::Wide { id, name, file, steam, other, net: self.allowed });
        }
    }

    fn queue_all(&mut self) {
        let cards = self.cards.clone().unwrap_or_default();
        for card in &cards {
            self.queue_cover(card);
        }
        for card in &cards {
            let asked = |ask: &Ask| matches!(ask, Ask::About { id, .. } if *id == card.id);
            let known =
                self.about.get(&card.id).is_some_and(|about| !matches!(about, About::Failed(_)));
            let waiting = self.later.iter().chain(&self.first).chain(&self.asking).any(asked);
            if !known && !waiting && (self.allowed || matches!(card.who, Who::Known(_))) {
                let (id, who) = (card.id.clone(), card.who.clone());
                self.later.push_back(Ask::About { id, who, hurry: false });
            }
        }
    }

    fn queue_cover(&mut self, card: &Card) {
        let file = card.game.as_ref().and_then(|game| game.cover.clone());
        let (steam, other) = (self.steam_of(card), self.other(card));
        let asked = |ask: &Ask| matches!(ask, Ask::Cover { id, .. } if *id == card.id);
        let waiting = self.later.iter().chain(&self.first).chain(&self.asking).any(asked);
        let some = file.is_some() || self.allowed;
        // without permission, "there is none" is not the last word
        let done = match self.covers.get(&card.id) {
            Some(Some(_)) => true,
            Some(None) => !self.allowed || file.is_none(),
            None => false,
        };
        if some && !waiting && !done {
            self.later.push_back(Ask::Cover {
                id: card.id.clone(),
                name: card.name.clone(),
                file,
                steam,
                other,
                net: self.allowed,
            });
        }
    }

    fn steam_of(&self, card: &Card) -> Option<u32> {
        match card.who {
            Who::Steam(id) => Some(id),
            _ => self.steam.get(&card.id).copied(),
        }
    }

    /// The picture of the store that is not a cover.
    fn other(&self, card: &Card) -> Option<String> {
        match self.about.get(&card.id) {
            Some(About::Answer { details, .. }) if details.picture.is_some() => {
                details.picture.clone()
            }
            _ => card.picture.clone(),
        }
    }

    fn look_for(&mut self, text: String) {
        self.open = None;
        self.first.retain(|ask| !matches!(ask, Ask::Search(_)));
        if !self.allowed {
            // the few that need no network
            self.searched(text, Err(NetError::NotAllowed));
            return;
        }
        if self.asking != Some(Ask::Search(text.clone())) {
            self.first.push_front(Ask::Search(text.clone()));
        }
        self.search = Some((text, Search::Asking));
    }

    fn searched(&mut self, text: String, result: Result<Vec<Found>, NetError>) {
        let wanted = plain(&text);
        let has = |name: &str| plain(name).contains(&wanted);
        let mut cards: Vec<Card> = Vec::new();
        cards.extend(self.cards.iter().flatten().filter(|card| has(&card.name)).cloned());
        for game in known().into_iter().filter(|game| has(&game.name) || has(&game.also)) {
            let who = Who::Known(game.id.clone());
            if !cards.iter().any(|card| card.who == who) {
                let id = format!("known:{}", game.id);
                cards.push(Card { id, name: game.name, who, picture: None, game: None });
            }
        }
        let error = result.as_ref().err().copied();
        for found in result.unwrap_or_default() {
            let who = Who::Steam(found.id);
            if !cards.iter().any(|card| card.who == who) {
                let id = format!("steam:{}", found.id);
                cards.push(Card { id, name: found.name, who, picture: found.picture, game: None });
            }
        }
        for card in &cards {
            self.queue_cover(card);
            if card.game.is_none() {
                self.others.insert(card.id.clone(), card.clone());
            }
        }
        let search = match error {
            Some(error) if cards.is_empty() => Search::Failed(error),
            _ => Search::Found(cards),
        };
        self.search = Some((text, search));
    }

    fn ended(&mut self, is_it: impl Fn(&Ask) -> bool) {
        if self.asking.as_ref().is_some_and(is_it) {
            self.asking = None;
        }
    }

    /// Without network, or when Steam says that it is too much, what nobody waits for is left for another day.
    fn hold(&mut self, result: &Result<Option<Details>, NetError>) {
        if matches!(
            result,
            Err(NetError::Busy | NetError::Offline | NetError::Slow | NetError::Proxy)
        ) {
            self.later.retain(|ask| !needs_network(ask));
        }
    }

    /// One question at a time, and what the person waits for goes first.
    fn with_next(&mut self, mut orders: Vec<GameOrder>) -> Vec<GameOrder> {
        if self.asking.is_none()
            && let Some(ask) = self.first.pop_front().or_else(|| self.later.pop_front())
        {
            self.asking = Some(ask.clone());
            orders.push(GameOrder::Ask(ask));
        }
        orders
    }
}

fn needs_network(ask: &Ask) -> bool {
    match ask {
        Ask::About { who, .. } => !matches!(who, Who::Known(_)),
        Ask::Cover { net, file, .. } | Ask::Wide { net, file, .. } => *net && file.is_none(),
        Ask::Search(_) => true,
    }
}

fn card_of(game: Game, known: &[Known]) -> Card {
    let same = |one: &&Known| plain(&one.name) == plain(&game.name);
    let who = match (game.steam, known.iter().find(same)) {
        (Some(id), _) => Who::Steam(id),
        (None, Some(one)) => Who::Known(one.id.clone()),
        (None, None) => Who::Name(game.name.clone()),
    };
    Card { id: game.id.clone(), name: game.name.clone(), who, picture: None, game: Some(game) }
}

/// In lower case, without accents and without the signs of a registered name, to compare.
pub fn plain(text: &str) -> String {
    let without = |c: char| match c {
        'á' | 'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'أ' | 'إ' | 'آ' => 'ا',
        '’' => '\'',
        other => other,
    };
    let kept = text.chars().filter(|c| !"®™©".contains(*c)).collect::<String>().to_lowercase();
    kept.chars().map(without).collect()
}

/// The name of a part as people say it: without the signs of a registered name, the generation and the speed. The two
/// brands that a studio accepts are parted by a dot, which is the same in every language.
pub fn tidy(name: &str) -> String {
    let mut text = name.replace(" / ", " · ");
    for brand in [
        "NVIDIA", "AMD", "Intel", "GeForce", "Radeon", "ATI", "Ryzen", "Core", "GTX", "RTX", "RX",
        "Arc",
    ] {
        text = text.replace(&format!(" or {brand}"), &format!(" · {brand}"));
    }
    for sign in ["(R)", "(TM)", "(C)", "®", "™", "©", " with Radeon Graphics", " CPU"] {
        text = text.replace(sign, "");
    }
    let text = text.split(" @ ").next().unwrap_or_default();
    let words = text.split_whitespace().collect::<Vec<_>>();
    let words = match &words[..] {
        [number, "Gen", rest @ ..] if number.ends_with("th") => rest,
        all => all,
    };
    words.join(" ")
}

/// The size of a cover, and what each one takes with its edges.
pub const COVER: (f64, f64) = (148.0, 222.0);
pub const PLACE: (f64, f64) = (COVER.0 + 20.0, COVER.1 + 70.0);

/// How many covers there are side by side. The first and the last put their edges out of the room.
pub fn in_a_row(room: f64) -> usize {
    ((room + 20.0) / PLACE.0).floor().max(1.0) as usize
}
