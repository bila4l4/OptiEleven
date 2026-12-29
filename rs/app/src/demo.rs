//! A made-up Windows, to see the window without changing anything of the PC.

use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use optieleven_admin::work::Work;
use optieleven_core::catalog::built_in;
use optieleven_core::engine::Engine;
use optieleven_core::fake::{FakePrograms, FakeSystem};
use optieleven_core::history::{Entry, History};
use optieleven_core::link::{Event, Request};
use optieleven_core::repair::{Ending, Going, Repair};
use optieleven_core::special::special;
use optieleven_core::store::Store;
use tempfile::TempDir;

use crate::demo_check::DemoDoctor;
use crate::demo_files::DemoTools;
use crate::demo_games;
use crate::demo_hands::{self, DemoHands};
use crate::state::{Message, Settings};
use crate::worker::{self, Orders, Place, Say};

/// Already applied when it opens.
const APPLIED: [&str; 5] =
    ["game-mouse", "priv-widgets", "priv-feedback", "perf-bgapps", "wu-delivery"];

/// It fails, to see how that looks.
const FAILS: &str = r"HKCU:\Control Panel\Accessibility\StickyKeys\Flags";

pub struct Demo {
    work: Work<FakeSystem>,
    /// How long each change takes.
    pace: Duration,
    /// The servers of names in use, for the hands too.
    dns: Arc<Mutex<Vec<IpAddr>>>,
    _folder: TempDir,
}

impl Demo {
    pub fn new(pace: Duration, programs: Arc<FakePrograms>) -> Self {
        let folder = tempfile::tempdir().expect("the temporary folder can be written");
        let mut sys = FakeSystem::default();
        sys.fail_on.insert(FAILS.into());
        let mut work = Work {
            sys,
            store: Store::open(&folder.path().join("backup.json")).expect("the folder is new"),
            history: History::open(&folder.path().join("history.jsonl"), &[]),
            catalog: built_in().tweaks,
            other_account: false,
            programs: Box::new(programs),
            left: None,
            names: folder.path().join("dns.json"),
            specials: special,
            today: || "2026-12-28".into(),
            waiting: None,
            without_point: true,
        };
        for one in demo_hands::openings() {
            work.sys.opens(one.from, &one.name, one.on);
        }
        work.sys.junk = demo_hands::junk_of_windows();
        work.sys.adapters = vec![demo_hands::adapter()];
        work.sys.endings = [
            (Repair::Files, Ending::Fixed),
            (Repair::Network, Ending::Restart),
            (Repair::Updates, Ending::Done),
            (Repair::Components, Ending::Done),
            (Repair::Names, Ending::Done),
        ]
        .into();
        let ids = APPLIED.iter().map(|id| id.to_string()).collect();
        work.answer(Request::Apply { ids }, &mut |_| {});
        work.without_point = false;
        Self { work, pace, dns: Arc::default(), _folder: folder }
    }

    pub fn sharing(self, dns: Arc<Mutex<Vec<IpAddr>>>) -> Self {
        Self { dns, ..self }
    }

    /// The made-up repair ends at once: the way there is told here.
    fn repair(&self, repair: Repair, say: &Say) {
        let steps = if repair == Repair::Files { 2 } else { 1 };
        say(Message::Admin(Event::Step { id: repair.id() }));
        for step in 1..=steps {
            for percent in (0..=100).step_by(4) {
                std::thread::sleep(self.pace / 6);
                let going = Going { step, steps, percent };
                say(Message::Admin(Event::Going { id: repair.id(), going }));
            }
        }
    }
}

impl Place for Demo {
    fn read(&mut self, ids: &[String], say: &Say) {
        let work = &mut self.work;
        let engine = Engine {
            sys: &mut work.sys,
            store: &mut work.store,
            other_account: false,
            specials: work.specials,
        };
        let asked = work.catalog.iter().filter(|t| ids.contains(&t.id));
        let state = |t| engine.check(t).ok().flatten().or(Some(false));
        say(Message::Read(asked.map(|t| (t.id.clone(), state(t))).collect()));
    }

    fn history(&mut self) -> Vec<Entry> {
        self.work.history.all()
    }

    fn save(&mut self, _: &Settings) {}

    fn send(&mut self, request: Request, say: &Say) {
        let pace = self.pace;
        if let Request::Repair { repair } = request {
            self.repair(repair, say);
        }
        self.work.answer(request, &mut |event| {
            let waits = matches!(event, Event::Step { .. } | Event::Point);
            say(Message::Admin(event));
            if waits {
                std::thread::sleep(pace);
            }
        });
        let now = self.work.sys.adapters[0].own.clone();
        *self.dns.lock().expect("nobody panics") = now;
    }
}

/// The made-up PC in its threads.
pub fn start(pace: Duration, say: impl Fn(Message) + Send + Sync + 'static) -> Orders {
    let folder = Arc::new(tempfile::tempdir().expect("the temporary folder can be written"));
    let programs = Arc::new(demo_hands::programs(pace, false));
    let seen = programs.clone();
    let dns: Arc<Mutex<Vec<IpAddr>>> = Arc::default();
    let own = dns.clone();
    worker::start(
        move || Demo::new(pace, programs).sharing(dns),
        move || demo_games::shelf(&folder),
        move || demo_games::asker(pace),
        move || DemoTools::new(pace),
        move || DemoDoctor::new(pace),
        move || DemoHands::new(pace, seen).sharing(own),
        say,
    )
}
