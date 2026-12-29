//! What it does with each request of the window. The window is not trusted: an id counts only if it is in the catalogue
//! that is inside this program.

use std::time::{Duration, Instant};

use optieleven_core::catalog::Tweak;
use optieleven_core::check::fixes::{defender_id, startup, startup_id};
use optieleven_core::clean::{Junk, Side};
use optieleven_core::engine::{self, Engine, Mode, Special};
use optieleven_core::games::library::windows_folder;
use optieleven_core::games::settings::{PRIORITY, is_of_windows, priority};
use optieleven_core::history::{Entry, History};
use optieleven_core::link::{Event, Request};
use optieleven_core::opening::is_there;
use optieleven_core::programs::installed::{Program, Root, id_of};
use optieleven_core::programs::left::{Facts, Left};
use optieleven_core::programs::run::How;
use optieleven_core::programs::winget::{Outcome, is_id};
use optieleven_core::programs::{Change, Programs, app_id, copy_id, list};
use optieleven_core::restore;
use optieleven_core::store::Store;
use optieleven_core::system::System;
use optieleven_core::time;

/// How often it says how a long work goes.
const PACE: Duration = Duration::from_millis(100);

pub struct Work<S: System> {
    pub sys: S,
    pub store: Store,
    pub history: History,
    pub catalog: Vec<Tweak>,
    /// The window is of another account: this one is of an administrator who wrote their password.
    pub other_account: bool,
    pub programs: Box<dyn Programs>,
    /// The last program that was looked at, and what it left.
    pub left: Option<(Program, Facts, Vec<Left>)>,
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
            Request::Clean { junk } => self.clean(&junk, say),
            Request::Program { change, id } => self.program(change, &id, say),
            Request::Uninstall { root, key, how } => self.uninstall(root, &key, how, say),
            Request::LookForLeft => self.look_for_left(say),
            Request::Remove { items } => self.remove(&items, say),
            Request::PutBack { copy } => self.put_back(&copy, say),
            Request::Forget { copy } => {
                let id = copy_id(&copy);
                say(Event::Step { id: id.clone() });
                let error = self.programs.forget(&copy).err().map(|e| e.message);
                say(Event::Done { id, state: Some(error.is_none()), error, reboot: false });
            }
            Request::Startup { from, name, off } => {
                match startup(from, &name).filter(|_| !off || is_there(&self.sys, from, &name)) {
                    Some(t) => self.make(&t, if off { Mode::Apply } else { Mode::Undo }, say),
                    None => say(refused(
                        startup_id(from, &name),
                        "Ese programa ya no está entre los que se abren con Windows.",
                    )),
                }
            }
        }
        say(Event::End);
    }

    fn clean(&mut self, all: &[Junk], say: &mut dyn FnMut(Event)) {
        for junk in all.iter().filter(|junk| junk.is_of(Side::Windows)) {
            let id = junk.id();
            say(Event::Step { id: id.clone() });
            let mut last = Instant::now();
            let cleaned = self.sys.clean(*junk, &mut |bytes| {
                // there can be thousands of files
                if last.elapsed() > PACE {
                    last = Instant::now();
                    say(Event::Freed { id: id.clone(), bytes });
                }
            });
            let (bytes, error) = match cleaned {
                Ok(bytes) => (bytes, None),
                Err(e) => (0, Some(e.message)),
            };
            if error.is_none() {
                say(Event::Freed { id: id.clone(), bytes });
            }
            say(Event::Done { id, state: Some(error.is_none()), error, reboot: false });
        }
    }

    fn program(&mut self, change: Change, id: &str, say: &mut dyn FnMut(Event)) {
        let name = app_id(id);
        let known = match change {
            Change::Install => list::find(id).is_some(),
            Change::Upgrade => is_id(id),
        };
        if !known {
            return say(refused(name, "OptiEleven no conoce ese programa."));
        }
        say(Event::Step { id: name.clone() });
        // for the account of this one, the program would be somewhere the person does not see
        if self.other_account {
            return say(Event::AsPerson { id: name });
        }
        let outcome = self.programs.change(change, id);
        let error = match outcome {
            Outcome::AsPerson => return say(Event::AsPerson { id: name }),
            Outcome::Failed(why) => Some(why.text()),
            Outcome::Done | Outcome::Already | Outcome::Reboot => None,
        };
        if outcome != Outcome::Already {
            let action = if change == Change::Install { "install" } else { "upgrade" };
            let shown = list::find(id).map_or(id, |app| app.name);
            self.note(action, &name, shown, error.clone());
        }
        let reboot = outcome == Outcome::Reboot;
        say(Event::Done { id: name, state: Some(error.is_none()), error, reboot });
    }

    /// Only what is for everybody: what is of the person could be written by any program.
    fn uninstall(&mut self, root: Root, key: &str, how: Option<How>, say: &mut dyn FnMut(Event)) {
        let id = id_of(root, key);
        self.left = None;
        let found = (root != Root::Person).then(|| self.programs.read(root, key)).flatten();
        let Some(program) = found else {
            return say(refused(id, "Ese programa ya no está en la lista de Windows."));
        };
        say(Event::Step { id: id.clone() });
        let facts = self.programs.facts(&program);
        let is_safe = how.is_none_or(|how| self.programs.is_safe(&program, how));
        self.left = Some((program, facts, Vec::new()));
        // any program could have changed that file: Windows asks, as when it is opened by hand
        if !is_safe {
            return say(Event::AsPerson { id });
        }
        let mut reboot = false;
        if let (Some(how), Some((program, ..))) = (how, &self.left) {
            let ended = self.programs.uninstall(program, how);
            let error = ended.as_ref().err().map(|e| e.message.clone());
            let gone = ended.is_ok_and(|ended| {
                reboot = ended.reboot;
                ended.gone
            });
            say(Event::Uninstalled { id: id.clone(), gone });
            let name = program.name.clone();
            if gone || error.is_some() {
                self.note("uninstall", &id, &name, error.clone());
            }
            if !gone {
                return say(Event::Done { id, state: Some(false), error, reboot });
            }
        }
        self.say_left(say, reboot);
    }

    fn look_for_left(&mut self, say: &mut dyn FnMut(Event)) {
        self.say_left(say, false);
    }

    fn say_left(&mut self, say: &mut dyn FnMut(Event), reboot: bool) {
        let Some((program, facts, left)) = &mut self.left else { return };
        let id = program.id();
        *left = self.programs.find(program, facts);
        for left in left.iter() {
            say(Event::Found { id: id.clone(), left: left.clone() });
        }
        say(Event::Done { id, state: Some(true), error: None, reboot });
    }

    /// Numbers of what this program found itself.
    fn remove(&mut self, items: &[u32], say: &mut dyn FnMut(Event)) {
        let Some((program, facts, left)) = self.left.take() else { return };
        let id = program.id();
        say(Event::Step { id: id.clone() });
        let mut numbers: Vec<u32> = items.to_vec();
        numbers.sort_unstable();
        numbers.dedup();
        numbers.retain(|number| (*number as usize) < left.len());
        let all: Vec<Left> = numbers.iter().map(|number| left[*number as usize].clone()).collect();
        let taken = self.programs.take(&program.name, &all, &facts, &mut |_| {});
        for at in taken.gone {
            say(Event::Took { id: id.clone(), item: numbers[at], error: None });
        }
        for (at, why) in taken.stay {
            say(Event::Took { id: id.clone(), item: numbers[at], error: Some(why) });
        }
        if taken.copy.is_some() {
            self.note("leftovers", &id, &program.name, None);
        }
        // what stays can be tried again, with the same numbers
        self.left = Some((program, facts, left));
        say(Event::Done { id, state: Some(true), error: None, reboot: false });
    }

    fn put_back(&mut self, copy: &str, say: &mut dyn FnMut(Event)) {
        let id = copy_id(copy);
        say(Event::Step { id: id.clone() });
        let all = self.programs.copies();
        let name = all.into_iter().find(|one| one.id == copy).map_or(String::new(), |c| c.program);
        let back = self.programs.put_back(copy);
        let (error, reboot) = match back {
            Ok(back) if back.stay.is_empty() => (None, back.reboot),
            Ok(back) => (Some(back.stay.join("\n")), back.reboot),
            Err(e) => (Some(e.message), false),
        };
        self.note("restore", &id, &name, error.clone());
        say(Event::Done { id, state: Some(error.is_none()), error, reboot });
    }

    fn note(&self, action: &str, id: &str, name: &str, error: Option<String>) {
        self.history.add(&Entry {
            time: time::now(),
            source: "programs".into(),
            action: action.into(),
            id: id.into(),
            text: name.into(),
            ok: error.is_none(),
            error,
            changes: Vec::new(),
        });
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
