//! The first page: what it says, and what it asks.
#![cfg(feature = "demo")]

use optieleven_app::games::{Finding, GameMessage, GameOrder};
use optieleven_app::hands::HandOrder;
use optieleven_app::home::{HomeMessage, Matter};
use optieleven_app::play::{PlayMessage, PlayWork};
use optieleven_app::state::{Message, Order, Page, Settings, State, Tab};
use optieleven_core::catalog::built_in;
use optieleven_core::games::library::{Game, Store};
use optieleven_core::history::Entry;
use optieleven_core::link::{Event, Request};
use optieleven_core::meter::{Disk, Pulse};
use optieleven_core::session::Kept;

fn state() -> State {
    State::new(built_in().tweaks, Settings::default(), "es")
}

/// All of them known, and only those off.
fn with_off(off: &[&str]) -> State {
    let mut state = state();
    let all = state.tweaks().iter().map(|t| (t.id.clone(), Some(!off.contains(&&*t.id)))).collect();
    state.update(Message::Read(all));
    state
}

fn entry(id: &str, action: &str, time: &str) -> Entry {
    Entry {
        time: time.into(),
        source: "tweak".into(),
        action: action.into(),
        id: id.into(),
        text: String::new(),
        ok: true,
        error: None,
        changes: Vec::new(),
        sent: None,
    }
}

fn hand(order: HandOrder) -> Order {
    Order::Hand(order)
}

fn game(id: u32, name: &str, played: u64) -> Game {
    Game {
        id: format!("steam:{id}"),
        name: name.into(),
        store: Store::Steam,
        steam: Some(id),
        folder: None,
        exe: None,
        cover: None,
        wide: Some(format!(r"C:\Steam\{id}.jpg").into()),
        by_hand: false,
        played,
    }
}

fn found(games: Vec<Game>) -> Message {
    Message::Games(GameMessage::Found(Box::new(Finding { games, ..Finding::default() })))
}

#[test]
fn it_is_the_first_page_and_only_asks_while_it_is_seen() {
    let mut s = state();
    assert_eq!(s.page(), Page::Home);
    let orders = s.update(Message::Go(Page::Home));
    assert_eq!(
        orders,
        [
            hand(HandOrder::Play(PlayWork::Look)),
            hand(HandOrder::Measure),
            hand(HandOrder::Pulse(true))
        ]
    );
    let now = Pulse { processor: Some(12.0), ..Pulse::default() };
    assert_eq!(s.update(Message::Home(HomeMessage::Now(now.clone()))), []);
    assert_eq!(*s.home().pulse(), now);
    assert!(s.update(Message::Go(Page::History)).contains(&hand(HandOrder::Pulse(false))));
    assert_eq!(s.update(Message::Go(Page::Files)), []);
    // also when the way out is not the menu
    s.update(Message::Go(Page::Home));
    s.update(Message::Search("deshacer".into()));
    assert!(s.update(Message::Chosen(String::new())).contains(&hand(HandOrder::Pulse(false))));
}

#[test]
fn says_the_first_thing_that_matters() {
    assert_eq!(state().matter(), None, "Windows has not answered yet");
    assert_eq!(with_off(&[]).matter(), Some(Matter::NotLooked));
    let recommended = {
        let s = with_off(&[]);
        s.shown(Tab::Recommended)[0].id.clone()
    };
    let mut s = with_off(&[&recommended]);
    assert_eq!(s.matter(), Some(Matter::Missing(1)));
    let disk = Disk { letter: 'C', free: 9 << 30, size: 500 << 30 };
    let pulse = Pulse { disk: Some(disk), ..Pulse::default() };
    s.update(Message::Home(HomeMessage::Now(pulse)));
    assert_eq!(s.matter(), Some(Matter::LowDisk(disk)));
    s.update(Message::HistoryRead(vec![entry(&recommended, "apply", "2026-12-20T10:00:00")]));
    assert_eq!(s.matter(), Some(Matter::Undone(vec![recommended.clone()])));
    let kept = Kept { since: "2026-12-29T10:00:00".into(), ..Kept::default() };
    let looked = PlayMessage::Looked { running: Vec::new(), mine: None, kept: Some(kept) };
    s.update(Message::Play(looked));
    assert_eq!(s.matter(), Some(Matter::Session));
}

#[test]
fn what_windows_changed_back_is_applied_again() {
    let mut s = with_off(&["ui-ext", "ui-endtask"]);
    s.update(Message::HistoryRead(vec![
        entry("ui-ext", "apply", "2026-12-20T10:00:00"),
        // the person undid this one: Windows did nothing
        entry("ui-endtask", "apply", "2026-12-20T10:00:00"),
        entry("ui-endtask", "revert", "2026-12-21T10:00:00"),
    ]));
    assert_eq!(s.matter(), Some(Matter::Undone(vec!["ui-ext".into()])));
    let orders = s.update(Message::Home(HomeMessage::Again));
    assert_eq!(orders, [Order::Send(Request::Apply { ids: vec!["ui-ext".into()] })]);
    assert!(!matches!(s.matter(), Some(Matter::Undone(_))), "it is on its way");
    let done = Event::Done { id: "ui-ext".into(), state: Some(true), error: None, reboot: false };
    s.update(Message::Admin(done));
    s.update(Message::Admin(Event::End));
    assert!(!matches!(s.matter(), Some(Matter::Undone(_))));
}

#[test]
fn shows_the_last_game() {
    let mut s = state();
    s.update(Message::Go(Page::Home));
    let orders =
        s.update(found(vec![game(1, "Old", 100), game(2, "New", 200), game(3, "Never", 0)]));
    assert_eq!(s.games().last().unwrap().name, "New");
    let [Order::Games(GameOrder::Ask(ask))] = &orders[..] else { panic!("{orders:?}") };
    assert!(format!("{ask:?}").starts_with("Wide") && format!("{ask:?}").contains("steam:2"));
    let orders = s.update(Message::Games(GameMessage::Play(2)));
    assert_eq!(orders, [Order::Games(GameOrder::Browse("steam://rungameid/2".into()))]);
    s.update(Message::Home(HomeMessage::Game));
    assert_eq!((s.page(), &*s.games().opened().unwrap().id), (Page::Games, "steam:2"));
}

#[test]
fn without_a_date_there_is_no_last_game() {
    let mut s = state();
    s.update(Message::Go(Page::Home));
    assert_eq!(s.update(found(vec![game(1, "One", 0)])), []);
    assert!(s.games().last().is_none());
    assert_eq!(s.update(Message::Home(HomeMessage::Game)), []);
}

#[test]
fn it_can_open_in_any_page_by_its_name_also_by_the_ones_of_2_9() {
    let own = [
        "home", "check", "optimize", "games", "files", "clean", "programs", "repair", "tools",
        "history", "settings", "slow",
    ];
    assert_eq!(own.map(Page::named), Page::ALL.map(Some));
    assert_eq!(Page::named("Cleanup"), Some(Page::Clean));
    assert_eq!(Page::named("network"), Some(Page::Repair));
    assert_eq!(Page::named("nowhere"), None);
}
