//! The thread that does the orders of the window, so that the window never waits for Windows.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use optieleven_core::history::Entry;
use optieleven_core::link::Request;

use crate::state::{Message, Order, Settings};

/// Says something to the window, from any thread.
pub type Say = Arc<dyn Fn(Message) + Send + Sync>;

/// Where the orders are done: this PC, or a made-up one.
pub trait Place {
    fn read(&mut self, ids: &[String], say: &Say);
    fn history(&mut self) -> Vec<Entry>;
    fn save(&mut self, settings: &Settings);
    /// The answers come through `say`, maybe from another thread and later.
    fn send(&mut self, request: Request, say: &Say);
}

/// It ends when the window drops the sender.
pub fn start<P: Place>(
    open: impl FnOnce() -> P + Send + 'static,
    say: impl Fn(Message) + Send + Sync + 'static,
) -> Sender<Order> {
    let (orders, received) = channel();
    std::thread::spawn(move || {
        let say: Say = Arc::new(say);
        let mut place = open();
        for order in received {
            match order {
                Order::Send(request) => place.send(request, &say),
                Order::Read(ids) => place.read(&ids, &say),
                Order::ReadHistory => say(Message::HistoryRead(place.history())),
                Order::Save(settings) => place.save(&settings),
            }
        }
    });
    orders
}
