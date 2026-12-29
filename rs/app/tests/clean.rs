//! The page that cleans, without a window.

use optieleven_app::clean::{Amount, CleanMessage};
use optieleven_app::hands::HandOrder;
use optieleven_app::state::{Dialog, Gone, Message, Order, Page, Settings, State};
use optieleven_core::catalog::built_in;
use optieleven_core::clean::{Junk, Side};
use optieleven_core::link::{Event, Request};

fn state() -> State {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    assert_eq!(state.update(Message::Go(Page::Clean)), [Order::Hand(HandOrder::Measure)]);
    state
}

fn tell(state: &mut State, message: CleanMessage) -> Vec<Order> {
    state.update(Message::Clean(message))
}

fn measured(state: &mut State) {
    for junk in Junk::ALL {
        let bytes = if junk == Junk::WindowsTemp { None } else { Some(100) };
        tell(state, CleanMessage::Measured(junk, bytes));
    }
}

fn ended(junk: Junk, error: Option<&str>) -> Message {
    let error = error.map(str::to_string);
    Message::Admin(Event::Done { id: junk.id(), state: Some(true), error, reboot: false })
}

#[test]
fn adds_up_the_ones_that_are_chosen() {
    let mut state = state();
    assert!(state.clean().is_measuring());
    measured(&mut state);
    assert!(!state.clean().is_measuring() && state.clean().is_more());
    assert_eq!(state.clean().total(), 300);
    tell(&mut state, CleanMessage::Pick(Junk::Shaders, true));
    tell(&mut state, CleanMessage::Pick(Junk::WindowsTemp, false));
    assert_eq!((state.clean().total(), state.clean().is_more()), (400, false));
}

#[test]
fn each_side_cleans_its_own_and_then_it_looks_again() {
    let mut state = state();
    measured(&mut state);
    let windows = vec![Junk::WindowsTemp, Junk::Updates, Junk::Delivery];
    let orders = tell(&mut state, CleanMessage::Start);
    assert_eq!(
        orders,
        [
            Order::Hand(HandOrder::Clean(vec![Junk::Temp])),
            Order::Send(Request::Clean { junk: windows.clone() }),
        ]
    );
    assert!(state.clean().is_working() && state.steps().is_none());
    // nothing else can be asked meanwhile
    assert_eq!(tell(&mut state, CleanMessage::Start), []);
    tell(&mut state, CleanMessage::Pick(Junk::Bin, true));
    assert!(!state.clean().empties_bin());

    tell(&mut state, CleanMessage::Freed(Junk::Temp, Side::Person, 40));
    tell(&mut state, CleanMessage::Freed(Junk::Temp, Side::Person, 90));
    tell(&mut state, CleanMessage::Ended(Junk::Temp, None));
    assert_eq!(tell(&mut state, CleanMessage::SideEnded(Side::Person, None)), []);
    for junk in windows {
        state.update(Message::Admin(Event::Step { id: junk.id() }));
        state.update(Message::Admin(Event::Freed { id: junk.id(), bytes: 10 }));
        state.update(ended(junk, (junk == Junk::Updates).then_some("ocupado")));
    }
    assert_eq!(state.clean().freed(), 120);
    assert_eq!(state.update(Message::Admin(Event::End)), [Order::Hand(HandOrder::Measure)]);
    let clean = state.clean();
    assert!(clean.has_ended() && clean.has_problems() && state.notice().is_none());
    let problem = |junk| clean.items().iter().find(|i| i.junk == junk).unwrap().problem.clone();
    assert_eq!((problem(Junk::Updates).as_deref(), problem(Junk::Temp)), (Some("ocupado"), None));
}

#[test]
fn the_bin_asks_first() {
    let mut state = state();
    measured(&mut state);
    tell(&mut state, CleanMessage::Pick(Junk::Bin, true));
    assert_eq!(tell(&mut state, CleanMessage::Start), []);
    assert_eq!(state.dialog(), Some(&Dialog::EmptyBin));
    assert_eq!(state.update(Message::No), []);
    assert!(!state.clean().is_working() && state.dialog().is_none());
    tell(&mut state, CleanMessage::Start);
    assert_eq!(state.update(Message::Yes).len(), 2);
    assert!(state.clean().is_working() && state.dialog().is_none());
}

#[test]
fn an_empty_bin_does_not_ask() {
    let mut state = state();
    tell(&mut state, CleanMessage::Measured(Junk::Bin, Some(0)));
    tell(&mut state, CleanMessage::Pick(Junk::Bin, true));
    assert_eq!(tell(&mut state, CleanMessage::Start).len(), 2);
}

/// The person says no when Windows asks: their own things are cleaned all the same.
#[test]
fn without_permission_only_the_part_of_windows_stays() {
    let mut state = state();
    measured(&mut state);
    tell(&mut state, CleanMessage::Start);
    assert_eq!(state.update(Message::AdminGone(Gone::Refused)), []);
    assert!(state.clean().is_working());
    tell(&mut state, CleanMessage::Ended(Junk::Temp, None));
    let orders = tell(&mut state, CleanMessage::SideEnded(Side::Person, None));
    assert_eq!(orders, [Order::Hand(HandOrder::Measure)]);
    for item in state.clean().items() {
        let failed = [Junk::WindowsTemp, Junk::Updates, Junk::Delivery].contains(&item.junk);
        assert_eq!((item.problem.is_some(), item.busy), (failed, false), "{:?}", item.junk);
    }
}

/// A tweak that is being applied goes first, and both end.
#[test]
fn waits_for_the_tweak_that_is_running() {
    let mut state = state();
    let ids = state.tweaks().iter().map(|t| (t.id.clone(), Some(false))).collect();
    state.update(Message::Read(ids));
    assert_eq!(state.update(Message::Switch("ui-ext".into(), true)).len(), 1);
    measured(&mut state);
    let orders = tell(&mut state, CleanMessage::Start);
    assert_eq!(orders, [Order::Hand(HandOrder::Clean(vec![Junk::Temp]))]);
    let orders = state.update(Message::Admin(Event::End));
    assert!(matches!(orders.last(), Some(Order::Send(Request::Clean { .. }))), "{orders:?}");
    state.update(Message::Admin(Event::End));
    tell(&mut state, CleanMessage::SideEnded(Side::Person, None));
    assert!(state.clean().has_ended());
}

#[test]
fn what_windows_does_not_let_see_is_not_nothing() {
    let mut state = state();
    measured(&mut state);
    let amount = |junk| state.clean().items().iter().find(|i| i.junk == junk).unwrap().amount;
    assert_eq!(
        (amount(Junk::WindowsTemp), amount(Junk::Temp)),
        (Amount::Hidden, Amount::Bytes(100))
    );
}
