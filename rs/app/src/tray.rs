//! The icon next to the clock, as Settings shows it, and the small window that it opens.

use crate::spots::Spot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayMessage {
    /// Of the threads: whether it opens with Windows, now.
    Starts(bool),
    // ---------- of the person
    Start(bool),
    /// To free memory by itself when there is little.
    LowMemory(bool),
    /// Ctrl + Alt + B opens the small window.
    Keys(bool),
    Small,
    Whole,
    /// The whole window, there.
    At(Spot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayWork {
    /// Whether it opens with Windows.
    Look,
    Start(bool),
    Small,
    Whole,
    At(Spot),
}

#[derive(Debug, Default)]
pub struct Tray {
    starts: Option<bool>,
    /// What the person asked for, until Windows says how it is.
    wanted: Option<bool>,
}

impl Tray {
    /// `None`: nobody has looked yet.
    pub fn starts(&self) -> Option<bool> {
        self.starts
    }

    pub(crate) fn want(&mut self, on: bool) {
        self.wanted = Some(on);
    }

    /// Says if it is not what the person wanted.
    pub(crate) fn heard(&mut self, starts: bool) -> bool {
        self.starts = Some(starts);
        self.wanted.take().is_some_and(|wanted| wanted != starts)
    }
}

/// What each button of the floating bar does, in its order.
pub const BAR: [&str; 3] = ["Liberar memoria", "Recortar la pantalla", "Abrir la ventana pequeña"];

pub fn bar_texts(words: &optieleven_core::words::Words) -> [String; 3] {
    BAR.map(|text| words.t(text))
}
