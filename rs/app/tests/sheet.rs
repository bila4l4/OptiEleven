//! The parts of the PC, without a window.
#![cfg(feature = "demo")]

use std::time::Duration;

use optieleven_app::demo_hands::DemoHands;
use optieleven_app::hands::{HandOrder, Hands};
use optieleven_app::sheet::{SheetMessage, SheetWork, groups};
use optieleven_app::state::{Message, Order, Page, Settings, State};
use optieleven_core::catalog::built_in;
use optieleven_core::sheet::Sheet;

fn tell(state: &mut State, message: SheetMessage) -> Vec<Order> {
    state.update(Message::Sheet(message))
}

fn work(work: SheetWork) -> Vec<Order> {
    vec![Order::Hand(HandOrder::Sheet(work))]
}

fn read() -> State {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    state.update(Message::Go(Page::Check));
    assert_eq!(tell(&mut state, SheetMessage::Show(true)), work(SheetWork::Read));
    let sheet = DemoHands::new(Duration::ZERO, Default::default()).sheet();
    tell(&mut state, SheetMessage::Read(Box::new(sheet)));
    state
}

#[test]
fn it_is_read_once_and_the_page_opens_on_the_check() {
    let mut state = read();
    assert!(state.parts().is_open());
    assert_eq!(tell(&mut state, SheetMessage::Show(false)), []);
    assert_eq!(tell(&mut state, SheetMessage::Show(true)), []);
    state.update(Message::Go(Page::Home));
    state.update(Message::Go(Page::Check));
    assert!(!state.parts().is_open());
}

#[test]
fn what_windows_does_not_say_is_not_shown() {
    let state = read();
    assert_eq!(groups(&Sheet::default(), state.words()), []);
    let only = Sheet { processor: "Ryzen".into(), ..Sheet::default() };
    let found = groups(&only, state.words());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].lines, [("Modelo".into(), "Ryzen".into())]);
}

#[test]
fn it_is_copied_as_text() {
    let mut state = read();
    let orders = tell(&mut state, SheetMessage::Copy);
    let [Order::Hand(HandOrder::Sheet(SheetWork::Copy(text)))] = &orders[..] else {
        panic!("{orders:?}")
    };
    assert!(text.contains("Placa base: "), "{text}");
    assert!(text.contains("Total: 32 GB · DDR5"), "{text}");
    assert!(text.contains("16 GB + 16 GB") && text.contains("TPM: 2.0"), "{text}");
    tell(&mut state, SheetMessage::Copied(true));
    assert_eq!(state.parts().copied(), Some(true));
    tell(&mut state, SheetMessage::Show(true));
    assert_eq!(state.parts().copied(), None);
}

#[test]
fn the_search_goes_to_the_parts() {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    state.update(Message::Search("bios".into()));
    assert!(state.suggestions().iter().any(|found| found.text == "Piezas del PC"));
    let orders = state.update(Message::Chosen("Piezas del PC".into()));
    assert!(orders.contains(&Order::Hand(HandOrder::Sheet(SheetWork::Read))), "{orders:?}");
    assert!(state.page() == Page::Check && state.parts().is_open());
}
