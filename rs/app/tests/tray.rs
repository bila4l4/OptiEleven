//! The icon next to the clock in Settings, and what its small window asks for, without a window.
#![cfg(feature = "demo")]

use optieleven_app::hands::HandOrder;
use optieleven_app::play::PlayWork;
use optieleven_app::state::{Message, Order, Page, Settings, State};
use optieleven_app::tray::{TrayMessage, TrayWork};
use optieleven_core::catalog::built_in;

fn new() -> State {
    State::new(built_in().tweaks, Settings::default(), "es-ES")
}

fn tell(state: &mut State, message: TrayMessage) -> Vec<Order> {
    state.update(Message::Tray(message))
}

fn work(work: TrayWork) -> Vec<Order> {
    vec![Order::Hand(HandOrder::Tray(work))]
}

#[test]
fn settings_look_at_whether_it_opens_with_windows() {
    let mut state = new();
    assert_eq!(state.tray().starts(), None);
    let orders = state.update(Message::Go(Page::Settings));
    assert!(orders.contains(&Order::Hand(HandOrder::Tray(TrayWork::Look))));
    tell(&mut state, TrayMessage::Starts(true));
    assert_eq!(state.tray().starts(), Some(true));
    assert_eq!(state.notice(), None);
}

#[test]
fn it_says_so_when_windows_does_not_let() {
    let mut state = new();
    state.update(Message::Go(Page::Settings));
    tell(&mut state, TrayMessage::Starts(false));
    assert_eq!(tell(&mut state, TrayMessage::Start(true)), work(TrayWork::Start(true)));
    // it is not said before it is so
    assert_eq!(state.tray().starts(), Some(false));
    tell(&mut state, TrayMessage::Starts(false));
    let notice = state.notice().expect("it was not possible");
    assert_eq!(notice.text, "No se pudo cambiar el inicio con Windows.");

    assert_eq!(tell(&mut state, TrayMessage::Start(true)), work(TrayWork::Start(true)));
    tell(&mut state, TrayMessage::Starts(true));
    assert_eq!(state.tray().starts(), Some(true));
}

#[test]
fn the_two_that_the_icon_does_by_itself_are_off_until_the_person_wants_them() {
    let mut state = new();
    assert!(!state.settings().low_memory && !state.settings().keys);
    let wanted = Settings { low_memory: true, ..state.settings().clone() };
    assert_eq!(tell(&mut state, TrayMessage::LowMemory(true)), [Order::Save(wanted.clone())]);
    let wanted = Settings { keys: true, ..wanted };
    assert_eq!(tell(&mut state, TrayMessage::Keys(true)), [Order::Save(wanted)]);
}

#[test]
fn what_2_9_had_on_stays_on() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    std::fs::create_dir(&data).unwrap();
    std::fs::write(folder.path().join("auto.txt"), "").unwrap();
    let settings = Settings::load(&data, &[]);
    assert!(settings.low_memory && !settings.keys);
    // the icon reads the same file that the window writes
    settings.save(&data).unwrap();
    let wants = optieleven_core::icon::Wants::load(&data);
    assert!(wants.low_memory && !wants.keys);
}

#[test]
fn the_small_window_asks_for_all_that_it_shows() {
    let mut state = new();
    let orders = state.update(Message::Small);
    let has = |order: HandOrder| orders.contains(&Order::Hand(order));
    assert!(has(HandOrder::Pulse(true)), "{orders:?}");
    assert!(has(HandOrder::Measure), "{orders:?}");
    assert!(has(HandOrder::Play(PlayWork::Look)), "{orders:?}");
    assert!(has(HandOrder::Play(PlayWork::Measures)), "{orders:?}");
}

#[test]
fn each_window_opens_the_other() {
    let mut state = new();
    assert_eq!(tell(&mut state, TrayMessage::Small), work(TrayWork::Small));
    assert_eq!(tell(&mut state, TrayMessage::Whole), work(TrayWork::Whole));
}
