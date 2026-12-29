//! The state of the game session and of the measures of FPS: the two parts of Games that are not the list of games.

use std::collections::BTreeSet;

use optieleven_core::fps::{
    Busy, Drawn, KEPT, Limit, MEASURE, Measure, Verdict, busy, change, game, limit,
    record::{PLAN, Stage},
};
use optieleven_core::link::{Event, Request};
use optieleven_core::live::Seen;
use optieleven_core::session::person::{Closed, Mine, Running};
use optieleven_core::session::{APPS, App, END, Kept, Rest, START};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameTab {
    #[default]
    Mine,
    Session,
    Fps,
}

impl GameTab {
    pub const ALL: [Self; 3] = [Self::Mine, Self::Session, Self::Fps];

    /// In Spanish.
    pub fn name(self) -> &'static str {
        match self {
            Self::Mine => "Mis juegos",
            Self::Session => "Sesión de juego",
            Self::Fps => "Medir FPS",
        }
    }
}

/// What the person wants a session to do. It is kept with the preferences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picks {
    /// The names of the programs to close.
    pub apps: Vec<String>,
    pub rests: Vec<Rest>,
    /// All the power of the PC.
    pub power: bool,
}

impl Default for Picks {
    fn default() -> Self {
        let apps = APPS.iter().filter(|app| app.usual).map(|app| app.name.into()).collect();
        Self { apps, rests: Rest::USUAL.into(), power: true }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayMessage {
    // ---------- of the threads
    /// What is open, and the session that was left on: what the window closed and what the administrator program paused.
    Looked {
        running: Vec<Running>,
        mine: Option<Mine>,
        kept: Option<Kept>,
    },
    Closed(Result<Mine, String>),
    /// The ones that did not open again.
    Opened(Vec<String>),
    /// The memory that it gave, in bytes.
    Freed(u64),
    Measures(Vec<Measure>),
    Watched(Box<Seen>),
    // ---------- of the person
    Tab(GameTab),
    App(&'static str, bool),
    Rest(Rest, bool),
    Power(bool),
    Start,
    End,
    Free,
    Measure,
    Cancel,
    Forget,
}

/// What needs no administrator.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayWork {
    Look,
    Close(Vec<&'static str>),
    OpenAgain(Vec<Closed>),
    Free,
    Measures,
    /// Looks at the PC while the game is measured.
    Watch,
    /// Stops looking. `true`: because the measure ended.
    Rest(bool),
    Keep(Vec<Measure>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayOrder {
    Work(PlayWork),
    /// To the administrator program, with the id that its answer has.
    Ask(&'static str, Request),
    /// The measure has to end now.
    Stop,
    Save(Picks),
}

/// What the session is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    #[default]
    Nothing,
    /// The administrator program pauses.
    Pausing,
    Closing,
    /// And gives back.
    Resuming,
    Opening,
}

/// A session that is on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct On {
    pub since: String,
    pub apps: Vec<Closed>,
    pub rests: Vec<Rest>,
    pub power: bool,
    pub freed: u64,
}

#[derive(Debug, Default)]
pub struct Session {
    picks: Picks,
    running: Option<Vec<Running>>,
    /// The administrator program has something to give back.
    is_paused: bool,
    on: Option<On>,
    doing: Doing,
    problems: Vec<String>,
    /// `None` inside: it is being freed now.
    freed: Option<Option<u64>>,
}

/// What the measure is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Measuring {
    #[default]
    Idle,
    /// Windows asks for permission, or another change has to end.
    Asking,
    Going(Stage, u32),
    /// It ended, and what was seen is being looked at.
    Thinking,
    Cancelling,
    Failed(String),
}

#[derive(Debug, Default)]
pub struct Fps {
    all: Option<Vec<Measure>>,
    now: Measuring,
    is_watching: bool,
    drawn: Option<Vec<Drawn>>,
    seen: Option<Box<Seen>>,
    /// How many tweaks are on.
    tweaks: u32,
}

#[derive(Debug, Default)]
pub struct Play {
    tab: GameTab,
    session: Session,
    fps: Fps,
}

pub fn is_of_play(id: &str) -> bool {
    [START, END, MEASURE].contains(&id)
}

fn work(work: PlayWork) -> Vec<PlayOrder> {
    vec![PlayOrder::Work(work)]
}

impl Session {
    pub fn picks(&self) -> &Picks {
        &self.picks
    }

    /// The programs of the list that are open. `None`: not read yet.
    pub fn running(&self) -> Option<&[Running]> {
        self.running.as_deref()
    }

    pub fn on(&self) -> Option<&On> {
        self.on.as_ref()
    }

    pub fn doing(&self) -> Doing {
        self.doing
    }

    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    pub fn freed(&self) -> Option<Option<u64>> {
        self.freed
    }

    /// The ones that would be closed now.
    pub fn to_close(&self) -> Vec<&'static str> {
        let all = self.running.iter().flatten().map(|one| one.name);
        all.filter(|name| self.picks.apps.iter().any(|app| app == name)).collect()
    }

    pub fn can_start(&self) -> bool {
        self.on.is_none() && self.doing == Doing::Nothing && self.running.is_some() && {
            self.picks.power || !self.picks.rests.is_empty() || !self.to_close().is_empty()
        }
    }

    fn start(&mut self) -> Vec<PlayOrder> {
        if !self.can_start() {
            return Vec::new();
        }
        self.problems.clear();
        self.freed = None;
        if self.picks.rests.is_empty() && !self.picks.power {
            return self.close();
        }
        self.doing = Doing::Pausing;
        let request = Request::Pause { rests: self.picks.rests.clone(), power: self.picks.power };
        vec![PlayOrder::Ask(START, request)]
    }

    fn close(&mut self) -> Vec<PlayOrder> {
        self.doing = Doing::Closing;
        work(PlayWork::Close(self.to_close()))
    }

    /// The administrator program has ended its part. `why`: it could not do it, or not all.
    fn paused(&mut self, was_done: bool, why: Option<String>) -> Vec<PlayOrder> {
        self.problems.extend(why);
        // the person said no: what needs no permission is still of use
        if was_done || !self.to_close().is_empty() {
            return self.close();
        }
        self.doing = Doing::Nothing;
        Vec::new()
    }

    fn end(&mut self) -> Vec<PlayOrder> {
        if self.on.is_none() || self.doing != Doing::Nothing {
            return Vec::new();
        }
        self.problems.clear();
        if self.is_paused {
            self.doing = Doing::Resuming;
            return vec![PlayOrder::Ask(END, Request::Resume)];
        }
        self.open()
    }

    fn open(&mut self) -> Vec<PlayOrder> {
        self.doing = Doing::Opening;
        let apps = self.on.as_ref().map(|on| on.apps.clone()).unwrap_or_default();
        work(PlayWork::OpenAgain(apps))
    }

    fn looked(&mut self, running: Vec<Running>, mine: Option<Mine>, kept: Option<Kept>) {
        self.running = Some(running);
        if self.doing != Doing::Nothing {
            return;
        }
        self.is_paused = kept.is_some();
        if mine.is_none() && kept.is_none() {
            self.on = None;
            return;
        }
        let (mine, kept) = (mine.unwrap_or_default(), kept.unwrap_or_default());
        let services: BTreeSet<_> =
            kept.services.iter().flatten().map(|name| name.to_lowercase()).collect();
        let is_paused = |rest: &Rest| {
            rest.services().iter().any(|name| services.contains(&name.to_lowercase()))
        };
        // the ones that 2.9 closed are in the other file
        let old = kept.apps.into_iter().flatten().map(|app| Closed {
            name: app.name,
            opens: app.paths.into_iter().flatten().map(Into::into).collect(),
        });
        self.on = Some(On {
            since: if mine.since.is_empty() { kept.since } else { mine.since },
            apps: mine.apps.into_iter().chain(old).collect(),
            rests: Rest::ALL.into_iter().filter(is_paused).collect(),
            power: kept.mode.is_some(),
            freed: mine.freed,
        });
    }
}

impl Fps {
    pub fn now(&self) -> &Measuring {
        &self.now
    }

    /// The newest first. `None`: not read yet.
    pub fn all(&self) -> Option<&[Measure]> {
        self.all.as_deref()
    }

    pub fn is_busy(&self) -> bool {
        !matches!(self.now, Measuring::Idle | Measuring::Failed(_))
    }

    /// Against the one before of the same game.
    pub fn change(&self, index: usize) -> Option<(f64, Verdict)> {
        let all = self.all.as_ref()?;
        let one = all.get(index)?;
        let mut before = all[index + 1..].iter();
        let before = before.find(|other| other.game.eq_ignore_ascii_case(&one.game))?;
        change(one.fps, before.fps)
    }

    fn stop_watching(&mut self, ended: bool) -> Vec<PlayOrder> {
        match std::mem::take(&mut self.is_watching) {
            true => work(PlayWork::Rest(ended)),
            false => Vec::new(),
        }
    }

    fn heard(&mut self, event: Event) -> Vec<PlayOrder> {
        if self.now == Measuring::Cancelling {
            return Vec::new();
        }
        match event {
            Event::Left { stage, seconds } => {
                self.now = Measuring::Going(stage, seconds);
                if stage == Stage::Record && !self.is_watching {
                    self.is_watching = true;
                    return work(PlayWork::Watch);
                }
            }
            Event::Drew { all } => {
                self.drawn = Some(all);
                self.now = Measuring::Thinking;
                if !self.is_watching {
                    // it ended before anything could be seen
                    self.seen = Some(Box::default());
                }
                let mut orders = self.stop_watching(true);
                orders.extend(self.think());
                return orders;
            }
            Event::Done { error: Some(why), .. } => return self.failed(why),
            _ => {}
        }
        Vec::new()
    }

    fn failed(&mut self, why: String) -> Vec<PlayOrder> {
        (self.drawn, self.seen) = (None, None);
        self.now = Measuring::Failed(why);
        self.stop_watching(false)
    }

    /// The administrator program does nothing more about it.
    fn stopped(&mut self, why: Option<String>) -> Vec<PlayOrder> {
        match (&self.now, why) {
            (Measuring::Cancelling, _) => self.now = Measuring::Idle,
            (Measuring::Asking | Measuring::Going(..), Some(why)) => return self.failed(why),
            _ => {}
        }
        Vec::new()
    }

    /// With what was drawn and what was seen, the measure.
    fn think(&mut self) -> Vec<PlayOrder> {
        let (drawn, seen) = match (self.drawn.take(), self.seen.take()) {
            (Some(drawn), Some(seen)) => (drawn, seen),
            // one of the two has not come yet
            (drawn, seen) => {
                (self.drawn, self.seen) = (drawn, seen);
                return Vec::new();
            }
        };
        let Some(one) = game(&drawn, &seen.front, seen.own) else {
            return self.failed(NO_GAME.into());
        };
        let load = seen.load;
        let new = Measure {
            time: seen.time.clone(),
            game: one.program.clone(),
            fps: one.fps,
            low: one.low,
            seconds: Some(one.seconds),
            tweaks: Some(self.tweaks),
            gpu: one.gpu,
            limit: limit(one.gpu, one.fps, &seen.screens).map(|limit| limit.id().into()),
            busy: Some(busy(
                &seen.before,
                &seen.after,
                seen.seconds,
                seen.cores,
                &one.program,
                seen.own,
            )),
            vram: load.card.map(|(percent, _)| percent),
            vram_gb: load.card.map(|(_, all)| all),
            free_gb: load.free,
            temp: load.heat.map(f64::from),
            line: Some(one.line.clone()),
        };
        self.now = Measuring::Idle;
        let all = self.all.get_or_insert_default();
        all.insert(0, new);
        all.truncate(KEPT);
        work(PlayWork::Keep(all.clone()))
    }
}

const NO_GAME: &str = "No se ha visto ningún juego en marcha. Pulsa Medir, cambia al juego y quédate en él hasta que suene el segundo aviso.";

impl Play {
    pub fn new(picks: Picks) -> Self {
        let session = Session { picks, ..Session::default() };
        Self { session, ..Self::default() }
    }

    pub fn tab(&self) -> GameTab {
        self.tab
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn fps(&self) -> &Fps {
        &self.fps
    }

    /// Each time that the person goes to the page.
    /// Whether a session was left on.
    pub(crate) fn look(&self) -> Vec<PlayOrder> {
        work(PlayWork::Look)
    }

    /// The small window shows the session and the last measure at once.
    pub(crate) fn enter_small(&self) -> Vec<PlayOrder> {
        let mut orders = work(PlayWork::Look);
        orders.extend(work(PlayWork::Measures));
        orders
    }

    pub fn enter(&mut self) -> Vec<PlayOrder> {
        match self.tab {
            GameTab::Mine => Vec::new(),
            GameTab::Session => work(PlayWork::Look),
            GameTab::Fps if self.fps.all.is_none() => work(PlayWork::Measures),
            GameTab::Fps => Vec::new(),
        }
    }

    /// `tweaks`: how many are on now.
    pub fn update(&mut self, message: PlayMessage, tweaks: u32) -> Vec<PlayOrder> {
        let session = &mut self.session;
        let fps = &mut self.fps;
        let set = |all: &mut Vec<String>, name: &str, on: bool| {
            all.retain(|one| one != name);
            if on {
                all.push(name.into());
            }
        };
        match message {
            PlayMessage::Tab(tab) => {
                self.tab = tab;
                return self.enter();
            }
            PlayMessage::Looked { running, mine, kept } => session.looked(running, mine, kept),
            PlayMessage::App(name, on) => {
                set(&mut session.picks.apps, name, on);
                return vec![PlayOrder::Save(session.picks.clone())];
            }
            PlayMessage::Rest(rest, on) => {
                session.picks.rests.retain(|one| *one != rest);
                if on {
                    session.picks.rests.push(rest);
                }
                return vec![PlayOrder::Save(session.picks.clone())];
            }
            PlayMessage::Power(on) => {
                session.picks.power = on;
                return vec![PlayOrder::Save(session.picks.clone())];
            }
            PlayMessage::Start => return session.start(),
            PlayMessage::End => return session.end(),
            PlayMessage::Closed(closed) => {
                session.problems.extend(closed.err());
                session.doing = Doing::Nothing;
                return work(PlayWork::Look);
            }
            PlayMessage::Opened(problems) => {
                session.problems.extend(problems);
                session.doing = Doing::Nothing;
                return work(PlayWork::Look);
            }
            PlayMessage::Free if session.freed != Some(None) => {
                session.freed = Some(None);
                return work(PlayWork::Free);
            }
            PlayMessage::Free => {}
            PlayMessage::Freed(bytes) => session.freed = Some(Some(bytes)),
            PlayMessage::Measures(mut all) => {
                // one that was made while they were read
                if let Some(new) = fps.all.take() {
                    all.splice(0..0, new);
                }
                fps.all = Some(all);
            }
            PlayMessage::Watched(seen) => {
                if matches!(fps.now, Measuring::Going(..) | Measuring::Thinking) {
                    fps.seen = Some(seen);
                    return fps.think();
                }
            }
            PlayMessage::Measure if !fps.is_busy() => {
                (fps.drawn, fps.seen, fps.tweaks) = (None, None, tweaks);
                fps.now = Measuring::Asking;
                return vec![PlayOrder::Ask(MEASURE, Request::Measure)];
            }
            PlayMessage::Measure => {}
            PlayMessage::Cancel => {
                if matches!(fps.now, Measuring::Asking | Measuring::Going(..)) {
                    fps.now = Measuring::Cancelling;
                    let mut orders = fps.stop_watching(false);
                    orders.push(PlayOrder::Stop);
                    return orders;
                }
            }
            PlayMessage::Forget => {
                fps.all = Some(Vec::new());
                return work(PlayWork::Keep(Vec::new()));
            }
        }
        Vec::new()
    }

    /// What the administrator program says of it.
    pub fn heard(&mut self, event: Event) -> Vec<PlayOrder> {
        match event {
            Event::Done { ref id, ref error, .. } if id == START => {
                self.session.paused(true, error.clone())
            }
            Event::Done { ref id, ref error, .. } if id == END => {
                self.session.problems.extend(error.clone());
                self.session.open()
            }
            event => self.fps.heard(event),
        }
    }

    /// The administrator program does nothing more about it. `why`: it did not do it.
    pub fn stopped(&mut self, request: &Request, why: Option<String>) -> Vec<PlayOrder> {
        match (request, self.session.doing) {
            (Request::Measure, _) => self.fps.stopped(why),
            (Request::Pause { .. }, Doing::Pausing) => self.session.paused(false, why),
            (Request::Resume, Doing::Resuming) => {
                // what the person had open needs no permission
                self.session.problems.extend(why);
                self.session.open()
            }
            _ => Vec::new(),
        }
    }
}

/// What holds the game back, and what can be done. In Spanish; the first has a hole for the work of the graphics card.
pub fn limit_words(limit: Limit) -> [&'static str; 2] {
    match limit {
        Limit::Graphics => [
            "Lo frena la gráfica: trabaja el {0}% del tiempo.",
            "Para más FPS baja la resolución o las sombras, o activa DLSS, FSR o XeSS si el juego lo tiene.",
        ],
        Limit::Cap => [
            "Va a los Hz de tu pantalla: la gráfica trabaja el {0}% del tiempo.",
            "El tope lo pone V-Sync o un límite de FPS. Para ver más hace falta una pantalla con más Hz.",
        ],
        Limit::Processor => [
            "La gráfica va sobrada: trabaja el {0}% del tiempo.",
            "Lo frena el procesador, la memoria o un límite de FPS del juego. Bajar los gráficos casi no ayudará: cierra programas y baja lo que carga al procesador, como la distancia de visión o la cantidad de gente.",
        ],
        Limit::Nothing => [
            "Gráfica y procesador van parejos: la gráfica trabaja el {0}% del tiempo.",
            "No hay un freno claro.",
        ],
    }
}

/// What makes a game stutter, if there was any. In Spanish, with what fills its holes.
pub fn warnings(one: &Measure) -> Vec<(&'static str, Vec<f64>)> {
    let mut all = Vec::new();
    if let (Some(percent @ 95.0..), Some(gb)) = (one.vram, one.vram_gb) {
        all.push((
            "La memoria de la gráfica se llenó ({0}% de {1} GB), y eso puede dar tirones: baja la calidad de las texturas.",
            vec![percent, gb],
        ));
    }
    if let Some(free @ ..1.0) = one.free_gb {
        all.push((
            "Casi no quedó memoria RAM libre ({0} GB), y eso da tirones: cierra otros programas antes de jugar.",
            vec![free],
        ));
    }
    if let Some(heat @ 85.0..) = one.temp {
        all.push((
            "La gráfica llegó a {0} °C, y tan caliente puede bajar su velocidad: quita el polvo y deja que le entre aire.",
            vec![heat],
        ));
    }
    all
}

/// The name of a program as people know it. `true`: it has to be translated.
pub fn known_as(one: &Busy) -> (&str, bool) {
    let small = one.name.to_lowercase();
    match small.as_str() {
        "msmpeng.exe" => ("antivirus de Windows", true),
        "svchost.exe" => ("servicios de Windows", true),
        "searchindexer.exe" => ("búsqueda de Windows", true),
        "tiworker.exe" => ("Windows Update", false),
        _ => (without_exe(&one.name), false),
    }
}

/// `juego.exe` is `juego`.
pub fn without_exe(name: &str) -> &str {
    match name.len().checked_sub(4).and_then(|at| name.split_at_checked(at)) {
        Some((first, end)) if end.eq_ignore_ascii_case(".exe") && !first.is_empty() => first,
        _ => name,
    }
}

/// How much of the measure has gone, from 0 to 1.
pub fn share(stage: Stage, left: u32) -> f64 {
    let all = match stage {
        Stage::Wait => PLAN.wait,
        Stage::Record => PLAN.record,
    };
    1.0 - (f64::from(left) / f64::from(all)).min(1.0)
}

/// The programs of the list, with what the person has to know.
pub fn about(name: &str) -> &'static str {
    App::find(name).map_or("", |app| app.about)
}
