//! The window without a window: the state, the thread of the orders and the real engine, on a made-up Windows.
#![cfg(feature = "demo")]

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use optieleven_app::demo::Demo;
use optieleven_app::state::{Message, Order, Settings, State};
use optieleven_app::worker;
use optieleven_core::catalog::built_in;

struct Pc {
    state: State,
    orders: Sender<Order>,
    heard: Receiver<Message>,
}

impl Pc {
    fn new() -> Self {
        let (say, heard) = channel();
        let orders = worker::start(
            || Demo::new(Duration::ZERO),
            move |message| {
                let _ = say.send(message);
            },
        );
        let state = State::new(built_in().tweaks, Settings::default(), "es");
        let mut pc = Self { state, orders, heard };
        let all = pc.state.tweaks().iter().map(|t| t.id.clone()).collect();
        pc.orders.send(Order::Read(all)).unwrap();
        pc.until(|state| state.tweaks().iter().all(|t| state.row(&t.id).on.is_some()));
        pc
    }

    fn act(&mut self, message: Message) {
        for order in self.state.update(message) {
            self.orders.send(order).unwrap();
        }
    }

    fn until(&mut self, ready: impl Fn(&State) -> bool) {
        while !ready(&self.state) {
            let message = self.heard.recv_timeout(Duration::from_secs(5)).expect("it stopped");
            self.act(message);
        }
    }
}

#[test]
fn a_switch_and_its_undo() {
    let mut pc = Pc::new();
    pc.act(Message::Switch("ui-ext".into(), true));
    pc.until(|state| state.row("ui-ext").on == Some(true) && state.notice().is_some());
    pc.until(|state| {
        state.history().iter().flat_map(|d| &d.entries).any(|e| e.id == "ui-ext" && e.can_undo)
    });
    pc.act(Message::UndoNotice);
    pc.until(|state| state.row("ui-ext").on == Some(false));
}

#[test]
fn all_the_recommended() {
    let mut pc = Pc::new();
    pc.act(Message::ApplyAll);
    pc.act(Message::Yes);
    pc.until(|state| state.steps().is_none());
    // one of them fails in the made-up Windows, so that its row can be seen
    assert_eq!(pc.state.recommended_left(), 1);
    let failed = pc.state.tweaks().iter().filter(|t| pc.state.row(&t.id).problem.is_some());
    assert_eq!(failed.count(), 1);
}
