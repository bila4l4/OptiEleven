//! The thread that reads the PC, and the ones that ask the AI.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::spawn;

use optieleven_core::check::ai::{Left, Model, Trouble};
use optieleven_core::check::facts::{Facts, Maker, Shape};
use optieleven_core::check::rules::{Part, Place};

use crate::check::{Brain, CheckMessage, CheckOrder};
use crate::key::Key;
use crate::state::Message;
use crate::worker::Say;

/// What Windows and the network do, or a made-up one.
pub trait Doctor: Send + Sync + 'static {
    fn shape(&self) -> Option<Shape>;
    /// Says each part when it has been read. It changes nothing.
    fn look(&self, looked: &dyn Fn(Part)) -> Facts;
    /// The names of the person and of the PC.
    fn private(&self) -> Vec<String>;
    fn brain(&self) -> Brain;
    /// The only thing that goes out: a text that the person can read before.
    fn ask(&self, text: &str, model: Model) -> Result<(String, Option<Left>), Trouble>;
    fn open(&self, place: Place);
    fn site(&self, maker: Maker);
    fn browse(&self, url: &str);
    /// Whether the text is where it can be pasted.
    fn copy(&self, text: &str) -> bool;
    /// `None` takes it away.
    fn save_key(&self, key: Option<&Key>) -> std::io::Result<()>;
}

/// It ends when the window drops the sender.
pub fn start<D: Doctor>(open: impl FnOnce() -> D + Send + 'static, say: Say) -> Sender<CheckOrder> {
    let (orders, received) = channel();
    spawn(move || {
        let doctor = Arc::new(open());
        let tell = |message| say(Message::Check(message));
        let brain = |saved: std::io::Result<()>| {
            tell(CheckMessage::BrainIs(saved.map(|()| doctor.brain()).map_err(drop)));
        };
        for order in received {
            match order {
                CheckOrder::LookAround => {
                    brain(Ok(()));
                    tell(CheckMessage::ShapeIs(doctor.shape()));
                }
                CheckOrder::Look { number } => {
                    let facts = doctor.look(&|part| tell(CheckMessage::Looked { number, part }));
                    let (facts, private) = (Box::new(facts), doctor.private());
                    tell(CheckMessage::Read { number, facts, private });
                }
                CheckOrder::Say { number, text, model } => {
                    // it can take minutes, and the person can go on
                    let (doctor, say) = (doctor.clone(), say.clone());
                    spawn(move || {
                        let said = doctor.ask(&text, model);
                        let went = !matches!(said, Err(Trouble::Offline));
                        say(Message::WentToAi { text, went });
                        say(Message::Check(CheckMessage::Said { number, said }));
                    });
                }
                CheckOrder::SaveKey(key) => brain(doctor.save_key(Some(&key))),
                CheckOrder::ForgetKey => brain(doctor.save_key(None)),
                CheckOrder::Open(place) => doctor.open(place),
                CheckOrder::Site(maker) => doctor.site(maker),
                CheckOrder::Browse(url) => doctor.browse(url),
                CheckOrder::Copy(text) => tell(CheckMessage::Copied(doctor.copy(&text))),
            }
        }
    });
    orders
}
