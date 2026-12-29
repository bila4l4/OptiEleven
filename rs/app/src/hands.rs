//! What the pages of the tools ask to Windows that needs no administrator. Each thing in its own thread: none waits for another.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::spawn;
use std::time::{Duration, Instant};

use optieleven_core::clean::{Junk, Side};
use optieleven_core::opening::Opens;

use crate::clean::CleanMessage;

use crate::icon::Icon;
use crate::state::Message;
use crate::worker::Say;

/// How often a long work says how it goes.
const PACE: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq)]
pub enum HandOrder {
    /// The programs that open with Windows.
    Openings,
    /// How much there is to clean.
    Measure,
    /// Deletes what is of the person.
    Clean(Vec<Junk>),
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
    /// Says each one when it is known.
    fn measure(&self, measured: &(dyn Fn(Junk, Option<u64>) + Sync));
    fn clean(&self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<(), String>;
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
                HandOrder::Measure => {
                    let say = |message| say(Message::Clean(message));
                    hands.measure(&|junk, bytes| say(CleanMessage::Measured(junk, bytes)));
                }
                HandOrder::Clean(all) => {
                    let say = |message| say(Message::Clean(message));
                    for junk in all {
                        let mut last = Instant::now();
                        let mut freed = 0;
                        let result = hands.clean(junk, &mut |bytes| {
                            freed = bytes;
                            // there can be thousands of files
                            if last.elapsed() > PACE {
                                last = Instant::now();
                                say(CleanMessage::Freed(junk, Side::Person, bytes));
                            }
                        });
                        say(CleanMessage::Freed(junk, Side::Person, freed));
                        say(CleanMessage::Ended(junk, result.err()));
                    }
                    say(CleanMessage::SideEnded(Side::Person, None));
                }
            });
        }
    });
    orders
}
