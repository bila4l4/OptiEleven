//! The page of tools without a window: what it asks, what it keeps, and the same on the made-up Windows.
#![cfg(feature = "demo")]

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use optieleven_app::demo_hands::{self, DemoHands};
use optieleven_app::hands::{self, HandOrder};
use optieleven_app::state::{Message, Order, Page, Settings, State};
use optieleven_app::tools::{ToolMessage, ToolTab, ToolWork, day_and_hour};
use optieleven_app::tray::TrayWork;
use optieleven_core::catalog::built_in;
use optieleven_core::icon::{Corner, Wants};
use optieleven_core::tools::defaults::{App, Apps, Kind};
use optieleven_core::tools::popups::{Blocked, Key, Notes, Seen};
use optieleven_core::tools::toolbox::Tool;

fn new(settings: Settings) -> State {
    State::new(built_in().tweaks, settings, "es-ES")
}

fn watching() -> Settings {
    Settings { popups: true, defaults: true, ..Settings::default() }
}

fn tell(state: &mut State, message: ToolMessage) -> Vec<Order> {
    state.update(Message::Tools(message))
}

fn work(all: impl IntoIterator<Item = ToolWork>) -> Vec<Order> {
    all.into_iter().map(|work| Order::Hand(HandOrder::Tools(work))).collect()
}

fn key(title: &str) -> Key {
    Key { program: "advert.exe".into(), class: "Popup".into(), title: title.into() }
}

fn seen(title: &str) -> Notes {
    Notes { seen: vec![Seen { key: key(title), times: 1, ..Seen::default() }] }
}

fn apps(name: &str) -> Apps {
    [(Kind::Browser, App { id: name.into(), name: name.into() })].into()
}

#[test]
fn nothing_is_watched_until_the_person_wants() {
    let mut state = new(Settings::default());
    let settings = state.settings();
    assert!(!settings.bar && !settings.popups && !settings.defaults);
    let mut first = work([ToolWork::There]);
    first.push(Order::Hand(HandOrder::Tray(TrayWork::Look)));
    assert_eq!(state.update(Message::Go(Page::Tools)), first);
    assert_eq!(tell(&mut state, ToolMessage::Tab(ToolTab::Popups)), []);
    // the apps are read, and nothing is kept
    let read = work([ToolWork::Defaults { keeps: false }]);
    assert_eq!(tell(&mut state, ToolMessage::Tab(ToolTab::Defaults)), read);
}

#[test]
fn the_switches_are_kept_and_the_icon_understands_them() {
    let mut state = new(Settings::default());
    tell(&mut state, ToolMessage::Tab(ToolTab::Popups));
    let orders = tell(&mut state, ToolMessage::Bar(true));
    let mut wanted = Settings { bar: true, ..Settings::default() };
    assert_eq!(orders[0], Order::Save(wanted.clone()));
    assert_eq!(orders[1..], work([ToolWork::Wake]));
    let orders = tell(&mut state, ToolMessage::WatchPopups(true));
    wanted.popups = true;
    assert_eq!(orders[0], Order::Save(wanted.clone()));
    assert_eq!(orders[1..], work([ToolWork::Wake, ToolWork::Popups]));
    tell(&mut state, ToolMessage::WatchDefaults(true));
    let folder = tempfile::tempdir().unwrap();
    state.settings().save(folder.path()).unwrap();
    let wants = Wants::load(folder.path());
    assert!(wants.bar && wants.popups && wants.defaults && !wants.low_memory);
    assert_eq!(&Settings::load(folder.path(), &[]), state.settings());
}

#[test]
fn the_meter_is_opened_by_the_icon_and_keeps_its_place() {
    let mut state = new(Settings::default());
    let orders = tell(&mut state, ToolMessage::Meter(true));
    let mut wanted = Settings { meter: true, ..Settings::default() };
    assert_eq!(orders[0], Order::Save(wanted.clone()));
    assert_eq!(orders[1..], work([ToolWork::Wake]));
    // the one that is open reads what is saved: nobody has to be told
    wanted.meter_corner = Corner::BottomRight;
    let orders = tell(&mut state, ToolMessage::MeterCorner(Corner::BottomRight));
    assert_eq!(orders, [Order::Save(wanted.clone())]);
    wanted.meter_fps = false;
    assert_eq!(tell(&mut state, ToolMessage::MeterFps(false)), [Order::Save(wanted.clone())]);
    let folder = tempfile::tempdir().unwrap();
    wanted.save(folder.path()).unwrap();
    let wants = Wants::load(folder.path());
    assert!(wants.meter && !wants.meter_fps);
    assert_eq!(wants.meter_corner, Corner::BottomRight);
    wanted.meter = false;
    assert_eq!(tell(&mut state, ToolMessage::Meter(false)), [Order::Save(wanted)]);
}

#[test]
fn nobody_looks_when_the_person_is_not_there() {
    let mut state = new(watching());
    state.update(Message::Go(Page::Tools));
    let look = work([ToolWork::Popups]);
    assert_eq!(tell(&mut state, ToolMessage::Tab(ToolTab::Popups)), look);
    let other = work([ToolWork::Rest, ToolWork::Defaults { keeps: true }]);
    assert_eq!(tell(&mut state, ToolMessage::Tab(ToolTab::Defaults)), other);
    assert_eq!(state.update(Message::Go(Page::History)), work([ToolWork::Rest]));
    assert_eq!(
        state.update(Message::Go(Page::Home)).iter().find(|o| work([ToolWork::Rest]).contains(o)),
        None
    );
    // it comes back to the same tab
    assert!(
        state
            .update(Message::Go(Page::Tools))
            .starts_with(&work([ToolWork::Defaults { keeps: true }]))
    );
}

#[test]
fn turning_it_off_deletes_what_was_noted() {
    let mut state = new(watching());
    tell(&mut state, ToolMessage::Tab(ToolTab::Popups));
    tell(&mut state, ToolMessage::Popups(seen("Sale"), Blocked::default()));
    let orders = tell(&mut state, ToolMessage::WatchPopups(false));
    assert_eq!(orders[1..], work([ToolWork::Rest, ToolWork::ForgetPopups]));
    assert!(state.tools().popups().is_none());
    // one that was on its way does not bring it back
    tell(&mut state, ToolMessage::Popups(seen("Sale"), Blocked::default()));
    assert!(state.tools().popups().is_none());

    tell(&mut state, ToolMessage::Tab(ToolTab::Defaults));
    tell(&mut state, ToolMessage::Defaults(apps("Edge"), apps("Firefox")));
    let orders = tell(&mut state, ToolMessage::WatchDefaults(false));
    // the one that reads ends before the file goes, or it would write it again
    let after = [ToolWork::Rest, ToolWork::ForgetDefaults, ToolWork::Defaults { keeps: false }];
    assert_eq!(orders[1..], work(after));
    tell(&mut state, ToolMessage::Defaults(apps("Edge"), apps("Firefox")));
    assert_eq!(state.tools().defaults(), Some(&(apps("Edge"), Apps::new())));
}

#[test]
fn a_window_is_blocked_at_once() {
    let mut state = new(watching());
    tell(&mut state, ToolMessage::Popups(seen("Sale"), Blocked::default()));
    let block = |on| ToolMessage::Block(key("Sale"), on);
    assert_eq!(tell(&mut state, block(true)), work([ToolWork::Block(key("Sale"), true)]));
    assert!(state.tools().popups().unwrap().1.has(&key("Sale")));
    tell(&mut state, block(false));
    assert!(!state.tools().popups().unwrap().1.has(&key("Sale")));
}

#[test]
fn an_app_that_changed_goes_back_or_stays() {
    let mut state = new(watching());
    tell(&mut state, ToolMessage::Defaults(apps("Edge"), apps("Firefox")));
    let old = apps("Firefox").remove(&Kind::Browser);
    let choose = tell(&mut state, ToolMessage::Choose(Kind::Browser));
    assert_eq!(choose, work([ToolWork::Choose(Kind::Browser, old)]));
    let accept = tell(&mut state, ToolMessage::Accept(Kind::Browser));
    assert_eq!(accept, work([ToolWork::Accept(Kind::Browser)]));
    assert!(state.tools().defaults().unwrap().1.is_empty());
    let choose = tell(&mut state, ToolMessage::Choose(Kind::Browser));
    assert_eq!(choose, work([ToolWork::Choose(Kind::Browser, None)]));
}

#[test]
fn it_says_when_windows_does_not_open_one() {
    let mut state = new(Settings::default());
    let open = tell(&mut state, ToolMessage::Open(Tool::Notes));
    assert_eq!(open, work([ToolWork::Open(Tool::Notes)]));
    tell(&mut state, ToolMessage::Failed(Tool::Notes));
    assert_eq!(state.notice().unwrap().text, "No se pudo abrir: Bloc de notas");
}

#[test]
fn the_search_finds_what_is_inside() {
    for (text, tab) in [
        ("calculadora", ToolTab::Shortcuts),
        ("anuncios", ToolTab::Popups),
        ("apps predeterminadas", ToolTab::Defaults),
    ] {
        let mut state = new(Settings::default());
        state.update(Message::Search(text.into()));
        let first = state.suggestions()[0].text.clone();
        state.update(Message::Chosen(first));
        assert_eq!((state.page(), state.tools().tab()), (Page::Tools, tab), "{text}");
    }
}

#[test]
fn when_it_was() {
    assert_eq!(day_and_hour("2026-12-29T18:05:09"), Some(("2026-12-29", "18:05")));
    assert_eq!(day_and_hour(""), None);
    assert_eq!(day_and_hour("ñañañañañaña"), None);
}

// ---------- the threads, with the files that the icon and the page share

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

    fn ask(&self, work: ToolWork) {
        self.orders.send(HandOrder::Tools(work)).unwrap();
    }

    fn popups(&self) -> (Notes, Blocked) {
        match self.heard.recv_timeout(Duration::from_secs(30)).expect("it stopped") {
            Message::Tools(ToolMessage::Popups(notes, blocked)) => (notes, blocked),
            other => panic!("{other:?}"),
        }
    }

    fn defaults(&self) -> (Apps, Apps) {
        match self.heard.recv_timeout(Duration::from_secs(30)).expect("it stopped") {
            Message::Tools(ToolMessage::Defaults(now, before)) => (now, before),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn what_is_blocked_is_written() {
    let pc = Pc::new();
    pc.ask(ToolWork::Popups);
    let (notes, blocked) = pc.popups();
    let free = notes.seen.iter().find(|one| !blocked.has(&one.key)).unwrap().key.clone();
    pc.ask(ToolWork::Rest);
    pc.ask(ToolWork::Block(free.clone(), true));
    assert!(pc.popups().1.has(&free));
    pc.ask(ToolWork::Popups);
    assert!(pc.popups().1.has(&free));
    pc.ask(ToolWork::ForgetPopups);
    std::thread::sleep(Duration::from_millis(300));
    pc.ask(ToolWork::Popups);
    assert_eq!(pc.popups(), (Notes::default(), Blocked::default()));
}

#[test]
fn an_app_that_is_fine_is_not_said_again() {
    let pc = Pc::new();
    pc.ask(ToolWork::Defaults { keeps: true });
    let (now, before) = pc.defaults();
    assert_eq!(now.len(), Kind::ALL.len());
    assert_eq!(before.keys().collect::<Vec<_>>(), [&Kind::Browser]);
    pc.ask(ToolWork::Rest);
    pc.ask(ToolWork::Accept(Kind::Browser));
    assert_eq!(pc.defaults(), (now.clone(), Apps::new()));
    // without the wish of the person, only what there is now
    pc.ask(ToolWork::ForgetDefaults);
    pc.ask(ToolWork::Defaults { keeps: false });
    assert_eq!(pc.defaults(), (now, Apps::new()));
}
