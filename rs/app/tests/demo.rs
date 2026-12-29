//! The window without a window: the state, the thread of the orders and the real engine, on a made-up Windows.
#![cfg(feature = "demo")]

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use optieleven_app::demo;
use optieleven_app::state::{Message, Order, Page, Settings, State};
use optieleven_app::worker::Orders;
use optieleven_core::catalog::built_in;

struct Pc {
    state: State,
    orders: Orders,
    heard: Receiver<Message>,
}

impl Pc {
    fn new() -> Self {
        let (say, heard) = channel();
        let orders = demo::start(Duration::ZERO, move |message| {
            let _ = say.send(message);
        });
        let state = State::new(built_in().tweaks, Settings::default(), "es");
        let mut pc = Self { state, orders, heard };
        let all = pc.state.tweaks().iter().map(|t| t.id.clone()).collect();
        pc.orders.send(Order::Read(all));
        pc.until(|state| state.tweaks().iter().all(|t| state.row(&t.id).on.is_some()));
        pc
    }

    fn act(&mut self, message: Message) {
        for order in self.state.update(message) {
            self.orders.send(order);
        }
    }

    fn until(&mut self, ready: impl Fn(&State) -> bool) {
        while !ready(&self.state) {
            let message = self.heard.recv_timeout(Duration::from_secs(60)).expect("it stopped");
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

#[test]
fn the_made_up_games_have_covers_and_answers() {
    use optieleven_app::games::GameMessage;
    use optieleven_app::state::Page;
    let mut pc = Pc::new();
    pc.act(Message::Go(Page::Games));
    pc.until(|state| state.games().cards().is_some());
    pc.act(Message::Games(GameMessage::Allow(true)));
    pc.until(|state| {
        let games = state.games();
        let cards = games.cards().unwrap();
        cards.iter().all(|card| {
            games.about(&card.id).is_some()
                // the only one that needs the network
                && (games.cover(&card.id).is_some() || card.name == "Fortnite")
        })
    });
    let games = pc.state.games();
    let qualities: std::collections::BTreeSet<_> =
        games.cards().unwrap().iter().filter_map(|card| games.quality(&card.id)).collect();
    assert!(qualities.len() >= 4, "all of them are seen in the made-up PC: {qualities:?}");
}

#[test]
fn a_file_of_each_word() {
    use optieleven_app::files::FileMessage;
    use optieleven_core::files::answer::Word;
    let mut pc = Pc::new();
    for word in [Word::Safe, Word::ProbablySafe, Word::Suspicious, Word::Dangerous] {
        pc.act(Message::Files(FileMessage::Choose));
        let found = |state: &State| state.files().checked()?.answer().map(|answer| answer.word);
        pc.until(|state| found(state) == Some(word));
    }
    pc.act(Message::Files(FileMessage::Choose));
    pc.until(|state| state.files().problem().is_some());
}

#[test]
fn the_card_of_the_key_goes_away_and_stays_away() {
    use optieleven_app::files::FileMessage;
    let mut pc = Pc::new();
    assert!(!pc.state.offers_key(), "it is not known yet");
    pc.act(Message::Files(FileMessage::ForgetKey));
    pc.until(|state| state.offers_key());
    pc.act(Message::Files(FileMessage::NotNow));
    assert!(!pc.state.offers_key());
    assert_eq!(pc.state.settings().virustotal, Some(false));
    // from the settings it comes back
    pc.act(Message::Files(FileMessage::WantKey));
    assert!(pc.state.offers_key() && pc.state.page() == Page::Files);
}
