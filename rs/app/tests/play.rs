//! The game session and the measures of FPS, without a window.
#![cfg(feature = "demo")]

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use optieleven_app::demo;
use optieleven_app::games::GameMessage;
use optieleven_app::hands::HandOrder;
use optieleven_app::play::{
    Doing, GameTab, Measuring, Picks, PlayMessage, PlayWork, known_as, warnings, without_exe,
};
use optieleven_app::state::{Dialog, Gone, Message, Order, Page, Settings, State};
use optieleven_app::worker::Orders;
use optieleven_core::catalog::built_in;
use optieleven_core::fps::record::Stage;
use optieleven_core::fps::{Busy, Drawn, Load, Measure};
use optieleven_core::link::{Event, Request};
use optieleven_core::live::Seen;
use optieleven_core::session::person::{Closed, Mine, Running};
use optieleven_core::session::{Kept, OldApp, Rest};

fn state() -> State {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    state.update(Message::Go(Page::Games));
    state
}

fn work(work: PlayWork) -> Order {
    Order::Hand(HandOrder::Play(work))
}

fn tell(state: &mut State, message: PlayMessage) -> Vec<Order> {
    state.update(Message::Play(message))
}

fn admin(state: &mut State, event: Event) -> Vec<Order> {
    state.update(Message::Admin(event))
}

fn done(id: &str, error: Option<&str>) -> Event {
    let error = error.map(str::to_string);
    Event::Done { id: id.into(), state: Some(error.is_none()), error, reboot: false }
}

fn closed(name: &str) -> Closed {
    Closed { name: name.into(), opens: vec![r"C:\a.exe".into()] }
}

fn looked(mine: Option<Mine>, kept: Option<Kept>) -> PlayMessage {
    let running = ["OneDrive", "Discord"].map(|name| Running { name, bytes: 1 << 20 });
    PlayMessage::Looked { running: running.into(), mine, kept }
}

/// With the page of the session open and read.
fn in_session() -> State {
    let mut state = state();
    assert_eq!(tell(&mut state, PlayMessage::Tab(GameTab::Session)), [work(PlayWork::Look)]);
    assert!(!state.play().session().can_start(), "nothing is known yet");
    tell(&mut state, looked(None, None));
    state
}

fn pause() -> Order {
    Order::Send(Request::Pause { rests: Rest::USUAL.into(), power: true })
}

#[test]
fn a_session_pauses_closes_and_gives_back() {
    let mut state = in_session();
    assert_eq!(tell(&mut state, PlayMessage::Start), [pause()]);
    assert_eq!(state.play().session().doing(), Doing::Pausing);
    // pressed twice
    assert_eq!(tell(&mut state, PlayMessage::Start), []);
    // only what is open and is chosen
    let close = work(PlayWork::Close(vec!["OneDrive"]));
    assert_eq!(admin(&mut state, done("session|start", None)), [close]);
    assert_eq!(admin(&mut state, Event::End), [Order::ReadHistory]);
    let mine =
        Mine { since: "2026-12-29T21:04:00".into(), apps: vec![closed("OneDrive")], freed: 9 };
    assert_eq!(tell(&mut state, PlayMessage::Closed(Ok(mine.clone()))), [work(PlayWork::Look)]);
    let kept = Kept {
        services: Some(vec!["BITS".into(), "DiagTrack".into()]),
        needing: None,
        mode: Some("0".into()),
        ..Kept::default()
    };
    tell(&mut state, looked(Some(mine), Some(kept)));
    let on = state.play().session().on().unwrap();
    assert_eq!((&on.rests[..], on.power, on.freed), (&Rest::USUAL[..], true, 9));
    assert!(!state.play().session().can_start());

    assert_eq!(tell(&mut state, PlayMessage::End), [Order::Send(Request::Resume)]);
    let open = work(PlayWork::OpenAgain(vec![closed("OneDrive")]));
    assert_eq!(admin(&mut state, done("session|end", None)), [open]);
    admin(&mut state, Event::End);
    assert_eq!(tell(&mut state, PlayMessage::Opened(vec![])), [work(PlayWork::Look)]);
    tell(&mut state, looked(None, None));
    assert!(state.play().session().on().is_none() && state.play().session().problems().is_empty());
}

#[test]
fn without_permission_it_does_what_needs_none() {
    let mut state = in_session();
    tell(&mut state, PlayMessage::Start);
    let orders = state.update(Message::AdminGone(Gone::Refused));
    assert!(orders.contains(&work(PlayWork::Close(vec!["OneDrive"]))), "{orders:?}");
    assert_eq!(state.play().session().problems().len(), 1);
    let mine = Mine { apps: vec![closed("OneDrive")], ..Mine::default() };
    tell(&mut state, PlayMessage::Closed(Ok(mine.clone())));
    tell(&mut state, looked(Some(mine), None));
    // nothing was paused: it ends without asking
    let open = work(PlayWork::OpenAgain(vec![closed("OneDrive")]));
    assert_eq!(tell(&mut state, PlayMessage::End), [open]);

    // and with nothing to close, there is no session
    let mut state = in_session();
    tell(&mut state, PlayMessage::App("OneDrive", false));
    tell(&mut state, PlayMessage::Start);
    let orders = state.update(Message::AdminGone(Gone::Refused));
    assert!(!orders.iter().any(|order| matches!(order, Order::Hand(_))), "{orders:?}");
    assert_eq!(state.play().session().doing(), Doing::Nothing);
}

#[test]
fn what_could_not_be_given_back_can_be_tried_again() {
    let mut state = in_session();
    // of 2.9: its programs are in the same file
    let old = OldApp { name: "Discord".into(), paths: Some(vec![r"C:\d.exe".into()]) };
    let kept = Kept {
        since: "2026-12-20T20:00:00".into(),
        apps: Some(vec![old]),
        services: Some(vec!["wuauserv".into()]),
        needing: None,
        mode: None,
    };
    tell(&mut state, looked(None, Some(kept.clone())));
    assert_eq!(state.play().session().on().unwrap().since, kept.since);
    tell(&mut state, PlayMessage::End);
    let orders = admin(&mut state, done("session|end", Some("wuauserv: acceso denegado")));
    let wanted = Closed { name: "Discord".into(), opens: vec![r"C:\d.exe".into()] };
    assert_eq!(orders, [work(PlayWork::OpenAgain(vec![wanted]))]);
    admin(&mut state, Event::End);
    tell(&mut state, PlayMessage::Opened(vec!["Discord".into()]));
    tell(&mut state, looked(None, Some(Kept { apps: None, ..kept })));
    let problems = state.play().session().problems();
    assert_eq!(problems, ["wuauserv: acceso denegado", "No se pudo abrir Discord."]);
    assert_eq!(tell(&mut state, PlayMessage::End), [Order::Send(Request::Resume)]);
}

#[test]
fn keeps_what_the_person_chose() {
    let mut state = in_session();
    tell(&mut state, PlayMessage::App("Discord", true));
    tell(&mut state, PlayMessage::Rest(Rest::Telemetry, false));
    let orders = tell(&mut state, PlayMessage::Power(false));
    let [Order::Save(settings)] = &orders[..] else { panic!("{orders:?}") };
    let picks = settings.session.clone().unwrap();
    assert_eq!((picks.rests.clone(), picks.power), (vec![Rest::Updates], false));
    assert!(picks.apps.contains(&"Discord".to_string()));
    let folder = tempfile::tempdir().unwrap();
    settings.save(folder.path()).unwrap();
    assert_eq!(Settings::load(folder.path(), &[]).session, Some(picks));
    let state = State::new(built_in().tweaks, settings.clone(), "es-ES");
    assert!(!state.play().session().picks().power);
    assert!(Picks::default().power);
}

#[test]
fn frees_memory_without_a_session() {
    let mut state = in_session();
    assert_eq!(tell(&mut state, PlayMessage::Free), [work(PlayWork::Free)]);
    assert_eq!(tell(&mut state, PlayMessage::Free), []);
    tell(&mut state, PlayMessage::Freed(5));
    assert_eq!(state.play().session().freed(), Some(Some(5)));
}

fn seen(front: u32) -> PlayMessage {
    let load = Load { card: Some((97.0, 8.0)), heat: Some(88), free: Some(0.7) };
    let time = "2026-12-29T22:00:00".into();
    let front = [(front, 50)].into();
    let seen = Seen { time, front, load, screens: vec![144.0], own: 1, ..Seen::default() };
    PlayMessage::Watched(Box::new(seen))
}

fn drew() -> Event {
    let one = Drawn {
        program: "Juego.exe".into(),
        process: 7,
        images: 6000,
        seconds: 60.0,
        fps: 110.0,
        low: 70.0,
        gpu: Some(98.0),
        line: vec![110; 60],
    };
    Event::Drew { all: vec![one] }
}

fn left(stage: Stage, seconds: u32) -> Event {
    Event::Left { stage, seconds }
}

/// With the page of the measures open, and one of before.
fn in_fps() -> State {
    let mut state = state();
    assert_eq!(tell(&mut state, PlayMessage::Tab(GameTab::Fps)), [work(PlayWork::Measures)]);
    let old = Measure { game: "juego.exe".into(), fps: 100.0, low: 60.0, ..Measure::default() };
    tell(&mut state, PlayMessage::Measures(vec![old]));
    state
}

#[test]
fn measures_a_game() {
    let mut state = in_fps();
    assert_eq!(tell(&mut state, PlayMessage::Measure), [Order::Send(Request::Measure)]);
    assert_eq!(tell(&mut state, PlayMessage::Measure), []);
    admin(&mut state, Event::Step { id: "fps|measure".into() });
    assert_eq!(admin(&mut state, left(Stage::Wait, 10)), []);
    assert_eq!(*state.play().fps().now(), Measuring::Going(Stage::Wait, 10));
    // what is in front only counts while it is measured
    assert_eq!(admin(&mut state, left(Stage::Record, 60)), [work(PlayWork::Watch)]);
    assert_eq!(admin(&mut state, left(Stage::Record, 59)), []);
    assert_eq!(admin(&mut state, drew()), [work(PlayWork::Rest(true))]);
    admin(&mut state, done("fps|measure", None));
    admin(&mut state, Event::End);
    assert_eq!(*state.play().fps().now(), Measuring::Thinking);
    let orders = tell(&mut state, seen(7));
    let [Order::Hand(HandOrder::Play(PlayWork::Keep(all)))] = &orders[..] else {
        panic!("{orders:?}")
    };
    assert_eq!((all.len(), all[0].game.as_str(), all[0].fps), (2, "Juego.exe", 110.0));
    assert_eq!((all[0].limit.as_deref(), all[0].tweaks), (Some("gpu"), Some(0)));
    assert_eq!(warnings(&all[0]).len(), 3);
    let fps = state.play().fps();
    assert_eq!(*fps.now(), Measuring::Idle);
    assert_eq!(fps.change(0).unwrap().0, 10.0);
    assert_eq!(fps.change(1), None);
}

#[test]
fn says_when_there_was_no_game() {
    let mut state = in_fps();
    tell(&mut state, PlayMessage::Measure);
    admin(&mut state, left(Stage::Record, 60));
    // the person stayed in this window, and it is seen before what was drawn comes
    tell(&mut state, seen(1));
    admin(&mut state, drew());
    let now = state.play().fps().now().clone();
    assert!(matches!(&now, Measuring::Failed(why) if why.contains("ningún juego")), "{now:?}");
    assert_eq!(state.play().fps().all().unwrap().len(), 1);
}

#[test]
fn a_measure_can_be_cancelled() {
    let mut state = in_fps();
    tell(&mut state, PlayMessage::Measure);
    admin(&mut state, left(Stage::Record, 30));
    let orders = tell(&mut state, PlayMessage::Cancel);
    assert_eq!(orders, [work(PlayWork::Rest(false)), Order::Send(Request::Stop)]);
    // what comes late is of nobody
    tell(&mut state, seen(7));
    admin(&mut state, Event::Drew { all: vec![] });
    assert_eq!(*state.play().fps().now(), Measuring::Cancelling);
    admin(&mut state, Event::End);
    assert_eq!(*state.play().fps().now(), Measuring::Idle);
    assert_eq!(state.play().fps().all().unwrap().len(), 1);
}

#[test]
fn one_that_waits_for_another_change_is_not_made_after_cancelling() {
    let mut state = in_fps();
    state.update(Message::Read(vec![("ui-ext".into(), Some(false))]));
    state.update(Message::Switch("ui-ext".into(), true));
    assert_eq!(tell(&mut state, PlayMessage::Measure), []);
    assert_eq!(tell(&mut state, PlayMessage::Cancel), []);
    assert_eq!(*state.play().fps().now(), Measuring::Idle);
    let orders = admin(&mut state, Event::End);
    assert!(!orders.iter().any(|order| matches!(order, Order::Send(_))), "{orders:?}");
}

#[test]
fn a_measure_that_cannot_be_made_says_why() {
    let mut state = in_fps();
    tell(&mut state, PlayMessage::Measure);
    state.update(Message::AdminGone(Gone::Refused));
    assert!(matches!(state.play().fps().now(), Measuring::Failed(_)));
    tell(&mut state, PlayMessage::Measure);
    admin(&mut state, left(Stage::Record, 60));
    let orders = state.update(Message::AdminGone(Gone::Lost));
    assert!(orders.contains(&work(PlayWork::Rest(false))), "{orders:?}");
}

#[test]
fn asks_before_deleting_the_measures() {
    let mut state = in_fps();
    assert_eq!(tell(&mut state, PlayMessage::Forget), []);
    assert_eq!(state.dialog(), Some(&Dialog::ForgetMeasures));
    assert_eq!(state.update(Message::Yes), [work(PlayWork::Keep(vec![]))]);
    assert_eq!(state.play().fps().all(), Some(&[][..]));
}

#[test]
fn the_search_goes_to_its_part_and_a_game_to_the_list() {
    let mut state = state();
    state.update(Message::Search("booster".into()));
    state.update(Message::Chosen("Sesión de juego".into()));
    assert_eq!((state.page(), state.play().tab()), (Page::Games, GameTab::Session));
    state.update(Message::Games(GameMessage::Open("x".into())));
    assert_eq!(state.play().tab(), GameTab::Mine);
}

#[test]
fn names_as_people_know_them() {
    assert_eq!(without_exe("Juego.EXE"), "Juego");
    assert_eq!(without_exe(".exe"), ".exe");
    assert_eq!(without_exe("ñ"), "ñ");
    let of = |name: &str| known_as(&Busy { name: name.into(), percent: 3.0 }).0.to_string();
    assert_eq!(of("MsMpEng.exe"), "antivirus de Windows");
    assert_eq!(of("chrome.exe"), "chrome");
}

struct Window {
    state: State,
    orders: Orders,
    heard: Receiver<Message>,
}

impl Window {
    fn tell(&mut self, message: Message) {
        for order in self.state.update(message) {
            self.orders.send(order);
        }
    }

    fn until(&mut self, ready: impl Fn(&State) -> bool) {
        while !ready(&self.state) {
            let message = self.heard.recv_timeout(Duration::from_secs(20)).expect("it answers");
            self.tell(message);
        }
    }
}

#[test]
fn the_demo_plays_and_measures() {
    let (say, heard) = channel();
    let orders = demo::start(Duration::ZERO, move |message| {
        let _ = say.send(message);
    });
    let state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    let mut window = Window { state, orders, heard };
    window.tell(Message::Go(Page::Games));
    window.tell(Message::Play(PlayMessage::Tab(GameTab::Session)));
    window.until(|state| state.play().session().can_start());
    window.tell(Message::Play(PlayMessage::Start));
    window.until(|state| {
        let session = state.play().session();
        session.on().is_some_and(|on| on.power && on.rests.len() == 2 && on.apps.len() == 3)
    });
    window.tell(Message::Play(PlayMessage::End));
    window.until(|state| {
        let session = state.play().session();
        session.on().is_none() && session.doing() == Doing::Nothing
    });
    assert_eq!(window.state.play().session().problems(), [""; 0]);
    window.tell(Message::Play(PlayMessage::Tab(GameTab::Fps)));
    window.until(|state| state.play().fps().all().is_some());
    window.tell(Message::Play(PlayMessage::Measure));
    window.until(|state| state.play().fps().all().is_some_and(|all| all.len() == 4));
    assert_eq!(window.state.play().fps().all().unwrap()[0].busy.as_ref().unwrap().len(), 2);
}
