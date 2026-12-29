//! The programs, one after another, and the words of the window.

use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use optieleven_core::install::running::open_as_person;
use optieleven_core::programs::list::App;
use optieleven_core::programs::winget::{Outcome, Why, install, outcome};
use optieleven_core::words::Words;

use crate::Page;

/// This same program, for an installer that does not want an administrator.
pub const WITHOUT_ADMINISTRATOR: &str = "--as-person";

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waits,
    Goes,
    Ended(Outcome),
}

impl State {
    fn is_in(self) -> bool {
        matches!(self, Self::Ended(Outcome::Done | Outcome::Already | Outcome::Reboot))
    }
}

pub struct Job {
    apps: Vec<&'static App>,
    words: Words,
    states: Mutex<Vec<State>>,
    works: AtomicBool,
    stops: AtomicBool,
}

impl Job {
    pub fn new(apps: Vec<&'static App>, words: Words) -> Self {
        let states = Mutex::new(vec![State::Waits; apps.len()]);
        Self { apps, words, states, works: AtomicBool::new(true), stops: AtomicBool::new(false) }
    }

    pub fn run(&self) {
        for (i, app) in self.apps.iter().enumerate() {
            if self.stops.load(Relaxed) {
                break;
            }
            if self.states()[i] == State::Waits {
                self.set(i, State::Goes);
                self.set(i, State::Ended(put(app.id)));
            }
        }
        self.works.store(false, Relaxed);
    }

    /// What was not installed waits again.
    pub fn again(&self) {
        self.stops.store(false, Relaxed);
        self.works.store(true, Relaxed);
        for (i, state) in self.states().into_iter().enumerate() {
            if !state.is_in() {
                self.set(i, State::Waits);
            }
        }
    }

    pub fn stop(&self) {
        self.stops.store(true, Relaxed);
    }

    pub fn is_working(&self) -> bool {
        self.works.load(Relaxed)
    }

    pub fn all(&self) -> usize {
        self.apps.len()
    }

    pub fn gone(&self) -> usize {
        self.states().iter().filter(|state| matches!(state, State::Ended(_))).count()
    }

    pub fn left(&self) -> usize {
        self.states().iter().filter(|state| !state.is_in()).count()
    }

    fn states(&self) -> Vec<State> {
        self.states.lock().map(|states| states.clone()).unwrap_or_default()
    }

    fn set(&self, at: usize, state: State) {
        if let Ok(mut states) = self.states.lock() {
            states[at] = state;
        }
    }

    pub fn working(&self) -> Page {
        let going = self.states().iter().position(|state| *state == State::Goes);
        let text = going.map(|i| {
            let name = self.apps[i].name;
            if self.stops.load(Relaxed) {
                return self.words.with("Se para cuando termine {0}.", &[name]);
            }
            let (at, all) = ((i + 1).to_string(), self.all().to_string());
            self.words.with("{0} ({1} de {2})", &[name, &at, &all])
        });
        Page {
            title: self.words.t("Instalando tus programas"),
            text: text.unwrap_or_default(),
            works: true,
            rtl: self.words.right_to_left(),
            ..Page::default()
        }
    }

    pub fn ended(&self) -> Page {
        /// More of them do not fit in a small screen.
        const MOST: usize = 10;
        let words = &self.words;
        let states = self.states();
        let all = || self.apps.iter().map(|app| app.name).zip(&states);
        let names = |wanted: State| {
            let names = all().filter(|(_, state)| **state == wanted).map(|(name, _)| name);
            names.collect::<Vec<_>>().join(", ")
        };
        let mut lines: Vec<String> = all()
            .filter(|(_, state)| matches!(state, State::Ended(_)) && !state.is_in())
            .map(|(name, state)| format!("{name}: {}", self.how(*state)))
            .collect();
        if lines.len() > MOST {
            let more = (lines.len() - MOST).to_string();
            lines.truncate(MOST);
            lines.push(words.with("Y {0} más.", &[&more]));
        }
        let waits = names(State::Waits);
        if !waits.is_empty() {
            lines.push(words.with("Sin instalar: {0}.", &[&waits]));
        }
        let restart = names(State::Ended(Outcome::Reboot));
        if !restart.is_empty() {
            lines.push(words.with("Reinicia el PC para terminar: {0}.", &[&restart]));
        }
        let list: Vec<String> =
            all().map(|(name, state)| format!("{name}: {}", self.how(*state))).collect();
        let fine = states.iter().all(|state| state.is_in());
        Page {
            title: words.t(if fine { "Listo" } else { "Faltan programas por instalar" }),
            text: lines.join("\n"),
            all: Some((list.join("\n"), words.t("Ver todos"))),
            again: (!fine).then(|| words.t("Reintentar")),
            rtl: words.right_to_left(),
            ..Page::default()
        }
    }

    fn how(&self, state: State) -> String {
        let text = match state {
            State::Waits | State::Goes => "Sin instalar",
            State::Ended(Outcome::Done) => "Instalado",
            State::Ended(Outcome::Already) => "Ya estaba instalado",
            State::Ended(Outcome::Reboot) => "Falta reiniciar",
            State::Ended(Outcome::AsPerson) => "Su instalador no admite permiso de administrador.",
            State::Ended(Outcome::Failed(why)) => return self.words.t(&why.text()),
        };
        self.words.t(text)
    }
}

fn put(id: &str) -> Outcome {
    match install(id) {
        Outcome::AsPerson => as_person(id),
        other => other,
    }
}

fn as_person(id: &str) -> Outcome {
    let started = std::env::current_exe()
        .ok()
        .and_then(|me| open_as_person(&me, &format!("{WITHOUT_ADMINISTRATOR} {id}")).ok());
    let Some(started) = started else { return Outcome::AsPerson };
    // a little more than what winget has
    match started.wait(Duration::from_mins(35)) {
        Some(code) => outcome(code.cast_signed()),
        None => Outcome::Failed(Why::Slow),
    }
}
