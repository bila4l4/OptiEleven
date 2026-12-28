//! What it does with each request of the window. The window is not trusted: an id counts only if it is in the catalogue
//! that is inside this program.

use optieleven_core::catalog::Tweak;
use optieleven_core::engine::{self, Engine, Mode, Special};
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
                Err("Este ajuste ya no se aplica: solo se puede deshacer.")
            }
            Some(t) => Ok(t),
        }
    }

    fn change(&mut self, ids: &[String], mode: Mode, say: &mut dyn FnMut(Event)) {
        for id in ids {
            if let Err(why) = self.find(id, mode) {
                let error = Some(why.into());
                say(Event::Done { id: id.clone(), state: None, error, reboot: false });
                continue;
            }
            say(Event::Step { id: id.clone() });
            let mut engine = Engine {
                sys: &mut self.sys,
                store: &mut self.store,
                other_account: self.other_account,
                specials: self.specials,
            };
            let outcomes =
                engine::run(&mut engine, &self.history, &self.catalog, &[id], mode, &mut |_, _| {});
            for outcome in outcomes {
                let tweak = self.catalog.iter().find(|t| t.id == outcome.id);
                say(Event::Done {
                    state: tweak.and_then(|t| engine.check(t).ok().flatten()),
                    id: outcome.id,
                    error: outcome.result.err().map(|e| e.message),
                    reboot: outcome.reboot,
                });
            }
        }
    }
}
