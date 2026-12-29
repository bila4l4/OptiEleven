//! The tab with what opens with Windows, without a window.

#![cfg(feature = "demo")]

use optieleven_app::demo_hands;
use optieleven_app::hands::{HandOrder, Opening};
use optieleven_app::state::{Message, Order, Page, Settings, State, Tab, opening_id};
use optieleven_core::catalog::built_in;
use optieleven_core::check::facts::From;
use optieleven_core::link::{Event, Request};

fn state() -> State {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    let all = demo_hands::openings().into_iter().map(|opens| Opening { opens, icon: None });
    state.update(Message::Openings(all.collect()));
    state
}

fn done(state: &mut State, id: &str, off: Option<bool>, error: Option<&str>) {
    let (id, error) = (id.to_string(), error.map(str::to_string));
    state.update(Message::Admin(Event::Done { id, state: off, error, reboot: false }));
    state.update(Message::Admin(Event::End));
}

#[test]
fn it_is_read_each_time_that_the_person_goes_there() {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    assert!(state.openings().is_none());
    state.update(Message::Go(Page::Optimize));
    let look = [Order::Hand(HandOrder::Openings)];
    assert_eq!(state.update(Message::Pick(Tab::Startup)), look);
    assert_eq!(state.update(Message::Go(Page::History)), []);
    assert_eq!(state.update(Message::Go(Page::Optimize)), look);
    assert_eq!(state.update(Message::Pick(Tab::Recommended)), []);
}

#[test]
fn a_program_is_turned_off_and_on() {
    let mut state = state();
    let id = "startup|user|OneDrive";
    let ask = |off| Request::Startup { from: From::User, name: "OneDrive".into(), off };
    assert!(state.opens(id) && !state.opens("startup|machine32|AdobeGCInvoker"));
    assert_eq!(state.update(Message::Switch(id.into(), true)), [Order::Send(ask(true))]);
    // the switch does not wait
    assert!(!state.opens(id));
    done(&mut state, id, Some(true), None);
    assert!(!state.opens(id));
    assert_eq!(state.notice().unwrap().text, "«Microsoft OneDrive» ya no se abre con Windows");
    assert_eq!(state.update(Message::UndoNotice), [Order::Send(ask(false))]);
    done(&mut state, id, Some(false), None);
    assert!(state.opens(id));
    assert_eq!(state.notice().unwrap().text, "«Microsoft OneDrive» se abre otra vez con Windows");
}

#[test]
fn when_it_fails_it_stays_as_it_was_and_says_why() {
    let mut state = state();
    let id = "startup|machine32|AdobeGCInvoker";
    state.update(Message::Switch(id.into(), false));
    assert!(state.opens(id));
    done(&mut state, id, None, Some("acceso denegado"));
    assert!(!state.opens(id) && state.row(id).problem.is_some() && state.notice().is_none());
}

#[test]
fn what_is_being_changed_does_not_jump_when_it_is_read_again() {
    let mut state = state();
    let id = "startup|user|Steam";
    state.update(Message::Switch(id.into(), true));
    let all = demo_hands::openings().into_iter().map(|opens| Opening { opens, icon: None });
    state.update(Message::Openings(all.collect()));
    assert!(!state.opens(id) && state.row(id).busy);
}

#[test]
fn each_one_has_its_own_id() {
    let state = state();
    let mut ids: Vec<_> = state.openings().unwrap().iter().map(opening_id).collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
}
