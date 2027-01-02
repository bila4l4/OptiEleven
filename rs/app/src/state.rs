//! The state of the window, and what each thing that happens changes in it. No window code: the window draws this, and
//! `worker` does the orders.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use optieleven_core::catalog::{Detail, StartType, Tweak};
use optieleven_core::check::ai::Model;
use optieleven_core::check::fixes::{defender_id, defender_of, startup_id, startup_of};
use optieleven_core::check::rules::{DefenderJob, Fix, Level, Part, Place, Point, clean};
use optieleven_core::clean::{Junk, Side};
use optieleven_core::engine::Change;
use optieleven_core::games::settings::{PRIORITY, Setting};
use optieleven_core::history::Entry;
use optieleven_core::icon::{Corner, of_2_9};
use optieleven_core::link::{Event, Request};
use optieleven_core::repair::Repair;
use optieleven_core::repair::crashes::Crash;
use optieleven_core::restore;
use optieleven_core::size::size;
use optieleven_core::time;
use optieleven_core::words::{Words, language};
use serde::{Deserialize, Serialize};

use crate::areas::Area;
use crate::boost::{Boost, BoostMessage, BoostTab, BoostWork};
use crate::check::{Check, CheckMessage, CheckOrder, Stand};
use crate::clean::{Clean, CleanMessage, CleanOrder};
use crate::edition::STORE;
use crate::files::{FileMessage, FileOrder, Files};
use crate::games::{
    GameMessage, GameOrder, Games, SETTINGS as GAME_SETTINGS, plain, setting_id, setting_of,
    setting_words,
};
use crate::guide::{Advice, Goal, Guide};
use crate::hands::{HandOrder, Opening};
use crate::home::{Home, HomeMessage, Matter};
use crate::play::{GameTab, Picks, Play, PlayMessage, PlayOrder, is_of_play};
use crate::profile::{ProfileMessage, ProfileWork, Restore};
use crate::programs::{Origin, ProgramMessage, ProgramOrder, Programs, is_of_programs};
use crate::repair::{self, RepairMessage, RepairOrder, Repairs, is_of_repairs};
use crate::sheet::{Parts, SheetMessage};
use crate::space::{CleanTab, Space, SpaceMessage, Thing};
use crate::spots::{self, Spot};
use crate::tools::{self, On, ToolMessage, ToolWork, Tools};
use crate::tray::{Tray, TrayMessage, TrayWork};
use crate::updates::{Do, UpdateMessage, UpdateWork, Updates};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Check,
    Optimize,
    Games,
    Files,
    Clean,
    Programs,
    Repair,
    Tools,
    History,
    Settings,
    /// The guide for a slow PC.
    Slow,
}

impl Page {
    /// What is written after `--page`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Check => "check",
            Self::Optimize => "optimize",
            Self::Games => "games",
            Self::Files => "files",
            Self::Clean => "clean",
            Self::Programs => "programs",
            Self::Repair => "repair",
            Self::Tools => "tools",
            Self::History => "history",
            Self::Settings => "settings",
            Self::Slow => "slow",
        }
    }

    /// By the name that is written after `--page`: its own, or the one that 2.9 had for the same place.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.to_lowercase().as_str() {
            "home" => Self::Home,
            "check" | "hardware" | "crashes" => Self::Check,
            "optimize" | "tweaks" | "startup" | "privacy" => Self::Optimize,
            "games" | "booster" | "canrun" | "fps" => Self::Games,
            "files" | "filecheck" => Self::Files,
            "clean" | "cleanup" | "disk" | "bigfiles" => Self::Clean,
            "programs" | "install" | "uninstall" => Self::Programs,
            "repair" | "network" => Self::Repair,
            "tools" => Self::Tools,
            "history" => Self::History,
            "settings" => Self::Settings,
            "slow" => Self::Slow,
            _ => return None,
        })
    }

    pub const ALL: [Self; 12] = [
        Self::Home,
        Self::Check,
        Self::Optimize,
        Self::Games,
        Self::Files,
        Self::Clean,
        Self::Programs,
        Self::Repair,
        Self::Tools,
        Self::History,
        Self::Settings,
        Self::Slow,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Recommended,
    Performance,
    /// The desktop and File Explorer.
    Looks,
    Games,
    Privacy,
    /// What opens with Windows.
    Startup,
}

impl Tab {
    pub const ALL: [Self; 6] = [
        Self::Recommended,
        Self::Performance,
        Self::Looks,
        Self::Games,
        Self::Privacy,
        Self::Startup,
    ];

    /// The one where a setting always is, also when it is not recommended.
    pub fn of(t: &Tweak) -> Self {
        let own = [Self::Looks, Self::Games, Self::Privacy].into_iter().find(|tab| tab.has(t));
        own.unwrap_or(Self::Performance)
    }

    fn has(self, t: &Tweak) -> bool {
        match self {
            Self::Recommended => is_recommended(t),
            Self::Games => matches!(t.category.as_str(), "Juegos" | "Latencia"),
            Self::Privacy => matches!(t.category.as_str(), "Privacidad" | "Apps"),
            Self::Looks => t.category == "Interfaz",
            // the rest, so that a new category is never lost
            Self::Performance => {
                ![Self::Looks, Self::Games, Self::Privacy].iter().any(|tab| tab.has(t))
            }
            Self::Startup => false,
        }
    }
}

fn is_recommended(t: &Tweak) -> bool {
    !t.retired && t.presets.iter().any(|preset| preset == "recommended")
}

#[derive(Clone, Debug)]
pub enum Message {
    /// How some tweaks are now. `None`: it could not be read.
    Read(Vec<(String, Option<bool>)>),
    HistoryRead(Vec<Entry>),
    /// This text was sent, whatever came back. `went`: there was a connection.
    WentToAi {
        text: String,
        went: bool,
    },
    /// From the history.
    SeeSent(String),
    Admin(Event),
    AdminGone(Gone),
    Home(HomeMessage),
    Sheet(SheetMessage),
    Tray(TrayMessage),
    Updates(UpdateMessage),
    /// This window is the small one, of the icon next to the clock.
    Small,
    Boost(BoostMessage),
    /// Another window of ours asks to see that, or the person does.
    Place(Spot),
    /// Another part of the place where the person is.
    Part(Spot),
    /// To do that step of the guide.
    Step(Advice),
    Profile(ProfileMessage),
    /// A restore point, now.
    Point,
    Details(bool),
    Games(GameMessage),
    Files(FileMessage),
    Check(CheckMessage),
    Clean(CleanMessage),
    Space(SpaceMessage),
    Programs(ProgramMessage),
    Repair(RepairMessage),
    Tools(ToolMessage),
    Play(PlayMessage),
    Openings(Vec<Opening>),
    /// A page of Windows.
    Open(Place),
    /// One of our pages, in the browser.
    Browse(OurPage),
    Go(Page),
    Pick(Tab),
    Search(String),
    /// One of the suggestions, by its text.
    Chosen(String),
    Switch(String, bool),
    ApplyAll,
    /// The answers to the dialog.
    Yes,
    No,
    UndoNotice,
    CloseNotice,
    UndoEntry(String),
    CopyHistory,
    HistoryCopied(bool),
    Theme(Theme),
    Accent(Accent),
    Language(String),
}

/// Why the administrator program is not there any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    /// The person said no when Windows asked.
    Refused,
    /// It could not be opened.
    NotFound,
    Lost,
}

impl Gone {
    pub fn why(self) -> &'static str {
        match self {
            Self::Refused => "Windows no dio permiso, así que no se ha cambiado nada.",
            Self::NotFound => {
                "No se pudo abrir la parte de OptiEleven que hace los cambios. Vuelve a instalarlo."
            }
            Self::Lost => {
                "La parte de OptiEleven que hace los cambios se cerró antes de terminar. Prueba otra vez."
            }
        }
    }
}

/// What the window asks to the thread that speaks with Windows.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Send(Request),
    Read(Vec<String>),
    ReadHistory,
    Note(Box<Entry>),
    Save(Settings),
    /// For the two threads of the games.
    Games(GameOrder),
    /// For the ones that look at a file.
    Files(FileOrder),
    /// For the ones that check the PC and ask the AI.
    Check(CheckOrder),
    /// For the tools.
    Hand(HandOrder),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Apply,
    Undo,
}

#[derive(Clone, Debug)]
struct Job {
    ids: Vec<String>,
    mode: Mode,
    /// Of a tool that keeps its own state: it is not a row, has no undo and no notice.
    request: Option<Request>,
}

impl Job {
    fn new(ids: Vec<String>, on: bool) -> Self {
        Self { ids, mode: if on { Mode::Apply } else { Mode::Undo }, request: None }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    /// `None`: not known.
    pub on: Option<bool>,
    pub busy: bool,
    /// While it is busy, how it will be.
    pub wanted: Option<bool>,
    /// Why the last try failed.
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Waiting,
    Doing,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub id: String,
    pub name: String,
    pub progress: Progress,
}

/// The panel of the corner, while several changes are made or Windows makes a restore point.
#[derive(Clone, Debug)]
pub struct Steps {
    pub point: Option<Progress>,
    pub items: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    NoWayBack {
        name: String,
    },
    Restart {
        name: String,
    },
    Several {
        names: Vec<String>,
        restart: bool,
    },
    NoPoint {
        why: String,
    },
    /// The bin is among what is cleaned.
    EmptyBin,
    /// To the bin.
    Recycle(Vec<Thing>),
    /// One that has something to know before.
    Repair(Repair),
    /// All the measures of FPS.
    ForgetMeasures,
    /// A program that goes, by its id.
    Uninstall {
        id: String,
        name: String,
        is_a_part: bool,
        is_app: bool,
    },
    /// A copy of what a program left, for good.
    Forget {
        copy: String,
        name: String,
    },
    /// The first time that something goes to the AI.
    AskAi {
        question: String,
        text: String,
    },
    /// What went to the AI, word for word. Only to look at it.
    Sent(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    /// The tweaks that its Undo changes back, and how they will be.
    pub undo: Option<(Vec<String>, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Spot(Spot),
    Tweak(String),
    Game(String),
}

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub text: String,
    /// Where it is, with the names that the menu has.
    pub place: String,
    pub target: Target,
}

impl Suggestion {
    /// With its place, so that the next time the person finds it alone.
    pub fn shown(&self) -> String {
        if self.place.is_empty() || self.place == self.text {
            return self.text.clone();
        }
        format!("{}  ·  {}", self.text, self.place)
    }

    fn is(&self, text: &str) -> bool {
        self.text == text || self.shown() == text
    }
}

/// What the person can open of the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OurPage {
    /// Where people say what they think.
    Opinions,
    Project,
    Privacy,
    /// An answer of the AI that should not have been. The Store asks for it.
    BadAnswer,
}

impl OurPage {
    pub fn url(self) -> &'static str {
        match self {
            Self::Opinions => "https://github.com/bila4l4/OptiEleven/discussions",
            Self::Project => "https://github.com/bila4l4/OptiEleven",
            Self::Privacy => "https://github.com/bila4l4/OptiEleven#privacy",
            Self::BadAnswer => {
                "https://github.com/bila4l4/OptiEleven/issues/new?template=bug_report.yml&title=AI%20answer"
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Day {
    /// `2026-12-28`.
    pub date: String,
    pub entries: Vec<Line>,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub id: String,
    /// `10:05`.
    pub time: String,
    pub name: String,
    pub action: &'static str,
    pub ok: bool,
    pub error: Option<String>,
    pub can_undo: bool,
    /// What was changed in Windows, if the person wants to see it.
    pub changes: Vec<String>,
    /// What went to the AI.
    pub sent: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    Ours,
    Windows,
}

/// The preferences: `settings.json` in the folder of the person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Option<String>,
    pub theme: Theme,
    pub accent: Accent,
    /// Asking Steam for covers and requirements. `None`: the person has not said.
    pub steam: Option<bool>,
    /// `Some(false)`: the person does not want to be asked for a key of VirusTotal.
    pub virustotal: Option<bool>,
    /// Sending the report of the check to the AI. `None`: the person has not said yes.
    pub ai: Option<bool>,
    /// Of Claude, for who has a key.
    pub model: Model,
    /// What a game session does. `None`: the usual.
    pub session: Option<Picks>,
    /// The keys, the services and the tasks under each tweak and in the history.
    pub details: bool,
    /// The icon next to the clock frees memory by itself when there is little.
    pub low_memory: bool,
    /// Ctrl + Alt + B opens the small window.
    pub keys: bool,
    /// The floating bar. This one and the next two are of the icon too.
    pub bar: bool,
    /// The one over the games, with the images of each second, and where.
    pub meter: bool,
    pub meter_fps: bool,
    pub meter_corner: Corner,
    /// The windows that open by themselves are noted, and the ones that the person chose are closed.
    pub popups: bool,
    /// The person wants to know when another app opens the web pages, the PDF files...
    pub defaults: bool,
}

const SETTINGS: &str = "settings.json";

impl Settings {
    /// The ones of 3.0, or what 2.9 left in its two folders. The newest file of 2.9 counts.
    pub fn load(folder: &Path, others: &[PathBuf]) -> Self {
        if let Ok(text) = std::fs::read_to_string(folder.join(SETTINGS))
            && let Ok(settings) = serde_json::from_str::<Self>(&text)
        {
            let steam = settings.steam.or_else(|| old_permission(folder));
            return Self { steam, ..settings };
        }
        let old = |name: &str| {
            let files = std::iter::once(folder).chain(others.iter().map(PathBuf::as_path));
            let newest = files
                .map(|folder| folder.join(name))
                .filter_map(|file| Some((std::fs::metadata(&file).ok()?.modified().ok()?, file)))
                .max()?;
            let text = std::fs::read_to_string(newest.1).ok()?;
            Some(text.trim_start_matches('\u{feff}').trim().to_string())
        };
        // without "chosen", it is the one that was on the screen, not what the person wanted
        let theme = match old("theme.txt").unwrap_or_default().as_str() {
            "Light chosen" => Theme::Light,
            "Dark chosen" => Theme::Dark,
            _ => Theme::System,
        };
        Self {
            language: old("lang.txt"),
            theme,
            accent: Accent::Ours,
            steam: old_permission(folder),
            virustotal: None,
            ai: None,
            model: Model::default(),
            session: None,
            details: false,
            low_memory: of_2_9(folder, "auto.txt"),
            keys: of_2_9(folder, "keys.txt"),
            bar: false,
            meter: false,
            meter_fps: true,
            meter_corner: Corner::default(),
            popups: false,
            defaults: false,
        }
    }

    /// Only what changed since `before`: the other window of ours can have changed the rest.
    pub fn save_changes(&self, before: &Self, folder: &Path) -> std::io::Result<()> {
        let (new, old) = (serde_json::to_value(self)?, serde_json::to_value(before)?);
        let mut all = serde_json::to_value(Self::load(folder, &[]))?;
        if let (Some(all), Some(new)) = (all.as_object_mut(), new.as_object()) {
            for (name, value) in new.iter().filter(|(name, value)| old.get(name) != Some(value)) {
                all.insert(name.clone(), value.clone());
            }
        }
        serde_json::from_value::<Self>(all)?.save(folder)
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        // whole or nothing: a power cut must not leave half a file
        let new = folder.join("settings.json.new");
        std::fs::write(&new, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(new, folder.join(SETTINGS))
    }
}

/// What the person said to 2.9, which kept it beside the folder of the preferences. A yes was only for Steam, and now GOG
/// gets the names too: it is asked again.
fn old_permission(folder: &Path) -> Option<bool> {
    let text = std::fs::read_to_string(folder.parent()?.join("canrun.txt")).ok()?;
    (text.trim() == "never").then_some(false)
}

pub struct State {
    tweaks: Rc<Vec<Tweak>>,
    rows: BTreeMap<String, Row>,
    words: Rc<Words>,
    settings: Settings,
    page: Page,
    tab: Tab,
    /// The one that the search found: the page shows only this.
    only: Option<String>,
    search: String,
    /// What the person wrote, while the arrows go through what it found.
    wanted: String,
    running: Option<Job>,
    waiting: VecDeque<Job>,
    /// The changes of the running job that went well.
    done: Vec<String>,
    failed: usize,
    steps: Option<Steps>,
    dialog: Option<Dialog>,
    /// What the dialog asks about.
    asked: Option<Job>,
    notice: Option<Notice>,
    entries: Vec<Entry>,
    restart: bool,
    home: Home,
    guide: Guide,
    parts: Parts,
    copied: Option<bool>,
    tray: Tray,
    boost: Boost,
    updates: Updates,
    point: Restore,
    games: Games,
    files: Files,
    check: Check,
    clean: Clean,
    space: Space,
    programs: Programs,
    repairs: Repairs,
    tools: Tools,
    play: Play,
    /// `None`: not read yet.
    openings: Option<Vec<Opening>>,
}

impl State {
    /// `windows` is the language of Windows, like `es-ES`.
    pub fn new(mut tweaks: Vec<Tweak>, settings: Settings, windows: &str) -> Self {
        if STORE {
            tweaks.clear();
        }
        let words = Words::new(language(settings.language.as_deref(), windows));
        Self {
            rows: tweaks.iter().map(|t| (t.id.clone(), Row::default())).collect(),
            tweaks: Rc::new(tweaks),
            words: Rc::new(words),
            home: Home::default(),
            guide: Guide::default(),
            parts: Parts::default(),
            copied: None,
            tray: Tray::default(),
            boost: Boost::default(),
            updates: Updates::default(),
            point: Restore::default(),
            games: Games::new(settings.steam == Some(true)),
            files: Files::default(),
            check: Check::default(),
            clean: Clean::default(),
            space: Space::default(),
            programs: Programs::default(),
            repairs: Repairs::default(),
            tools: Tools::default(),
            play: Play::new(settings.session.clone().unwrap_or_default()),
            openings: None,
            settings,
            page: Page::Home,
            tab: Tab::Recommended,
            only: None,
            search: String::new(),
            wanted: String::new(),
            running: None,
            waiting: VecDeque::new(),
            done: Vec::new(),
            failed: 0,
            steps: None,
            dialog: None,
            asked: None,
            notice: None,
            entries: Vec::new(),
            restart: false,
        }
    }

    // ---------- what the window draws

    pub fn t(&self, text: &str) -> String {
        self.words.t(text)
    }

    pub fn with(&self, text: &str, parts: &[&str]) -> String {
        self.words.with(text, parts)
    }

    pub fn words(&self) -> &Words {
        &self.words
    }

    pub fn tweaks(&self) -> &[Tweak] {
        &self.tweaks
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// The part of the page that is seen.
    pub fn spot(&self) -> Spot {
        match self.page {
            Page::Check if self.parts.is_open() => Spot::Parts,
            Page::Optimize => Spot::Optimize(self.tab),
            Page::Games => Spot::Games(self.play.tab()),
            Page::Clean => Spot::Clean(self.space.tab()),
            Page::Programs => Spot::Programs(self.programs.tab()),
            Page::Repair => Spot::Repair(self.repairs.tab()),
            Page::Tools => Spot::Tools(self.tools.tab()),
            page => Spot::In(page),
        }
    }

    /// The place of the menu where the person is. `None`: in a guide.
    pub fn area(&self) -> Option<Area> {
        Area::of(self.spot())
    }

    /// They came from the guide to do one of its steps.
    pub fn is_guided(&self) -> bool {
        self.guide.is_away()
    }

    /// What there is to say of a step of the guide, or that it is done.
    pub fn step(&self, step: Advice) -> Option<String> {
        let count = |text: &str, count: usize| self.with(text, &[&count.to_string()]);
        match step {
            Advice::Startup => {
                let on = |one: &&Opening| self.opens(&opening_id(one));
                let on = self.openings.as_ref().map(|all| all.iter().filter(on).count());
                match on {
                    Some(0) => None,
                    _ if self.guide.is_seen(step) => None,
                    Some(1) => Some(self.t("Ahora se abre 1.")),
                    Some(on) => Some(count("Ahora se abren {0}.", on)),
                    None => Some(self.t("Apaga los que no uses a diario.")),
                }
            }
            Advice::Settings => match self.recommended_left() {
                0 => None,
                1 => Some(self.t("Falta 1. Es seguro y se puede deshacer.")),
                left => Some(count("Faltan {0}. Son seguros y se pueden deshacer.", left)),
            },
            Advice::Clean if self.clean.freed() > 0 => None,
            Advice::Clean => match self.clean.total() {
                0 if self.clean.is_measuring() || self.clean.is_more() => {
                    Some(self.t("Mira qué sobra y elige qué borrar."))
                }
                0 => None,
                bytes => {
                    let bytes = size(bytes, self.words.language());
                    Some(self.with("Hay {0} para borrar.", &[&bytes]))
                }
            },
            Advice::Check if self.guide.is_seen(step) => None,
            Advice::Check => Some(self.t("Mira si falla alguna pieza. No cambia nada.")),
        }
    }

    /// What the first page says under each thing that a person wants to do.
    pub fn goal(&self, goal: Goal) -> String {
        let count = |text: &str, count: usize| self.with(text, &[&count.to_string()]);
        match goal {
            Goal::Slow if STORE => self.t("Mira qué lo frena"),
            Goal::Slow => self.t("Te guío en 4 pasos"),
            Goal::Parts => self.t("Procesador, gráfica, memoria y más"),
            Goal::Full => match self.clean.total() {
                0 => self.t("Borra lo que sobra"),
                bytes => {
                    let bytes = size(bytes, self.words.language());
                    self.with("{0} para borrar", &[&bytes])
                }
            },
            Goal::Broken => self.t("Internet, errores y más"),
            Goal::Play => match self.games.cards().map_or(0, <[_]>::len) {
                0 => self.t("Mira cómo irán tus juegos"),
                1 => self.t("1 juego en este PC"),
                all => count("{0} juegos en este PC", all),
            },
            Goal::Programs => match self.programs.updates().map_or(0, <[_]>::len) {
                0 => self.t("Eliges y se hace solo"),
                1 => self.t("1 tiene versión nueva"),
                all => count("{0} tienen versión nueva", all),
            },
            Goal::File => self.t("Compruébalo antes de abrirlo"),
        }
    }

    pub fn is_one_result(&self) -> bool {
        self.only.is_some()
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn steps(&self) -> Option<&Steps> {
        self.steps.as_ref()
    }

    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub fn restart_pending(&self) -> bool {
        self.restart
    }

    /// What the PC is made of.
    pub fn parts(&self) -> &Parts {
        &self.parts
    }

    pub fn updates(&self) -> &Updates {
        &self.updates
    }

    pub fn tray(&self) -> &Tray {
        &self.tray
    }

    pub fn boost(&self) -> &Boost {
        &self.boost
    }

    pub fn home(&self) -> &Home {
        &self.home
    }

    pub fn point(&self) -> &Restore {
        &self.point
    }

    pub fn games(&self) -> &Games {
        &self.games
    }

    pub fn files(&self) -> &Files {
        &self.files
    }

    pub fn check(&self) -> &Check {
        &self.check
    }

    pub fn clean(&self) -> &Clean {
        &self.clean
    }

    pub fn space(&self) -> &Space {
        &self.space
    }

    pub fn programs(&self) -> &Programs {
        &self.programs
    }

    pub fn play(&self) -> &Play {
        &self.play
    }

    pub fn repairs(&self) -> &Repairs {
        &self.repairs
    }

    pub fn tools(&self) -> &Tools {
        &self.tools
    }

    pub fn openings(&self) -> Option<&[Opening]> {
        self.openings.as_deref()
    }

    /// The ones that open with Windows now. The ones that are being changed count as they will be.
    pub fn opens(&self, id: &str) -> bool {
        let row = self.row(id);
        row.wanted.or(row.on) != Some(true)
    }

    /// How the fix of a point goes, if it is one that OptiEleven makes.
    pub fn fix_row(&self, key: &str) -> Option<&Row> {
        self.rows.get(&fix_id(self.check.fix(key)?)?)
    }

    /// The worst of a part of the PC that is not fixed yet.
    pub fn level(&self, part: Part) -> Option<Level> {
        let points = self.check.report()?.points.iter().filter(|point| point.part == part);
        let level =
            |point: &Point| if self.is_fixed(&point.key) { Level::Fine } else { point.level };
        points.map(level).min()
    }

    pub fn stand(&self, point: &Point) -> Stand {
        match point.level {
            Level::Fine => Stand::Fine,
            _ if self.is_fixed(&point.key) => Stand::Fixed,
            Level::Risk => Stand::Risk,
            Level::Better => Stand::Better,
        }
    }

    /// How many points are at risk, can be better and are fine now.
    pub fn counts(&self) -> [usize; 3] {
        let mut all = [0; 3];
        for point in self.check.report().iter().flat_map(|report| &report.points) {
            all[match self.stand(point) {
                Stand::Risk => 0,
                Stand::Better => 1,
                Stand::Fixed | Stand::Fine => 2,
            }] += 1;
        }
        all
    }

    pub fn is_fixed(&self, key: &str) -> bool {
        self.fix_row(key).is_some_and(|row| row.on == Some(true))
    }

    /// `id` is one of the catalogue, or a setting of a game that was looked at.
    pub fn row(&self, id: &str) -> &Row {
        &self.rows[id]
    }

    /// The tweaks of the page.
    pub fn rows(&self) -> Vec<&Tweak> {
        match &self.only {
            Some(id) => self.tweaks.iter().filter(|t| t.id == *id).collect(),
            None => self.shown(self.tab),
        }
    }

    pub fn shown(&self, tab: Tab) -> Vec<&Tweak> {
        self.tweaks.iter().filter(|t| tab.has(t) && self.is_seen(t)).collect()
    }

    /// A retired one is only for who has it, to undo it.
    fn is_seen(&self, t: &Tweak) -> bool {
        let row = self.row(&t.id);
        !t.retired || (t.reversible && (row.on == Some(true) || row.busy))
    }

    pub fn recommended_left(&self) -> usize {
        self.left().count()
    }

    fn left(&self) -> impl Iterator<Item = &Tweak> {
        self.tweaks.iter().filter(|t| {
            let row = self.row(&t.id);
            is_recommended(t) && row.on == Some(false) && !row.busy
        })
    }

    /// What the first page says. `None`: Windows has not answered yet.
    pub fn matter(&self) -> Option<Matter> {
        if self.play.session().on().is_some() {
            return Some(Matter::Session);
        }
        let points = self.check.report().map(|report| &report.points[..]).unwrap_or_default();
        let is_risk = |point: &&Point| point.level == Level::Risk && !self.is_fixed(&point.key);
        let risks = points.iter().filter(is_risk).count();
        if risks > 0 {
            return Some(Matter::Risks(risks));
        }
        if !STORE && self.tweaks.iter().all(|t| self.row(&t.id).on.is_none()) {
            return None;
        }
        let undone = self.undone();
        if !undone.is_empty() {
            return Some(Matter::Undone(undone));
        }
        if let Some(disk) = self.home.pulse().disk.filter(|disk| disk.is_low()) {
            return Some(Matter::LowDisk(disk));
        }
        Some(match self.recommended_left() {
            0 if self.check.report().is_none() => Matter::NotLooked,
            0 => Matter::Fine,
            left => Matter::Missing(left),
        })
    }

    /// The tweaks that the person left on and are off now: an update of Windows does that.
    fn undone(&self) -> Vec<String> {
        let was_on = |t: &&Tweak| {
            let own = self.entries.iter().filter(|entry| entry.id == t.id && entry.ok);
            own.max_by(|a, b| a.time.cmp(&b.time)).is_some_and(|last| last.action == "apply")
        };
        let is_off = |t: &&Tweak| {
            let row = self.row(&t.id);
            !t.retired && t.reversible && row.on == Some(false) && !row.busy
        };
        self.tweaks.iter().filter(is_off).filter(was_on).map(|t| t.id.clone()).collect()
    }

    pub fn suggestions(&self) -> Vec<Suggestion> {
        const MOST: usize = 8;
        let wanted = plain(self.wanted.trim());
        if wanted.is_empty() {
            return Vec::new();
        }
        let has = |text: &str| plain(text).contains(&wanted);
        // a whole sentence finds something too, after what has all of it: what matters are its longer words
        let words: Vec<&str> = wanted.split(' ').filter(|word| word.chars().count() > 3).collect();
        let is_word = |text: &str| plain(text).split(' ').any(|own| words.contains(&own));
        let of = |spot| Area::of(spot).map_or_else(String::new, |area| self.t(area.name()));
        let place = |name: &str, spot| Suggestion {
            text: self.t(name),
            place: of(spot),
            target: Target::Spot(spot),
        };
        let is_goal = |goal: &Goal| {
            has(&self.t(goal.name()))
                || goal.words().split(' ').any(|word| plain(word).starts_with(&wanted))
        };
        let goal = |goal: Goal| place(goal.name(), goal.spot());
        let goals = Goal::shown().iter().copied().filter(is_goal).map(goal);
        let areas = Area::shown().iter().map(|area| place(area.name(), area.first()));
        let pages = areas.filter(|found| has(&found.text)).chain(goals.take(2));
        let parts = Area::shown().iter().flat_map(|area| area.parts());
        let parts = parts.filter(|(_, name)| !name.is_empty() && has(&self.t(name)));
        let pages = pages.chain(parts.map(|(spot, name)| place(name, *spot)));
        let seen = || self.tweaks.iter().filter(|t| self.is_seen(t));
        let in_name = |t: &Tweak| has(&self.words.of(&t.name)) || t.name.0.values().any(|n| has(n));
        let in_rest = |t: &Tweak| {
            has(&self.words.of(&t.summary)) || t.keywords.iter().any(|keyword| has(keyword))
        };
        let games = self.games.cards().unwrap_or_default().iter().filter(|card| has(&card.name));
        let games = games.map(|card| Suggestion {
            text: card.name.clone(),
            place: self.t(Area::Games.name()),
            target: Target::Game(card.id.clone()),
        });
        let names = seen().filter(|t| in_name(t));
        let rest = seen().filter(|t| !in_name(t) && in_rest(t));
        let tweaks = names.chain(rest).map(|t| Suggestion {
            text: self.words.of(&t.name),
            place: of(Spot::Optimize(Tab::of(t))),
            target: Target::Tweak(t.id.clone()),
        });
        let spots = spots::all().into_iter().map(|(name, more, spot)| (self.t(name), more, spot));
        let spots: Vec<_> = spots.collect();
        let spot = |(text, _, spot): &(String, &str, Spot)| Suggestion {
            text: text.clone(),
            place: of(*spot),
            target: Target::Spot(*spot),
        };
        let like = Goal::shown().iter().copied();
        let like = like.filter(|goal| is_word(&self.t(goal.name())) || is_word(goal.words()));
        let near = spots.iter().filter(|(name, more, _)| is_word(name) || is_word(more)).map(spot);
        let like = like.map(goal).chain(near);
        let spots = spots.iter().filter(|(name, more, _)| has(name) || has(more)).map(spot);
        let first = pages.chain(games.take(MOST / 2)).chain(spots.take(MOST / 2));
        // the same name twice cannot be told apart in the list
        let mut names = HashSet::new();
        let all = first.chain(tweaks).chain(like).filter(|found| names.insert(found.text.clone()));
        all.take(MOST).collect()
    }

    /// The newest first.
    pub fn history(&self) -> Vec<Day> {
        let mut days: Vec<Day> = Vec::new();
        let mut entries: Vec<&Entry> = self.entries.iter().rev().collect();
        entries.sort_by(|a, b| b.time.cmp(&a.time));
        let mut undone = HashSet::new();
        for entry in entries {
            let (date, time) = entry.time.split_once('T').unwrap_or((&entry.time, ""));
            let tweak = self.tweaks.iter().find(|t| t.id == entry.id);
            let applied = entry.action == "apply" && entry.ok;
            let can_undo = applied
                && self.is_reversible(&entry.id)
                && self.rows.get(&entry.id).is_some_and(|row| row.on == Some(true))
                && undone.insert(&entry.id);
            let line = Line {
                id: entry.id.clone(),
                time: time.get(..5).unwrap_or(time).into(),
                name: match tweak {
                    Some(t) => self.words.of(&t.name),
                    None if self.is_reversible(&entry.id) => self.name(&entry.id),
                    None if entry.text.is_empty() => entry.id.clone(),
                    None => self.t(&entry.text),
                },
                action: match entry.action.as_str() {
                    "revert" => "Deshecho",
                    "install" => "Instalado",
                    "upgrade" => "Actualizado",
                    "uninstall" => "Desinstalado",
                    "leftovers" => "Restos borrados",
                    "restore" => "Recuperado",
                    "repair" => "Reparado",
                    "dns" => "Cambiado",
                    "start" => "Empezada",
                    "stop" => "Terminada",
                    "ask" => "Enviado",
                    _ => "Aplicado",
                },
                ok: entry.ok,
                error: entry.error.as_deref().map(|error| self.t(error)),
                can_undo,
                changes: self.told(&entry.changes),
                sent: entry.sent.clone(),
            };
            match days.last_mut() {
                Some(day) if day.date == date => day.entries.push(line),
                _ => days.push(Day { date: date.into(), entries: vec![line] }),
            }
        }
        days
    }

    /// If the history was copied, since the person came to its page.
    pub fn copied(&self) -> Option<bool> {
        self.copied
    }

    /// To paste it when asking for help. Without the name of the folder of the person, that a path can have.
    fn history_text(&self) -> String {
        const MOST: usize = 200;
        let mut text = format!("OptiEleven {}\r\n", env!("CARGO_PKG_VERSION"));
        let mut left = MOST;
        for day in self.history() {
            if left == 0 {
                break;
            }
            text += &format!("\r\n{}\r\n", day.date);
            for line in day.entries.iter().take(left) {
                let what = self.t(if line.ok { line.action } else { "No se pudo" });
                text += &format!("{} · {} · {what}", line.time, line.name);
                if let Some(error) = &line.error {
                    text += &format!(" · {error}");
                }
                text += "\r\n";
            }
            left -= left.min(day.entries.len());
        }
        without_person(&text)
    }

    fn told(&self, changes: &[Change]) -> Vec<String> {
        let shown = if self.settings.details { changes } else { &[] };
        let one = |c: &Change| {
            let (what, before, after) = (self.t(&c.what), self.t(&c.before), self.t(&c.after));
            if before.is_empty() { what } else { format!("{what}: {before} → {after}") }
        };
        shown.iter().map(one).collect()
    }

    /// What a tweak changes in Windows, if the person wants to see it.
    pub fn technical(&self, t: &Tweak) -> Vec<String> {
        let all = if self.settings.details { t.technical() } else { Vec::new() };
        let start = |start: StartType| match start {
            StartType::Auto => "Automático",
            StartType::Delayed => "Automático (retrasado)",
            StartType::Manual => "Manual",
            StartType::Disabled => "Desactivado",
        };
        let one = |detail: Detail| match detail {
            Detail::Registry(text) => text,
            Detail::Service(name, how) => {
                self.with("Servicio {0}: {1}", &[&name, &self.t(start(how))])
            }
            Detail::Task(name) => self.with("Tarea {0}: desactivada", &[&name]),
            Detail::More => self.t("Y otros pasos, según tu PC."),
        };
        all.into_iter().map(one).collect()
    }

    fn name(&self, id: &str) -> String {
        if let Some((setting, program)) = setting_of(id) {
            let file = program.rsplit('\\').next().unwrap_or_default();
            let game = self.games.owner(id).unwrap_or(file);
            return self.with("{0}: {1}", &[game, &self.t(setting_words(setting)[0])]);
        }
        if let Some((_, name)) = startup_of(id) {
            let name = self.opening_name(id, name);
            return self.with("«{0}» ya no se abre con Windows", &[&name]);
        }
        self.find(id).map_or_else(|| id.into(), |t| self.words.of(&t.name))
    }

    /// The name that the page shows, or the one in Windows when it has not been read.
    fn opening_name(&self, id: &str, name: &str) -> String {
        let mut all = self.openings.iter().flatten();
        let found = all.find(|one| opening_id(one) == id);
        found.map_or_else(|| clean(name), |one| one.opens.title.clone())
    }

    fn is_reversible(&self, id: &str) -> bool {
        setting_of(id).is_some()
            || startup_of(id).is_some()
            || self.find(id).is_some_and(|t| t.reversible)
    }

    fn find(&self, id: &str) -> Option<&Tweak> {
        self.tweaks.iter().find(|t| t.id == id)
    }

    // ---------- what happens

    pub fn update(&mut self, message: Message) -> Vec<Order> {
        let mut orders = self.take(message);
        // there are many ways out of the first page
        let is_seen = self.page == Page::Home && self.home.is_entered();
        orders.extend(self.home.seen(is_seen).map(|on| Order::Hand(HandOrder::Pulse(on))));
        orders
    }

    fn take(&mut self, message: Message) -> Vec<Order> {
        match message {
            Message::Read(states) => {
                for (id, on) in states {
                    // one that is being changed says how it is when it ends
                    if let Some(row) = self.rows.get_mut(&id).filter(|row| !row.busy) {
                        row.on = on;
                    }
                }
            }
            Message::HistoryRead(entries) => {
                self.entries = entries;
                return self.look_at_new();
            }
            Message::WentToAi { text, went } => {
                return vec![Order::Note(Box::new(Entry {
                    time: time::now(),
                    source: "ai".into(),
                    action: "ask".into(),
                    id: "ai".into(),
                    text: "Informe para la IA".into(),
                    ok: went,
                    sent: Some(text),
                    ..Entry::default()
                }))];
            }
            Message::SeeSent(text) => self.dialog = Some(Dialog::Sent(text)),
            Message::Admin(event) => return self.heard(event),
            Message::AdminGone(gone) => return self.gone(gone),
            Message::Home(message) => return self.of_home(message),
            Message::Profile(message) => return self.of_profile(message),
            Message::Sheet(message) => return self.of_sheet(message),
            Message::Tray(message) => return self.of_tray(message),
            // the Store does it
            Message::Updates(_) if STORE => {}
            Message::Updates(message) => {
                let all = self.updates.update(message);
                return do_updates(all);
            }
            Message::Small => {
                self.home.enter();
                let clean = self.clean.enter();
                let mut orders = self.do_clean(clean);
                let play = self.play.enter_small();
                orders.extend(self.do_play(play));
                orders.extend(do_boost(self.boost.enter()));
                return orders;
            }
            Message::Boost(message) => {
                let tools = message == BoostMessage::Tab(BoostTab::Tools);
                let mut orders = do_boost(self.boost.update(message));
                if tools {
                    orders.extend(self.enter(Page::Tools));
                }
                return orders;
            }
            Message::Place(spot) => return self.go_to(spot),
            Message::Part(spot) if spot.page() == self.page => {
                self.only = None;
                return self.show(spot);
            }
            Message::Part(spot) => return self.go_to(spot),
            Message::Step(step) => {
                let Some(spot) = step.spot() else {
                    return self.update(Message::ApplyAll);
                };
                let orders = self.go_to(spot);
                self.guide.go(step);
                return orders;
            }
            Message::Point if self.point == Restore::Making => {}
            Message::Point => {
                self.point = Restore::Making;
                let ids = vec![restore::ID.to_string()];
                return self.line_up(Job { ids, mode: Mode::Apply, request: Some(Request::Point) });
            }
            Message::Details(on) => {
                self.settings.details = on;
                return self.save();
            }
            Message::Games(message) => return self.of_games(message),
            Message::Files(message) => return self.of_files(message),
            Message::Check(message) => return self.of_check(message),
            Message::Clean(message) => return self.of_clean(message),
            Message::Space(message) => return self.of_space(message),
            Message::Programs(message) => return self.of_programs(message),
            Message::Repair(message) => return self.of_repairs(message),
            Message::Tools(message) => return self.of_tools(message),
            Message::Play(message) => return self.of_play(message),
            Message::Open(place) => return vec![Order::Check(CheckOrder::Open(place))],
            Message::Browse(page) => return vec![Order::Check(CheckOrder::Browse(page.url()))],
            Message::Openings(all) => {
                for one in &all {
                    let row = self.rows.entry(opening_id(one)).or_default();
                    if !row.busy {
                        row.on = Some(!one.opens.on);
                    }
                }
                self.openings = Some(all);
            }
            Message::Go(page) => {
                self.copied = None;
                self.page = page;
                self.only = None;
                self.guide.leave();
                let left = self.repairs.leave();
                let mut orders = self.do_repairs(left);
                orders.extend(do_tools(self.tools.leave()));
                orders.extend(self.enter(page));
                return orders;
            }
            Message::Pick(tab) => {
                self.tab = tab;
                self.only = None;
                return self.look_at_openings();
            }
            Message::Search(text) => {
                if !self.suggestions().iter().any(|found| found.is(&text)) {
                    self.wanted.clone_from(&text);
                }
                self.search = text;
            }
            Message::Chosen(text) => return self.choose(&text),
            Message::Switch(id, on) => return self.switch(id, on),
            Message::ApplyAll => {
                let ids = self.left().map(|t| t.id.clone()).collect();
                self.offer(ids);
            }
            Message::Yes => return self.yes(),
            Message::No => {
                if matches!(self.dialog.take(), Some(Dialog::NoPoint { .. })) {
                    self.asked = None;
                    return self.stop_all(None).1;
                }
                self.asked = None;
            }
            Message::UndoNotice => {
                let undo = self.notice.take().and_then(|notice| notice.undo);
                if let Some((ids, on)) = undo {
                    return self.start(Job::new(ids, on));
                }
            }
            Message::CloseNotice => self.notice = None,
            Message::UndoEntry(id) => return self.switch(id, false),
            Message::CopyHistory => {
                return vec![Order::Hand(HandOrder::CopyHistory(self.history_text()))];
            }
            Message::HistoryCopied(done) => self.copied = Some(done),
            Message::Theme(theme) => {
                self.settings.theme = theme;
                return self.save();
            }
            Message::Accent(accent) => {
                self.settings.accent = accent;
                return self.save();
            }
            Message::Language(code) => {
                self.words = Rc::new(Words::new(&code));
                self.settings.language = Some(code);
                // it was written in the other language
                self.notice = None;
                return self.save();
            }
        }
        Vec::new()
    }

    fn enter(&mut self, page: Page) -> Vec<Order> {
        match page {
            Page::Home => {
                self.home.enter();
                let mut orders = wrap(self.games.enter_home());
                let more = self.play.look();
                orders.extend(self.do_play(more));
                orders.extend(self.measure_once());
                orders
            }
            Page::Slow => {
                let mut orders = self.measure_once();
                orders.push(Order::Hand(HandOrder::Openings));
                orders
            }
            Page::Games => {
                let mut orders = wrap(self.games.enter());
                let more = self.play.enter();
                orders.extend(self.do_play(more));
                orders
            }
            Page::Optimize => self.look_at_openings(),
            Page::Clean => {
                let orders = self.clean.enter();
                self.do_clean(orders)
            }
            Page::Programs => {
                let orders = self.programs.enter();
                self.do_programs(orders)
            }
            Page::Repair => {
                let orders = self.repairs.enter();
                self.do_repairs(orders)
            }
            Page::Tools => {
                let mut orders = do_tools(self.tools.enter(self.tools_on()));
                // without the icon nothing of this works
                orders.push(Order::Hand(HandOrder::Tray(TrayWork::Look)));
                orders
            }
            // what was found goes first
            Page::Check => self.of_sheet(SheetMessage::Show(false)),
            Page::Settings if STORE => vec![Order::Hand(HandOrder::Tray(TrayWork::Look))],
            Page::Settings => vec![
                Order::Hand(HandOrder::Tray(TrayWork::Look)),
                Order::Hand(HandOrder::Update(UpdateWork::LookAround)),
            ],
            Page::Files | Page::History => Vec::new(),
        }
    }

    /// Shows these before they are applied.
    fn offer(&mut self, ids: Vec<String>) {
        if !ids.is_empty() {
            let restart = ids.iter().any(|id| self.find(id).is_some_and(|t| t.reboot));
            let names = ids.iter().map(|id| self.name(id)).collect();
            self.dialog = Some(Dialog::Several { names, restart });
            self.asked = Some(Job::new(ids, true));
        }
    }

    fn of_sheet(&mut self, message: SheetMessage) -> Vec<Order> {
        let work = self.parts.update(message, &self.words);
        work.into_iter().map(|work| Order::Hand(HandOrder::Sheet(work))).collect()
    }

    fn of_tray(&mut self, message: TrayMessage) -> Vec<Order> {
        let work = match message {
            TrayMessage::Starts(on) => {
                if self.tray.heard(on) {
                    let text = self.t("No se pudo cambiar el inicio con Windows.");
                    self.notice = Some(Notice { text, undo: None });
                }
                return Vec::new();
            }
            TrayMessage::Start(on) => {
                self.tray.want(on);
                TrayWork::Start(on)
            }
            TrayMessage::LowMemory(on) => {
                self.settings.low_memory = on;
                return self.save();
            }
            TrayMessage::Keys(on) => {
                self.settings.keys = on;
                return self.save();
            }
            TrayMessage::Small => TrayWork::Small,
            TrayMessage::Whole => TrayWork::Whole,
            TrayMessage::At(spot) => TrayWork::At(spot),
        };
        vec![Order::Hand(HandOrder::Tray(work))]
    }

    fn tools_on(&self) -> On {
        On { popups: self.settings.popups, defaults: self.settings.defaults }
    }

    fn of_tools(&mut self, message: ToolMessage) -> Vec<Order> {
        let mut orders = Vec::new();
        let kept = match message {
            ToolMessage::Bar(on) => Some((&mut self.settings.bar, on)),
            ToolMessage::Meter(on) => Some((&mut self.settings.meter, on)),
            ToolMessage::MeterFps(on) => Some((&mut self.settings.meter_fps, on)),
            ToolMessage::WatchPopups(on) => Some((&mut self.settings.popups, on)),
            ToolMessage::WatchDefaults(on) => Some((&mut self.settings.defaults, on)),
            _ => None,
        };
        if let Some((kept, on)) = kept {
            *kept = on;
            orders = self.save();
        }
        if let ToolMessage::MeterCorner(corner) = message {
            self.settings.meter_corner = corner;
            orders = self.save();
        }
        if let ToolMessage::Failed(tool) = message {
            let name = self.t(tools::words(tool)[0]);
            let text = self.with("No se pudo abrir: {0}", &[&name]);
            self.notice = Some(Notice { text, undo: None });
        }
        orders.extend(do_tools(self.tools.update(message, self.tools_on())));
        orders
    }

    fn of_profile(&mut self, message: ProfileMessage) -> Vec<Order> {
        let work = |work| vec![Order::Hand(HandOrder::Profile(work))];
        let is_on = |t: &&Tweak, on: bool| self.row(&t.id).on == Some(on) && !t.retired;
        let text = match message {
            ProfileMessage::Save => {
                let on = self.tweaks.iter().filter(|t| is_on(t, true));
                let ids: Vec<String> = on.map(|t| t.id.clone()).collect();
                if !ids.is_empty() {
                    return work(ProfileWork::Save(ids));
                }
                self.t("Todavía no tienes ningún ajuste activado.")
            }
            ProfileMessage::Load => return work(ProfileWork::Load),
            ProfileMessage::Folder => return work(ProfileWork::Folder),
            ProfileMessage::Saved(Ok(name)) => self.with("Perfil guardado: {0}", &[&name]),
            ProfileMessage::Saved(Err(why)) | ProfileMessage::Loaded(Err(why)) => self.t(&why),
            ProfileMessage::Loaded(Ok(ids)) => {
                // what has no way back is not for a list
                let off = self.tweaks.iter().filter(|t| is_on(t, false) && t.reversible);
                let left: Vec<String> =
                    off.map(|t| t.id.clone()).filter(|id| ids.contains(id)).collect();
                if !left.is_empty() {
                    self.offer(left);
                    return Vec::new();
                }
                self.t("Ya tienes todo lo de ese perfil.")
            }
        };
        self.notice = Some(Notice { text, undo: None });
        Vec::new()
    }

    fn of_home(&mut self, message: HomeMessage) -> Vec<Order> {
        match message {
            HomeMessage::Now(pulse) => {
                self.home.heard(pulse);
                Vec::new()
            }
            HomeMessage::Check => {
                let mut orders = self.update(Message::Go(Page::Check));
                orders.extend(self.of_check(CheckMessage::Start));
                orders
            }
            HomeMessage::Again => self.start(Job::new(self.undone(), true)),
            HomeMessage::Game => {
                let last = self.games.last().map(|card| card.id.clone());
                last.map_or_else(Vec::new, |id| self.open_game(id))
            }
        }
    }

    fn open_game(&mut self, id: String) -> Vec<Order> {
        let mut orders = self.update(Message::Go(Page::Games));
        orders.extend(self.of_games(GameMessage::Open(id)));
        orders
    }

    fn of_play(&mut self, message: PlayMessage) -> Vec<Order> {
        if message == PlayMessage::Forget {
            self.dialog = Some(Dialog::ForgetMeasures);
            return Vec::new();
        }
        // it is waiting for another change to end: there is nothing to stop
        let is_waiting = |job: &Job| job.request == Some(Request::Measure);
        if message == PlayMessage::Cancel && self.waiting.iter().any(is_waiting) {
            self.waiting.retain(|job| !is_waiting(job));
            self.play.update(message, 0);
            let orders = self.play.stopped(&Request::Measure, None);
            return self.do_play(orders);
        }
        let message = match message {
            PlayMessage::Closed(Err(why)) => PlayMessage::Closed(Err(self.t(&why))),
            PlayMessage::Opened(all) => PlayMessage::Opened(
                all.iter().map(|name| self.with("No se pudo abrir {0}.", &[name])).collect(),
            ),
            other => other,
        };
        let orders = self.play.update(message, self.count_on());
        self.do_play(orders)
    }

    /// The tweaks of the list that are on.
    fn count_on(&self) -> u32 {
        let is_on = |t: &&Tweak| self.rows.get(&t.id).is_some_and(|row| row.on == Some(true));
        self.tweaks.iter().filter(is_on).count() as u32
    }

    fn do_play(&mut self, orders: Vec<PlayOrder>) -> Vec<Order> {
        let mut all = Vec::new();
        for order in orders {
            match order {
                PlayOrder::Work(work) => all.push(Order::Hand(HandOrder::Play(work))),
                PlayOrder::Ask(id, request) => {
                    let job =
                        Job { ids: vec![id.into()], mode: Mode::Apply, request: Some(request) };
                    all.extend(self.line_up(job));
                }
                PlayOrder::Stop => all.push(Order::Send(Request::Stop)),
                PlayOrder::Save(picks) => {
                    self.settings.session = Some(picks);
                    all.extend(self.save());
                }
            }
        }
        all
    }

    fn of_repairs(&mut self, message: RepairMessage) -> Vec<Order> {
        // these have something that the person has to know before
        if let RepairMessage::Run(one @ (Repair::Network | Repair::Updates | Repair::Icons)) =
            message
        {
            let is_free = !matches!(self.repairs.state(one), repair::State::Doing(_));
            self.dialog = is_free.then_some(Dialog::Repair(one));
            return Vec::new();
        }
        let message = match message {
            RepairMessage::Ended(one, Err(why)) => {
                RepairMessage::Ended(one, Err(self.explained(&why)))
            }
            RepairMessage::SpeedEnded(Err(why)) => RepairMessage::SpeedEnded(Err(self.t(&why))),
            other => other,
        };
        let orders = self.repairs.update(message);
        self.do_repairs(orders)
    }

    fn do_repairs(&mut self, orders: Vec<RepairOrder>) -> Vec<Order> {
        let mut all = Vec::new();
        for order in orders {
            match order {
                RepairOrder::Work(work) => all.push(Order::Hand(HandOrder::Repair(work))),
                RepairOrder::Ask(id, request) => {
                    let job = Job { ids: vec![id], mode: Mode::Apply, request: Some(request) };
                    all.extend(self.line_up(job));
                }
                RepairOrder::Restart => self.restart = true,
            }
        }
        all
    }

    /// What failed, to paste it somewhere. It has no folders, and not the name of the PC nor of the person.
    pub fn crashes_text(&self) -> String {
        let Some(Some(report)) = self.repairs.crashes() else { return String::new() };
        let mut lines = vec![format!("OptiEleven: {}", self.t("fallos de los últimos 30 días"))];
        lines.extend(report.rows.iter().map(|row| {
            let [title, text] = self.crash(row);
            format!("{title} x{}, {}: {text}", row.count, row.date(report.ahead))
        }));
        lines.join("\r\n")
    }

    /// The name of what failed and what it means.
    pub fn crash(&self, row: &Crash) -> [String; 2] {
        let filled = |(text, hole): (&str, Option<String>)| match hole {
            Some(hole) => self.with(text, &[&hole]),
            None => self.t(text),
        };
        let told = repair::tell(row);
        [told.title.map_or_else(|| row.name.clone(), filled), filled(told.text)]
    }

    fn of_clean(&mut self, message: CleanMessage) -> Vec<Order> {
        if message == CleanMessage::Start && self.clean.empties_bin() {
            self.dialog = self.clean.can_start().then_some(Dialog::EmptyBin);
            return Vec::new();
        }
        let orders = self.clean.update(message);
        self.do_clean(orders)
    }

    fn of_space(&mut self, message: SpaceMessage) -> Vec<Order> {
        let things = match &message {
            SpaceMessage::Recycle => self.space.picked(),
            SpaceMessage::RecycleOne(thing) => vec![thing.clone()],
            _ => Vec::new(),
        };
        if !things.is_empty() && !self.space.is_working() {
            self.dialog = Some(Dialog::Recycle(things));
        }
        let ended = message == SpaceMessage::RecycleEnded;
        let junk = message == SpaceMessage::Tab(CleanTab::Junk);
        let mut orders = hand(self.space.update(message));
        if ended && self.space.gone() > 0 {
            let bytes = size(self.space.gone(), self.words.language());
            let text = self.with("{0} en la Papelera. Se liberan al vaciarla.", &[&bytes]);
            self.notice = Some(Notice { text, undo: None });
        }
        if junk {
            let more = self.clean.enter();
            orders.extend(self.do_clean(more));
        }
        orders
    }

    fn of_programs(&mut self, message: ProgramMessage) -> Vec<Order> {
        match &message {
            ProgramMessage::Uninstall(id) => {
                let one = self.programs.find(id);
                self.dialog = one.map(|one| Dialog::Uninstall {
                    id: one.id.clone(),
                    name: one.name.clone(),
                    is_a_part: matches!(&one.origin, Origin::Program(it) if it.is_a_part()),
                    is_app: matches!(one.origin, Origin::Store(_)),
                });
                return Vec::new();
            }
            ProgramMessage::Forget(copy) => {
                let one = self.programs.copies().iter().find(|(_, one)| one.id == *copy);
                self.dialog = one.map(|(_, one)| Dialog::Forget {
                    copy: copy.clone(),
                    name: one.program.clone(),
                });
                return Vec::new();
            }
            _ => {}
        }
        if let ProgramMessage::Carried(Some(ended)) = &message {
            let text = match ended {
                Ok(name) => {
                    self.with("Instalador guardado: {0}. Llévalo al otro PC y ábrelo.", &[name])
                }
                Err(why) => self.explained(why),
            };
            self.notice = Some(Notice { text, undo: None });
        }
        let message = self.in_our_words(message);
        let orders = self.programs.update(message);
        self.do_programs(orders)
    }

    /// Why something could not be done, in the language of the person.
    fn in_our_words(&self, message: ProgramMessage) -> ProgramMessage {
        let say = |why: String| self.explained(&why);
        match message {
            ProgramMessage::Has(all) => ProgramMessage::Has(all.map_err(say)),
            ProgramMessage::Updates(all) => ProgramMessage::Updates(all.map_err(say)),
            ProgramMessage::Changed(id, why) => ProgramMessage::Changed(id, why.map(say)),
            ProgramMessage::Uninstalled(ended) => ProgramMessage::Uninstalled(ended.map_err(say)),
            ProgramMessage::Took(at, why) => ProgramMessage::Took(at, why.map(say)),
            ProgramMessage::CopyEnded(copy, why) => ProgramMessage::CopyEnded(copy, why.map(say)),
            other => other,
        }
    }

    fn do_programs(&mut self, orders: Vec<ProgramOrder>) -> Vec<Order> {
        let mut all = Vec::new();
        for order in orders {
            match order {
                ProgramOrder::Work(work) => all.push(Order::Hand(HandOrder::Program(work))),
                ProgramOrder::Ask(id, request) => {
                    let job = Job { ids: vec![id], mode: Mode::Apply, request: Some(request) };
                    all.extend(self.line_up(job));
                }
                ProgramOrder::Restart => self.restart = true,
            }
        }
        all
    }

    /// Each line can have what it is about before the reason: `C:\App: Está en uso.`
    fn explained(&self, error: &str) -> String {
        let line = |line: &str| match line.rsplit_once(": ") {
            // of winget
            _ if line.starts_with("0x") => self.with("Error (código {0})", &[line]),
            Some((what, why)) if !self.words.has(line) => format!("{what}: {}", self.t(why)),
            _ => self.t(line),
        };
        error.lines().map(line).collect::<Vec<_>>().join("\n")
    }

    fn do_clean(&mut self, orders: Vec<CleanOrder>) -> Vec<Order> {
        let mut all = Vec::new();
        for order in orders {
            match order {
                CleanOrder::Measure => all.push(Order::Hand(HandOrder::Measure)),
                CleanOrder::Person(junk) => all.push(Order::Hand(HandOrder::Clean(junk))),
                CleanOrder::Windows(junk) => {
                    let ids = junk.iter().map(|junk| junk.id()).collect();
                    let request = Some(Request::Clean { junk });
                    all.extend(self.line_up(Job { ids, mode: Mode::Apply, request }));
                }
            }
        }
        all
    }

    /// Each time that the person goes there: another program may have changed it.
    fn look_at_openings(&self) -> Vec<Order> {
        let is_there = self.page == Page::Optimize && self.tab == Tab::Startup;
        if is_there { vec![Order::Hand(HandOrder::Openings)] } else { Vec::new() }
    }

    /// The programs of the history that stopped opening with Windows: only Windows knows if they are still so.
    fn look_at_new(&mut self) -> Vec<Order> {
        let ids = self.entries.iter().map(|entry| &entry.id).filter(|id| startup_of(id).is_some());
        let mut new: Vec<String> = ids.filter(|id| !self.rows.contains_key(*id)).cloned().collect();
        new.sort();
        new.dedup();
        self.rows.extend(new.iter().map(|id| (id.clone(), Row::default())));
        if new.is_empty() { Vec::new() } else { vec![Order::Read(new)] }
    }

    fn save(&self) -> Vec<Order> {
        vec![Order::Save(self.settings.clone())]
    }

    fn go_to(&mut self, spot: Spot) -> Vec<Order> {
        let mut orders = self.update(Message::Go(spot.page()));
        orders.extend(self.show(spot));
        orders
    }

    /// The first page and the guide say how much can be deleted: they look only if nobody has.
    fn measure_once(&mut self) -> Vec<Order> {
        if !self.clean.is_measuring() {
            return Vec::new();
        }
        let orders = self.clean.enter();
        self.do_clean(orders)
    }

    /// That part of the page where the person is.
    fn show(&mut self, spot: Spot) -> Vec<Order> {
        self.update(match spot {
            Spot::Parts => Message::Sheet(SheetMessage::Show(true)),
            Spot::In(Page::Check) => Message::Sheet(SheetMessage::Show(false)),
            Spot::In(_) => return Vec::new(),
            Spot::Games(tab) => Message::Play(PlayMessage::Tab(tab)),
            Spot::Repair(tab) => Message::Repair(RepairMessage::Tab(tab)),
            Spot::Clean(tab) => Message::Space(SpaceMessage::Tab(tab)),
            Spot::Tools(tab) => Message::Tools(ToolMessage::Tab(tab)),
            Spot::Optimize(tab) => Message::Pick(tab),
            Spot::Programs(tab) => Message::Programs(ProgramMessage::Tab(tab)),
        })
    }

    fn choose(&mut self, text: &str) -> Vec<Order> {
        let mut all = self.suggestions();
        // whoever writes fast presses Enter before the last letters have come
        if !text.is_empty() && text != self.wanted && !all.iter().any(|found| found.is(text)) {
            text.clone_into(&mut self.wanted);
            text.clone_into(&mut self.search);
            all = self.suggestions();
        }
        if all.is_empty() {
            return Vec::new();
        }
        let found = all.swap_remove(all.iter().position(|found| found.is(text)).unwrap_or(0));
        self.search.clear();
        self.wanted.clear();
        match found.target {
            Target::Spot(spot) => self.go_to(spot),
            Target::Tweak(id) => {
                let tab = self.tweaks.iter().find(|t| t.id == id).map_or(Tab::Recommended, Tab::of);
                let orders = self.go_to(Spot::Optimize(tab));
                self.only = Some(id);
                orders
            }
            Target::Game(id) => self.open_game(id),
        }
    }

    fn of_files(&mut self, message: FileMessage) -> Vec<Order> {
        if message == FileMessage::NotNow {
            self.settings.virustotal = Some(false);
            return self.save();
        }
        if message == FileMessage::WantKey {
            self.page = Page::Files;
            self.settings.virustotal = None;
            return self.save();
        }
        self.files.update(message).into_iter().map(Order::Files).collect()
    }

    /// The card that offers to add a key: only while it helps.
    pub fn offers_key(&self) -> bool {
        self.files.wants_key() && self.settings.virustotal != Some(false)
    }

    fn of_check(&mut self, mut message: CheckMessage) -> Vec<Order> {
        let is_read = matches!(message, CheckMessage::Read { .. });
        match &mut message {
            // what was fixed is looked at again
            CheckMessage::Start if !self.check.is_looking() => {
                self.rows.retain(|id, row| defender_of(id).is_none() || row.busy);
                for (_, row) in self.rows.iter_mut().filter(|(id, _)| startup_of(id).is_some()) {
                    row.problem = None;
                }
            }
            CheckMessage::Read { facts, .. } => facts.tweaks = self.left().count(),
            CheckMessage::Fix(key) => return self.fix(key),
            CheckMessage::Explain => return self.talk(String::new()),
            CheckMessage::Entered(question) => {
                self.check.update(CheckMessage::Typing(std::mem::take(question)));
                return self.of_check(CheckMessage::Ask);
            }
            CheckMessage::Ask => {
                let question = self.check.question().trim().to_string();
                return if question.is_empty() { Vec::new() } else { self.talk(question) };
            }
            // there the history has no page
            CheckMessage::SeeSent if STORE => {
                let last = self.entries.iter().rev().find_map(|entry| entry.sent.clone());
                self.dialog = last.map(Dialog::Sent);
                return Vec::new();
            }
            CheckMessage::SeeSent => return self.update(Message::Go(Page::History)),
            CheckMessage::Copy => {
                let text = self.check.pasted(&self.words);
                return text.into_iter().map(|text| Order::Check(CheckOrder::Copy(text))).collect();
            }
            CheckMessage::WantKey => {
                self.page = Page::Check;
                self.of_sheet(SheetMessage::Show(false));
            }
            CheckMessage::Model(model) => {
                self.settings.model = *model;
                return self.save();
            }
            CheckMessage::Forbid => {
                self.settings.ai = None;
                return self.save();
            }
            _ => {}
        }
        let orders = self.check.update(message);
        // what the check finds is not fixed, whatever was known before
        let found = self.check.report().into_iter().flat_map(|report| &report.points);
        let found = found.filter_map(|point| fix_id(point.fix.as_ref()?));
        if is_read {
            for id in found {
                let row = self.rows.entry(id).or_default();
                row.on = if row.busy { row.on } else { Some(false) };
            }
        }
        orders.into_iter().map(Order::Check).collect()
    }

    /// Whether something went to the AI from this PC: then the history has it.
    pub fn has_sent(&self) -> bool {
        self.entries.iter().any(|entry| entry.sent.is_some())
    }

    /// The first time, the person reads what kind of things go out and says yes.
    fn talk(&mut self, question: String) -> Vec<Order> {
        let Some(text) = self.check.sent(&self.words, &question) else { return Vec::new() };
        if self.settings.ai == Some(true) {
            return vec![Order::Check(self.check.say(question, text, self.settings.model))];
        }
        self.dialog = Some(Dialog::AskAi { question, text });
        Vec::new()
    }

    fn fix(&mut self, key: &str) -> Vec<Order> {
        let Some(fix) = self.check.fix(key).cloned() else { return Vec::new() };
        if let Some(id) = fix_id(&fix) {
            self.rows.entry(id.clone()).or_default();
            return self.start(Job::new(vec![id], true));
        }
        match fix {
            Fix::Open(place) => vec![Order::Check(CheckOrder::Open(place))],
            Fix::Site(maker) => vec![Order::Check(CheckOrder::Site(maker))],
            Fix::File(path) => {
                self.page = Page::Files;
                self.of_files(FileMessage::Picked(Some(path)))
            }
            Fix::Tweaks => {
                (self.page, self.tab, self.only) = (Page::Optimize, Tab::Recommended, None);
                Vec::new()
            }
            Fix::Openings => {
                (self.page, self.tab, self.only) = (Page::Optimize, Tab::Startup, None);
                self.look_at_openings()
            }
            Fix::Steps(_) | Fix::Defender(_) | Fix::Startup { .. } => Vec::new(),
        }
    }

    fn of_games(&mut self, message: GameMessage) -> Vec<Order> {
        let mut orders = Vec::new();
        match &message {
            GameMessage::Looked { exe: Some(exe), now, .. } => {
                for setting in GAME_SETTINGS {
                    let on = match setting {
                        Setting::Gpu => now.gpu,
                        Setting::Screen => now.screen,
                        Setting::Priority => now.priority,
                    };
                    let row = self.rows.entry(setting_id(setting, exe)).or_default();
                    if !row.busy {
                        row.on = on;
                    }
                }
            }
            GameMessage::Set { id, on, error } => {
                let error = error.as_deref().map(|error| self.t(error));
                let wanted = self.rows.get(id).and_then(|row| row.wanted);
                if let (None, Some(wanted)) = (&error, wanted) {
                    let text = if wanted { "Aplicado: {0}" } else { "Deshecho: {0}" };
                    let text = self.with(text, &[&self.name(id)]);
                    self.notice = Some(Notice { text, undo: Some((vec![id.clone()], !wanted)) });
                }
                let row = self.rows.entry(id.clone()).or_default();
                *row = Row { on: on.or(row.on), problem: error, ..Row::default() };
                orders.push(Order::ReadHistory);
            }
            GameMessage::Open(_) => {
                self.play.update(PlayMessage::Tab(GameTab::Mine), 0);
            }
            GameMessage::Added(Ok(id)) => return self.of_games(GameMessage::Open(id.clone())),
            GameMessage::Added(Err(why)) => {
                self.notice = Some(Notice { text: self.t(why), undo: None });
            }
            GameMessage::Allow(yes) => {
                self.settings.steam = Some(*yes);
                orders = self.save();
            }
            _ => {}
        }
        orders.extend(wrap(self.games.update(message)));
        orders
    }

    fn switch(&mut self, id: String, on: bool) -> Vec<Order> {
        let t = self.find(&id);
        let Some(row) = self.rows.get(&id) else { return Vec::new() };
        if row.busy || row.on == Some(on) {
            return Vec::new();
        }
        let name = self.name(&id);
        let dialog = if on && t.is_some_and(|t| !t.reversible) {
            Some(Dialog::NoWayBack { name })
        } else if on && t.is_some_and(|t| t.reboot) {
            Some(Dialog::Restart { name })
        } else {
            None
        };
        let job = Job::new(vec![id], on);
        if dialog.is_some() {
            self.dialog = dialog;
            self.asked = Some(job);
            return Vec::new();
        }
        self.start(job)
    }

    fn yes(&mut self) -> Vec<Order> {
        match self.dialog.take() {
            Some(Dialog::NoPoint { .. }) => vec![Order::Send(Request::GoOnWithoutPoint)],
            Some(Dialog::EmptyBin) => {
                let orders = self.clean.update(CleanMessage::Start);
                self.do_clean(orders)
            }
            Some(Dialog::Recycle(things)) => hand(self.space.recycle(things)),
            Some(Dialog::Repair(one)) => {
                let orders = self.repairs.update(RepairMessage::Run(one));
                self.do_repairs(orders)
            }
            Some(Dialog::ForgetMeasures) => {
                let orders = self.play.update(PlayMessage::Forget, 0);
                self.do_play(orders)
            }
            Some(Dialog::Uninstall { id, .. }) => {
                let orders = self.programs.update(ProgramMessage::Uninstall(id));
                self.do_programs(orders)
            }
            Some(Dialog::Forget { copy, .. }) => {
                let orders = self.programs.update(ProgramMessage::Forget(copy));
                self.do_programs(orders)
            }
            Some(Dialog::AskAi { question, text }) => {
                self.settings.ai = Some(true);
                let mut orders = self.save();
                let say = self.check.say(question, text, self.settings.model);
                orders.push(Order::Check(say));
                orders
            }
            Some(Dialog::Sent(_)) => Vec::new(),
            Some(_) => self.asked.take().map_or_else(Vec::new, |job| self.start(job)),
            None => Vec::new(),
        }
    }

    /// One after another: the second waits for the first.
    fn start(&mut self, mut job: Job) -> Vec<Order> {
        let on = job.mode == Mode::Apply;
        // since the question was asked, some may have changed
        job.ids.retain(|id| self.rows.get(id).is_some_and(|r| !r.busy && r.on != Some(on)));
        if job.ids.is_empty() {
            return Vec::new();
        }
        for id in &job.ids {
            let row = self.rows.get_mut(id).expect("checked above");
            *row = Row { on: row.on, busy: true, wanted: Some(on), problem: None };
        }
        self.notice = None;
        self.line_up(job)
    }

    /// For the administrator program, or for the person.
    fn line_up(&mut self, job: Job) -> Vec<Order> {
        if let Some((setting @ (Setting::Gpu | Setting::Screen), exe)) = setting_of(&job.ids[0]) {
            let on = job.mode == Mode::Apply;
            // of the person: no administrator, and it does not wait for one
            return vec![Order::Games(GameOrder::Set { exe: exe.into(), setting, on })];
        }
        if self.running.is_some() {
            self.waiting.push_back(job);
            return Vec::new();
        }
        self.run(job)
    }

    fn run(&mut self, job: Job) -> Vec<Order> {
        self.done.clear();
        self.failed = 0;
        self.steps = (job.request.is_none() && job.ids.len() > 1).then(|| self.steps_of(&job));
        let ids = job.ids.clone();
        let on = job.mode == Mode::Apply;
        let request = match job.mode {
            _ if let Some(request) = &job.request => request.clone(),
            _ if let Some(job) = defender_of(&ids[0]) => Request::Defender { job },
            _ if let Some((from, name)) = startup_of(&ids[0]) => {
                Request::Startup { from, name: name.into(), off: on }
            }
            _ if ids[0].starts_with(PRIORITY) => {
                Request::Priority { program: ids[0][PRIORITY.len()..].into(), on }
            }
            Mode::Apply => Request::Apply { ids },
            Mode::Undo => Request::Undo { ids },
        };
        self.running = Some(job);
        vec![Order::Send(request)]
    }

    fn steps_of(&self, job: &Job) -> Steps {
        let step =
            |id: &String| Step { id: id.clone(), name: self.name(id), progress: Progress::Waiting };
        Steps { point: None, items: job.ids.iter().map(step).collect() }
    }

    fn heard(&mut self, event: Event) -> Vec<Order> {
        if Updates::is_about(&event) {
            let all = self.updates.heard(event);
            return do_updates(all);
        }
        match event {
            Event::Step { ref id }
            | Event::Done { ref id, .. }
            | Event::AsPerson { ref id }
            | Event::Found { ref id, .. }
            | Event::Uninstalled { ref id, .. }
            | Event::Took { ref id, .. }
                if is_of_programs(id) =>
            {
                return self.heard_of_programs(event);
            }
            Event::Step { ref id }
            | Event::Done { ref id, .. }
            | Event::Going { ref id, .. }
            | Event::Repaired { ref id, .. }
                if is_of_repairs(id) =>
            {
                let mut event = event;
                if let Event::Done { error, reboot, .. } = &mut event {
                    *error = error.as_deref().map(|error| self.explained(error));
                    self.restart |= *reboot;
                }
                let orders = self.repairs.heard(event);
                return self.do_repairs(orders);
            }
            Event::Step { ref id } if id == restore::ID => {}
            Event::Done { ref id, ref error, .. } if id == restore::ID => {
                let error = error.as_deref().map(|error| self.explained(error));
                self.point = error.map_or(Restore::Made, Restore::Failed);
            }
            Event::Step { ref id } | Event::Done { ref id, .. } if is_of_play(id) => {
                let mut event = event;
                if let Event::Done { error, .. } = &mut event {
                    *error = error.as_deref().map(|error| self.explained(error));
                }
                let orders = self.play.heard(event);
                return self.do_play(orders);
            }
            // of the meter, that has its own connection
            Event::Rates { .. } => {}
            Event::Left { .. } | Event::Drew { .. } => {
                let orders = self.play.heard(event);
                return self.do_play(orders);
            }
            Event::Ready { note, .. } => {
                if let Some(note) = note {
                    self.notice = Some(Notice { text: self.t(&note), undo: None });
                }
            }
            Event::CannotStart { why } => {
                return self.stop_all(Some(self.t(&why))).1;
            }
            Event::Point => {
                if let Some(job) = &self.running {
                    let mut steps = self.steps.take().unwrap_or_else(|| self.steps_of(job));
                    steps.point = Some(Progress::Doing);
                    self.steps = Some(steps);
                }
            }
            Event::NoPoint { why } => {
                if let Some(steps) = &mut self.steps {
                    steps.point = Some(Progress::Failed);
                }
                self.dialog = Some(Dialog::NoPoint { why: self.t(&why) });
            }
            Event::Step { id } => self.progress(&id, Progress::Doing),
            Event::Freed { id, bytes } => {
                if let Some(junk) = Junk::of(&id) {
                    self.clean.update(CleanMessage::Freed(junk, Side::Windows, bytes));
                }
            }
            Event::Done { id, state, error, reboot } => {
                let error = error.map(|error| self.t(&error));
                if let Some(junk) = Junk::of(&id) {
                    return self.of_clean(CleanMessage::Ended(junk, error));
                }
                let ended = if error.is_some() { Progress::Failed } else { Progress::Done };
                self.progress(&id, ended);
                if error.is_some() {
                    self.failed += 1;
                } else {
                    self.done.push(id.clone());
                }
                self.restart |= reboot;
                if let Some(row) = self.rows.get_mut(&id) {
                    // when it fails and cannot be read, it stays as it was
                    let on = if error.is_some() { state.or(row.on) } else { state };
                    *row = Row { on, problem: error, ..Row::default() };
                }
            }
            Event::End => return self.end(),
            // only of the programs and of the repairs
            Event::Going { .. }
            | Event::Repaired { .. }
            | Event::AsPerson { .. }
            | Event::Found { .. }
            | Event::Uninstalled { .. }
            | Event::Took { .. } => {}
            // they went to the updates
            Event::Bringing { .. }
            | Event::Waits { .. }
            | Event::Restarts
            | Event::NoNews
            | Event::NotBrought { .. }
            | Event::Asks { .. } => {}
        }
        Vec::new()
    }

    fn heard_of_programs(&mut self, mut event: Event) -> Vec<Order> {
        if let Event::Done { error, .. } | Event::Took { error, .. } = &mut event {
            *error = error.as_deref().map(|error| self.explained(error));
        }
        if let Event::Done { reboot, .. } = event {
            self.restart |= reboot;
        }
        let orders = self.programs.heard(event);
        self.do_programs(orders)
    }

    fn progress(&mut self, id: &str, progress: Progress) {
        let Some(steps) = &mut self.steps else { return };
        if steps.point == Some(Progress::Doing) {
            steps.point = Some(Progress::Done);
        }
        if let Some(step) = steps.items.iter_mut().find(|step| step.id == id) {
            step.progress = progress;
        }
    }

    fn end(&mut self) -> Vec<Order> {
        let Some(job) = self.running.take() else { return Vec::new() };
        self.steps = None;
        let mut orders = Vec::new();
        if job.request.is_some() {
            orders = self.tool_ended(&job, None);
            if let Some(next) = self.waiting.pop_front() {
                orders.extend(self.run(next));
            }
            return orders;
        }
        self.free(&job.ids);
        self.notice = self.result(&job);
        if job.ids.iter().any(|id| id == "app-xbox") {
            // it comes and goes with the apps of Xbox
            orders.push(Order::Read(vec!["app-xbox-popup".into()]));
        }
        orders.push(Order::ReadHistory);
        if let Some(next) = self.waiting.pop_front() {
            orders.extend(self.run(next));
        }
        orders
    }

    fn result(&self, job: &Job) -> Option<Notice> {
        let on = job.mode == Mode::Apply;
        let text = match (&self.done[..], self.failed, on) {
            ([], ..) => return None, // the row says why
            ([id], ..) if let Some(job) = defender_of(id) => self.t(match job {
                DefenderJob::On => "Microsoft Defender está encendido.",
                DefenderJob::Update => "El antivirus está al día.",
                DefenderJob::Scan => "Microsoft Defender ya no ve ninguna amenaza.",
            }),
            ([id], 0, false) if let Some((_, name)) = startup_of(id) => {
                self.with("«{0}» se abre otra vez con Windows", &[&self.opening_name(id, name)])
            }
            ([id], 0, true) if startup_of(id).is_some() => self.name(id),
            ([id], 0, true) => self.with("Aplicado: {0}", &[&self.name(id)]),
            ([id], 0, false) => self.with("Deshecho: {0}", &[&self.name(id)]),
            (ids, 0, true) => self.with("{0} ajustes aplicados", &[&ids.len().to_string()]),
            (ids, 0, false) => self.with("{0} ajustes deshechos", &[&ids.len().to_string()]),
            (ids, failed, _) => self.with(
                "{0} hechos y {1} no: cada uno dice por qué",
                &[&ids.len().to_string(), &failed.to_string()],
            ),
        };
        let back = |id: &&String| {
            self.is_reversible(id) && (on || !self.find(id).is_some_and(|t| t.retired))
        };
        let ids: Vec<String> = self.done.iter().filter(back).cloned().collect();
        Some(Notice { text, undo: (!ids.is_empty()).then_some((ids, !on)) })
    }

    fn gone(&mut self, gone: Gone) -> Vec<Order> {
        self.updates.gone(gone);
        if self.running.is_none() {
            return Vec::new();
        }
        let (ids, orders) = self.stop_all(Some(self.t(gone.why())));
        let more: Vec<Order> = match gone {
            // it may have changed something before
            Gone::Lost => {
                let game = self.games.opened().and_then(|card| card.game.clone());
                let look = game.map(|game| Order::Games(GameOrder::Look(Box::new(game))));
                [Order::Read(ids), Order::ReadHistory].into_iter().chain(look).collect()
            }
            Gone::Refused | Gone::NotFound => Vec::new(),
        };
        orders.into_iter().chain(more).collect()
    }

    /// Nothing more of what was asked will be done. Returns what had not ended, and what the tools ask then.
    fn stop_all(&mut self, why: Option<String>) -> (Vec<String>, Vec<Order>) {
        let jobs = self.running.take().into_iter().chain(self.waiting.drain(..));
        let (tools, jobs): (Vec<Job>, Vec<Job>) = jobs.partition(|job| job.request.is_some());
        let orders = tools.iter().flat_map(|job| self.tool_ended(job, why.clone())).collect();
        let ids: Vec<String> = jobs.into_iter().flat_map(|job| job.ids).collect();
        let ids: Vec<String> = ids.into_iter().filter(|id| self.rows[id].busy).collect();
        for id in &ids {
            let row = self.rows.get_mut(id).expect("it was found above");
            *row = Row { on: row.on, problem: why.clone(), ..Row::default() };
        }
        self.steps = None;
        self.dialog = None;
        (ids, orders)
    }

    fn tool_ended(&mut self, job: &Job, why: Option<String>) -> Vec<Order> {
        match job.request {
            Some(Request::Point) => {
                if self.point == Restore::Making {
                    self.point = why.map_or(Restore::None, Restore::Failed);
                }
                Vec::new()
            }
            Some(Request::Clean { .. }) => {
                self.of_clean(CleanMessage::SideEnded(Side::Windows, why))
            }
            Some(ref request @ (Request::Repair { .. } | Request::Dns { .. })) => {
                self.repairs.stopped(request, why);
                vec![Order::ReadHistory]
            }
            Some(ref request @ (Request::Pause { .. } | Request::Resume | Request::Measure)) => {
                let orders = self.play.stopped(request, why);
                let mut orders = self.do_play(orders);
                orders.push(Order::ReadHistory);
                orders
            }
            Some(ref request) => {
                let orders = self.programs.stopped(request, why);
                let mut orders = self.do_programs(orders);
                orders.push(Order::ReadHistory);
                orders
            }
            None => Vec::new(),
        }
    }

    /// What the administrator program did not answer about does not stay busy.
    fn free(&mut self, ids: &[String]) {
        for id in ids {
            if let Some(row) = self.rows.get_mut(id).filter(|row| row.busy) {
                *row = Row { on: row.on, ..Row::default() };
            }
        }
    }
}

/// The id of its row: `on` there means that it does not open.
pub fn opening_id(one: &Opening) -> String {
    startup_id(one.opens.from, &one.opens.name)
}

/// The id of a fix that the administrator program makes.
fn fix_id(fix: &Fix) -> Option<String> {
    match fix {
        Fix::Defender(job) => Some(defender_id(*job).into()),
        Fix::Startup { from, name } => Some(startup_id(*from, name)),
        _ => None,
    }
}

fn wrap(orders: Vec<GameOrder>) -> Vec<Order> {
    orders.into_iter().map(Order::Games).collect()
}

fn hand(orders: Vec<HandOrder>) -> Vec<Order> {
    orders.into_iter().map(Order::Hand).collect()
}

fn do_boost(works: Vec<BoostWork>) -> Vec<Order> {
    works.into_iter().map(|work| Order::Hand(HandOrder::Boost(work))).collect()
}

fn do_tools(works: Vec<ToolWork>) -> Vec<Order> {
    works.into_iter().map(|work| Order::Hand(HandOrder::Tools(work))).collect()
}

fn do_updates(all: Vec<Do>) -> Vec<Order> {
    let order = |one| match one {
        Do::Work(work) => Order::Hand(HandOrder::Update(work)),
        Do::Ask(request) => Order::Send(request),
    };
    all.into_iter().map(order).collect()
}

/// `C:\Users\Ana\x` is `C:\Users\…\x`, in any letter case and also with the other bar.
fn without_person(text: &str) -> String {
    const FOLDER: &str = "users";
    let is_bar = |c: char| c == '\\' || c == '/';
    let small = text.to_ascii_lowercase();
    let (mut out, mut from) = (String::new(), 0);
    for (at, _) in small.match_indices(FOLDER) {
        let name = at + FOLDER.len() + 1;
        let is_folder = at > from
            && text[..at].ends_with(is_bar)
            && text[at + FOLDER.len()..].starts_with(is_bar);
        if !is_folder {
            continue;
        }
        // in some errors the bars are written twice
        let name = name + text[name..].len() - text[name..].trim_start_matches(is_bar).len();
        let end = text[name..].find(|c| is_bar(c) || matches!(c, '"' | '\r' | '\n' | '|'));
        out += &text[from..name];
        out += "…";
        from = end.map_or(text.len(), |end| name + end);
    }
    out + &text[from..]
}
