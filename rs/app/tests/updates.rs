//! The new versions of OptiEleven, as the window sees them.
#![cfg(feature = "demo")]

use optieleven_app::hands::HandOrder;
use optieleven_app::state::{Gone, Message, Order, Page, Settings, State};
use optieleven_app::updates::{Around, News, UpdateMessage, UpdateWork};
use optieleven_core::link::{Event, Request};

fn state() -> State {
    State::new(Vec::new(), Settings::default(), "es")
}

fn around() -> Around {
    Around {
        version: "3.0.0".into(),
        installed: true,
        silent: true,
        enabled: true,
        due: true,
        ..Around::default()
    }
}

fn tell(state: &mut State, message: UpdateMessage) -> Vec<Order> {
    state.update(Message::Updates(message))
}

fn work(work: UpdateWork) -> Vec<Order> {
    vec![Order::Hand(HandOrder::Update(work))]
}

fn found(by_person: bool, version: &str) -> UpdateMessage {
    UpdateMessage::Found { by_person, newest: Ok(Some(version.into())) }
}

#[test]
fn a_new_version_comes_by_itself_and_only_says_that_it_is_ready() {
    let mut state = state();
    let look = tell(&mut state, UpdateMessage::Around(around()));
    assert_eq!(look, work(UpdateWork::Look { by_person: false }));
    assert_eq!(tell(&mut state, found(false, "3.1.0")), [Order::Send(Request::Update)]);
    assert!(!state.updates().is_seen(), "it is not in the way");
    state.update(Message::Admin(Event::Bringing { percent: 40 }));
    assert_eq!(state.updates().news(), &News::Bringing("3.1.0".into(), 40));
    state.update(Message::Admin(Event::Waits { version: "3.1.0".into() }));
    assert_eq!(state.updates().news(), &News::Waits("3.1.0".into()));
    assert!(state.updates().is_seen());
    // now, without waiting for the window to close
    assert_eq!(tell(&mut state, UpdateMessage::Restart), [Order::Send(Request::Restart)]);
    assert!(tell(&mut state, UpdateMessage::Restart).is_empty(), "twice is once");
    assert_eq!(state.update(Message::Admin(Event::Restarts)), work(UpdateWork::Close));
}

#[test]
fn it_does_not_ask_windows_anything_without_the_person() {
    let mut state = state();
    tell(&mut state, UpdateMessage::Around(Around { silent: false, ..around() }));
    assert!(tell(&mut state, found(false, "3.1.0")).is_empty());
    assert_eq!(state.updates().news(), &News::There("3.1.0".into()));
    assert_eq!(tell(&mut state, UpdateMessage::Bring), [Order::Send(Request::Update)]);
    assert!(state.updates().is_seen());
    // the person says no to Windows: it can be pressed again
    state.update(Message::AdminGone(Gone::Refused));
    assert_eq!(state.updates().news(), &News::There("3.1.0".into()));
}

#[test]
fn a_copy_that_is_not_installed_brings_the_installer() {
    let mut state = state();
    tell(&mut state, UpdateMessage::Around(Around { installed: false, silent: false, ..around() }));
    assert!(tell(&mut state, found(false, "3.1.0")).is_empty());
    assert_eq!(tell(&mut state, UpdateMessage::Bring), work(UpdateWork::Installer));
    tell(&mut state, UpdateMessage::Percent(70));
    assert_eq!(state.updates().news(), &News::Bringing("3.1.0".into(), 70));
    tell(&mut state, UpdateMessage::Failed("No".into()));
    assert_eq!(state.updates().news(), &News::Failed("No".into()));
}

#[test]
fn it_only_looks_by_itself_once_a_day_and_if_it_is_wanted() {
    for around in [Around { due: false, ..around() }, Around { enabled: false, ..around() }] {
        assert!(tell(&mut state(), UpdateMessage::Around(around)).is_empty());
    }
    let mut state = state();
    tell(&mut state, UpdateMessage::Around(Around { enabled: false, ..around() }));
    let mut both = work(UpdateWork::Enabled(true));
    both.extend(work(UpdateWork::Look { by_person: false }));
    assert_eq!(tell(&mut state, UpdateMessage::Enabled(true)), both);
    assert!(state.updates().around().unwrap().enabled);
    assert_eq!(tell(&mut state, UpdateMessage::Enabled(false)), work(UpdateWork::Enabled(false)));
}

#[test]
fn the_one_of_yesterday_goes_in_today() {
    let mut state = state();
    let waiting = Around { waiting: Some("3.1.0".into()), due: false, ..around() };
    // the administrator program has to be there when the window closes
    let orders = tell(&mut state, UpdateMessage::Around(waiting));
    assert_eq!(orders, [Order::Send(Request::Update)]);
}

#[test]
fn the_one_that_waited_does_not_go_in_if_they_were_turned_off() {
    let mut state = state();
    let around = Around { waiting: Some("3.1.0".into()), enabled: false, ..around() };
    assert!(tell(&mut state, UpdateMessage::Around(around)).is_empty());
    assert_eq!(state.updates().news(), &News::There("3.1.0".into()));
    assert_eq!(tell(&mut state, UpdateMessage::Bring), [Order::Send(Request::Update)]);
}

#[test]
fn who_looks_gets_an_answer_and_what_fails_behind_says_nothing() {
    let mut state = state();
    tell(&mut state, UpdateMessage::Around(Around { due: false, ..around() }));
    let looks = tell(&mut state, UpdateMessage::Look);
    assert_eq!(looks, work(UpdateWork::Look { by_person: true }));
    assert_eq!(state.updates().news(), &News::Looking);
    tell(&mut state, UpdateMessage::Found { by_person: true, newest: Ok(None) });
    assert_eq!(state.updates().news(), &News::Newest);
    tell(&mut state, UpdateMessage::Found { by_person: true, newest: Err("No".into()) });
    assert_eq!(state.updates().news(), &News::Failed("No".into()));
    tell(&mut state, UpdateMessage::Found { by_person: false, newest: Err("No".into()) });
    assert_eq!(state.updates().news(), &News::Quiet);
}

#[test]
fn asking_each_time_is_a_choice_that_the_administrator_program_keeps() {
    let mut state = state();
    tell(&mut state, UpdateMessage::Around(Around { due: false, ..around() }));
    let orders = tell(&mut state, UpdateMessage::Ask(true));
    assert_eq!(orders, [Order::Send(Request::Ask { on: true })]);
    assert!(!state.updates().around().unwrap().asks, "not before it is so");
    let orders = state.update(Message::Admin(Event::Asks { on: true }));
    assert_eq!(orders, work(UpdateWork::LookAround));
    assert!(state.updates().around().unwrap().asks);
}

#[test]
fn an_update_that_fails_does_not_stop_the_changes() {
    let mut state = state();
    tell(&mut state, UpdateMessage::Around(around()));
    tell(&mut state, found(false, "3.1.0"));
    state.update(Message::Admin(Event::NotBrought { why: "No".into() }));
    assert!(!state.updates().is_seen(), "nobody asked for it");
    assert!(state.notice().is_none());
}

#[test]
fn settings_looks_how_this_copy_is() {
    let orders = state().update(Message::Go(Page::Settings));
    assert!(orders.contains(&Order::Hand(HandOrder::Update(UpdateWork::LookAround))));
}
