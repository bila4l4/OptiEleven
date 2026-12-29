//! What it does with each request of the window. The window is not trusted: an id counts only if it is in the catalogue
//! that is inside this program.

use std::path::Path;

use optieleven_core::catalog::Tweak;
use optieleven_core::check::fixes::{defender_id, is_dead, startup, startup_id};
use optieleven_core::engine::{self, Engine, Mode, Special};
use optieleven_core::games::library::windows_folder;
use optieleven_core::games::settings::{PRIORITY, is_of_windows, priority};
use optieleven_core::history::History;
use optieleven_core::link::{Event, Request};
use optieleven_core::restore;
use optieleven_core::store::Store;
use optieleven_core::system::System;

pub struct Work<S: System> {
    pub sys: S,
    pub store: Store,
    pub history: History,
    pub catalog: Vec<Tweak>,
    /// The window is of another account: this one is of an administrator who wrote their password.
    pub other_account: bool,
    pub specials: fn(&str) -> Option<Box<dyn Special>>,
    pub today: fn() -> String,
    /// Tweaks to apply when the person says that it can be without a restore point.
    pub waiting: Option<Vec<String>>,
    /// The person has said so, and is not asked again while the window is open.
    pub without_point: bool,
}

impl<S: System> Work<S> {
    pub fn answer(&mut self, request: Request, say: &mut dyn FnMut(Event)) {
        let waited = self.waiting.take();
        match request {
            Request::Undo { ids } => self.change(&ids, Mode::Undo, say),
            Request::Apply { ids } => {
                if let Err(why) = self.protect(&ids, say) {
                    self.waiting = Some(ids);
                    return say(Event::NoPoint { why });
                }
                self.change(&ids, Mode::Apply, say);
            }
            Request::GoOnWithoutPoint => {
                if let Some(ids) = waited {
                    self.without_point = true;
                    self.change(&ids, Mode::Apply, say);
                }
            }
            Request::Priority { program, on } => {
                match priority(&program).filter(|_| !is_of_windows(&program, &windows_folder())) {
                    Some(t) => self.make(&t, if on { Mode::Apply } else { Mode::Undo }, say),
                    None => say(refused(
                        format!("{PRIORITY}{program}"),
                        "Ese programa no es de un juego.",
                    )),
                }
            }
            Request::Defender { job } => {
                let id = defender_id(job).to_string();
                say(Event::Step { id: id.clone() });
                let error = self.sys.defender(job).err().map(|e| e.message);
                say(Event::Done { id, state: Some(error.is_none()), error, reboot: false });
            }
            Request::Startup { from, name, off } => {
                let there = |path: &Path| path.try_exists().unwrap_or(true);
                let is_dead = || is_dead(&self.sys, from, &name, &there);
                match startup(from, &name).filter(|_| !off || is_dead()) {
                    Some(t) => self.make(&t, if off { Mode::Apply } else { Mode::Undo }, say),
                    None => say(refused(
                        startup_id(from, &name),
                        "Ese programa sigue en el PC, así que no se toca.",
                    )),
                }
            }
        }
        say(Event::End);
    }

    fn protect(&mut self, ids: &[String], say: &mut dyn FnMut(Event)) -> Result<(), String> {
        if self.without_point || !ids.iter().any(|id| self.find(id, Mode::Apply).is_ok()) {
            return Ok(());
        }
        restore::once_a_day(&mut self.sys, &(self.today)(), &mut || say(Event::Point))
            .map_err(|e| e.message)
    }

    fn find(&self, id: &str, mode: Mode) -> Result<&Tweak, &'static str> {
        match self.catalog.iter().find(|t| t.id == id) {
            None => Err("Esta versión de OptiEleven no conoce ese ajuste."),
            Some(t) if t.retired && mode == Mode::Apply => {
                Err("Este ajuste está retirado: solo se puede deshacer.")
            }
            Some(t) => Ok(t),
        }
    }

    fn change(&mut self, ids: &[String], mode: Mode, say: &mut dyn FnMut(Event)) {
        for id in ids {
            match self.find(id, mode).cloned() {
                Ok(t) => self.make(&t, mode, say),
                Err(why) => say(refused(id.clone(), why)),
            }
        }
    }

    fn make(&mut self, t: &Tweak, mode: Mode, say: &mut dyn FnMut(Event)) {
        say(Event::Step { id: t.id.clone() });
        let mut engine = Engine {
            sys: &mut self.sys,
            store: &mut self.store,
            other_account: self.other_account,
            specials: self.specials,
        };
        // the rest of the catalogue goes too: one tweak looks for its notice there
        let mut catalog = std::borrow::Cow::Borrowed(&self.catalog);
        if !catalog.iter().any(|other| other.id == t.id) {
            catalog.to_mut().push(t.clone());
        }
        let outcomes =
            engine::run(&mut engine, &self.history, &catalog, &[&t.id], mode, &mut |_, _| {});
        for outcome in outcomes {
            let tweak = catalog.iter().find(|t| t.id == outcome.id);
            say(Event::Done {
                state: tweak.and_then(|t| engine.check(t).ok().flatten()),
                id: outcome.id,
                error: outcome.result.err().map(|e| e.message),
                reboot: outcome.reboot,
            });
        }
    }
}

fn refused(id: String, why: &str) -> Event {
    Event::Done { id, state: None, error: Some(why.into()), reboot: false }
}
