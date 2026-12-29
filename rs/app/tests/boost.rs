//! The small window without a window: its parts, the programs that are open, the quick scan, and the same on the made-up Windows.
#![cfg(feature = "demo")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use optieleven_app::boost::{BoostMessage, BoostTab, BoostWork, Running, Scan};
use optieleven_app::demo_hands::{self, DemoHands};
use optieleven_app::hands::{self, HandOrder};
use optieleven_app::space::CleanTab;
use optieleven_app::spots::Spot;
use optieleven_app::start::Start;
use optieleven_app::state::{Message, Order, Page, Settings, State, Tab};
use optieleven_app::tray::{TrayMessage, TrayWork};
use optieleven_core::catalog::built_in;
use optieleven_core::files::answer::Defender;
use optieleven_core::tools::running::Open;

fn new() -> State {
    State::new(built_in().tweaks, Settings::default(), "es-ES")
}

fn tell(state: &mut State, message: BoostMessage) -> Vec<Order> {
    state.update(Message::Boost(message))
}

fn work(work: BoostWork) -> Order {
    Order::Hand(HandOrder::Boost(work))
}

fn running(name: &str, bytes: u64) -> Running {
    Running { open: Open { program: path(name), name: name.into(), bytes }, icon: None }
}

fn path(name: &str) -> PathBuf {
    Path::new(r"C:\Programs").join(name)
}

fn names(state: &State) -> Vec<&str> {
    state.boost().programs().unwrap().iter().map(|one| one.open.name.as_str()).collect()
}

#[test]
fn it_looks_at_the_programs_only_where_they_are_seen() {
    let mut state = new();
    assert!(state.update(Message::Small).contains(&work(BoostWork::Programs)));
    let tab = |tab| BoostMessage::Tab(tab);
    assert_eq!(tell(&mut state, tab(BoostTab::Apps)), []);
    assert_eq!(tell(&mut state, tab(BoostTab::Space)), [work(BoostWork::Rest)]);
    assert_eq!(tell(&mut state, tab(BoostTab::Protect)), []);
    assert_eq!(tell(&mut state, tab(BoostTab::Apps)), [work(BoostWork::Programs)]);
    // the shortcuts are the ones of the whole window
    assert!(tell(&mut state, tab(BoostTab::Tools)).len() > 1);
    assert_eq!(state.boost().tab(), BoostTab::Tools);
}

#[test]
fn each_program_stays_in_its_row() {
    let mut state = new();
    tell(&mut state, BoostMessage::Programs(vec![running("a", 9), running("b", 5)]));
    let later = vec![running("c", 20), running("b", 10), running("a", 1)];
    tell(&mut state, BoostMessage::Programs(later));
    assert_eq!(names(&state), ["a", "b", "c"]);
}

#[test]
fn a_program_is_forced_only_after_it_was_asked() {
    let mut state = new();
    tell(&mut state, BoostMessage::Programs(vec![running("a", 9), running("b", 5)]));
    assert_eq!(tell(&mut state, BoostMessage::End(path("a"))), []);
    let close = BoostMessage::Close(path("a"));
    assert_eq!(tell(&mut state, close.clone()), [work(BoostWork::Close(path("a")))]);
    assert_eq!(tell(&mut state, close), [], "it is asked once");
    tell(&mut state, BoostMessage::Closed(path("a"), false));
    let one = &state.boost().programs().unwrap()[0].open;
    assert!(state.boost().stays(one) && !state.boost().is_closing(one));
    let end = BoostMessage::End(path("a"));
    assert_eq!(tell(&mut state, end), [work(BoostWork::End(path("a")))]);
    tell(&mut state, BoostMessage::Closed(path("a"), true));
    assert_eq!(names(&state), ["b"]);
    // the same one, open again, was not asked
    tell(&mut state, BoostMessage::Programs(vec![running("a", 9)]));
    assert_eq!(tell(&mut state, BoostMessage::End(path("a"))), []);
}

#[test]
fn the_scan_can_be_stopped_and_a_late_answer_is_not_heard() {
    let mut state = new();
    assert_eq!(tell(&mut state, BoostMessage::Scan), [work(BoostWork::Scan)]);
    assert_eq!(tell(&mut state, BoostMessage::Scan), []);
    assert_eq!(tell(&mut state, BoostMessage::StopScan), [work(BoostWork::StopScan)]);
    tell(&mut state, BoostMessage::Scanned(Defender::Clean));
    assert_eq!(*state.boost().scan(), Scan::Idle);
    tell(&mut state, BoostMessage::Scan);
    tell(&mut state, BoostMessage::Scanned(Defender::Threat(None)));
    assert_eq!(*state.boost().scan(), Scan::Ended(Defender::Threat(None)));
}

#[test]
fn a_row_opens_the_whole_window_there() {
    let mut state = new();
    let spot = Spot::Clean(CleanTab::Large);
    let orders = state.update(Message::Tray(TrayMessage::At(spot)));
    assert_eq!(orders, [Order::Hand(HandOrder::Tray(TrayWork::At(spot)))]);
    state.update(Message::Place(spot));
    assert_eq!((state.page(), state.space().tab()), (Page::Clean, CleanTab::Large));
    state.update(Message::Place(Spot::Optimize(Tab::Startup)));
    assert_eq!((state.page(), state.tab()), (Page::Optimize, Tab::Startup));
}

#[test]
fn a_part_travels_as_a_word_and_as_a_number() {
    let of = |words: &str| Start::of(words.split_whitespace().map(str::to_string));
    let spot = Spot::Clean(CleanTab::Large);
    let whole = of("--page clean.large");
    assert_eq!((whole.page, whole.part, whole.tab), (Some(Page::Clean), Some(spot), None));
    let small = of("--small --page apps");
    assert_eq!((small.page, small.part, small.tab), (None, None, Some(BoostTab::Apps)));
    assert_eq!(Spot::numbered(spot.number()), Some(spot));
    assert_eq!(Spot::numbered(usize::MAX), None);
}

/// The other window may have changed something else in the meantime.
#[test]
fn a_window_keeps_only_what_it_changed() {
    let folder = tempfile::tempdir().unwrap();
    let before = Settings::default();
    Settings { popups: true, ..before.clone() }.save(folder.path()).unwrap();
    let mine = Settings { low_memory: true, ..before.clone() };
    mine.save_changes(&before, folder.path()).unwrap();
    let now = Settings::load(folder.path(), &[]);
    assert!(now.popups && now.low_memory);
}

struct Pc {
    orders: Sender<HandOrder>,
    heard: Receiver<Message>,
}

impl Pc {
    fn new() -> Self {
        let (say, heard) = channel();
        let programs = Arc::new(demo_hands::programs(Duration::ZERO, false));
        let hands = move || DemoHands::new(Duration::ZERO, programs);
        let say = move |message| say.send(message).unwrap_or_default();
        Self { orders: hands::start(hands, Arc::new(say)), heard }
    }

    fn ask(&self, work: BoostWork) -> BoostMessage {
        self.orders.send(HandOrder::Boost(work)).unwrap();
        match self.heard.recv_timeout(Duration::from_secs(30)).expect("it stopped") {
            Message::Boost(message) => message,
            other => panic!("{other:?}"),
        }
    }

    fn programs(&self) -> Vec<Running> {
        match self.ask(BoostWork::Programs) {
            BoostMessage::Programs(all) => all,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn on_the_made_up_pc_one_stays_open_until_it_is_forced() {
    let pc = Pc::new();
    let all = pc.programs();
    let program = |end: &str| {
        all.iter().find(|one| one.open.program.ends_with(end)).unwrap().open.program.clone()
    };
    let (steam, writer) = (program("steam.exe"), program("writer.exe"));
    let closed = |program: &PathBuf, gone| BoostMessage::Closed(program.clone(), gone);
    pc.orders.send(HandOrder::Boost(BoostWork::Rest)).unwrap();
    assert_eq!(pc.ask(BoostWork::Close(steam.clone())), closed(&steam, true));
    assert_eq!(pc.ask(BoostWork::Close(writer.clone())), closed(&writer, false));
    assert_eq!(pc.ask(BoostWork::End(writer.clone())), closed(&writer, true));
    assert_eq!(pc.programs().len(), all.len() - 2);
    pc.orders.send(HandOrder::Boost(BoostWork::Rest)).unwrap();
    assert_eq!(pc.ask(BoostWork::Scan), BoostMessage::Scanned(Defender::Clean));
}
