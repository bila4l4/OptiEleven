//! The first page: how the PC is now, and the one thing that matters most.

use optieleven_core::meter::{Disk, Pulse};

#[derive(Clone, Debug, PartialEq)]
pub enum HomeMessage {
    Now(Pulse),
    /// Looks at the whole PC, and shows it.
    Check,
    /// Applies again what Windows changed back.
    Again,
    /// The page of the last game.
    Game,
}

/// Only one of them is shown: the first of these that is so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Matter {
    /// A game session was left on.
    Session,
    /// So many things of the last check are at risk.
    Risks(usize),
    /// Windows changed these tweaks back.
    Undone(Vec<String>),
    LowDisk(Disk),
    /// So many of the recommended tweaks are off.
    Missing(usize),
    /// Nothing is wrong, but nobody has looked.
    NotLooked,
    Fine,
}

#[derive(Debug, Default)]
pub struct Home {
    pulse: Pulse,
    /// The window opened, and it was the first page.
    entered: bool,
    /// Windows is being asked all the time.
    on: bool,
}

impl Home {
    pub fn pulse(&self) -> &Pulse {
        &self.pulse
    }

    pub(crate) fn enter(&mut self) {
        self.entered = true;
    }

    pub(crate) fn is_entered(&self) -> bool {
        self.entered
    }

    pub(crate) fn heard(&mut self, pulse: Pulse) {
        self.pulse = pulse;
    }

    /// Whether to start or to stop asking, when that changes.
    pub(crate) fn seen(&mut self, is_seen: bool) -> Option<bool> {
        (std::mem::replace(&mut self.on, is_seen) != is_seen).then_some(is_seen)
    }
}
