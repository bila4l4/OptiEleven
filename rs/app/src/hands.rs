//! What the pages of the tools ask to Windows that needs no administrator. Each thing in its own thread: none waits for another.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::spawn;

use optieleven_core::opening::Opens;

use crate::icon::Icon;
use crate::state::Message;
use crate::worker::Say;

#[derive(Clone, Debug, PartialEq)]
pub enum HandOrder {
    /// The programs that open with Windows.
    Openings,
}

/// One that opens with Windows, with its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    pub opens: Opens,
    pub icon: Option<Icon>,
}

/// What Windows does, or a made-up one.
pub trait Hands: Send + Sync + 'static {
    fn openings(&self) -> Vec<Opening>;
}

/// It ends when the window drops the sender.
pub fn start<H: Hands>(open: impl FnOnce() -> H + Send + 'static, say: Say) -> Sender<HandOrder> {
    let (orders, received) = channel();
    spawn(move || {
        let hands = Arc::new(open());
        for order in received {
            let (hands, say) = (hands.clone(), say.clone());
            spawn(move || match order {
                HandOrder::Openings => say(Message::Openings(hands.openings())),
            });
        }
    });
    orders
}
