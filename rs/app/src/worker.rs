//! The thread that does the orders of the window, so that the window never waits for Windows.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use optieleven_core::history::Entry;
use optieleven_core::link::Request;

use crate::check::CheckOrder;
use crate::doctor::{self, Doctor};
use crate::files::FileOrder;
use crate::games::{Ask, GameOrder};
use crate::guard::{self, Tools};
use crate::hands::{self, HandOrder, Hands};
use crate::shelf::{self, Asker, Shelf};
use crate::state::{Message, Order, Settings};

/// Says something to the window, from any thread.
pub type Say = Arc<dyn Fn(Message) + Send + Sync>;

/// Where the orders are done: this PC, or a made-up one.
pub trait Place {
    fn read(&mut self, ids: &[String], say: &Say);
    fn history(&mut self) -> Vec<Entry>;
    /// One more line in the history.
    fn note(&mut self, entry: &Entry);
    fn save(&mut self, settings: &Settings);
    /// The answers come through `say`, maybe from another thread and later.
    fn send(&mut self, request: Request, say: &Say);
}

/// The threads: the changes, the games of this PC, the store, and the checks of files and of the PC.
pub struct Orders {
    place: Sender<Order>,
    shelf: Sender<GameOrder>,
    asker: Sender<Ask>,
    guard: Sender<FileOrder>,
    doctor: Sender<CheckOrder>,
    hands: Sender<HandOrder>,
}

impl Orders {
    /// The threads live as long as the window, so it never fails.
    pub fn send(&self, order: Order) {
        let _ = match order {
            Order::Games(GameOrder::Ask(ask)) => self.asker.send(ask).is_ok(),
            Order::Games(order) => self.shelf.send(order).is_ok(),
            Order::Files(order) => self.guard.send(order).is_ok(),
            Order::Check(order) => self.doctor.send(order).is_ok(),
            Order::Hand(order) => self.hands.send(order).is_ok(),
            order => self.place.send(order).is_ok(),
        };
    }
}

/// They end when the window drops the senders.
pub fn start<P: Place, T: Tools, D: Doctor, H: Hands>(
    open: impl FnOnce() -> P + Send + 'static,
    shelf: impl FnOnce() -> Shelf + Send + 'static,
    asker: impl FnOnce() -> Asker + Send + 'static,
    tools: impl FnOnce() -> T + Send + 'static,
    doctor: impl FnOnce() -> D + Send + 'static,
    hands: impl FnOnce() -> H + Send + 'static,
    say: impl Fn(Message) + Send + Sync + 'static,
) -> Orders {
    let say: Say = Arc::new(say);
    let (shelf, asker) = shelf::start(shelf, asker, say.clone());
    let guard = guard::start(tools, say.clone());
    let doctor = doctor::start(doctor, say.clone());
    let hands = hands::start(hands, say.clone());
    let (orders, received) = channel();
    std::thread::spawn(move || {
        let mut place = open();
        for order in received {
            match order {
                Order::Send(request) => place.send(request, &say),
                Order::Read(ids) => place.read(&ids, &say),
                Order::ReadHistory => say(Message::HistoryRead(place.history())),
                Order::Note(entry) => {
                    place.note(&entry);
                    say(Message::HistoryRead(place.history()));
                }
                Order::Save(settings) => place.save(&settings),
                // the others do it
                Order::Games(_) | Order::Files(_) | Order::Check(_) | Order::Hand(_) => {}
            }
        }
    });
    Orders { place: orders, shelf, asker, guard, doctor, hands }
}
