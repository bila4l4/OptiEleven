//! What the command line asks for. The words of 2.9 are here too: its shortcuts and its updater still use them.

use std::path::PathBuf;

use crate::boost::BoostTab;
use crate::spots::Spot;
use crate::state::{Page, Theme};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Does {
    #[default]
    Window,
    /// Opens where nobody sees it, and ends well when it was drawn: a new version is tried so before it goes in.
    Check,
    /// The window of the installer, that is this program.
    Install(PathBuf),
    Remove {
        quiet: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Start {
    pub does: Does,
    /// A made-up Windows.
    pub demo: bool,
    /// The small window, of the icon next to the clock.
    pub small: bool,
    /// The floating bar alone, to see it. Only the made-up one takes it: the real one is of the icon.
    pub bar: bool,
    /// What is seen on the desktop when memory was freed, again and again. As the bar, only of the made-up one.
    pub moment: bool,
    /// The meter over the games. It has no window of WinUI.
    pub meter: bool,
    pub page: Option<Page>,
    /// A part of that page.
    pub part: Option<Spot>,
    /// The same, in the small window.
    pub tab: Option<BoostTab>,
    /// Only the made-up one takes it.
    pub language: Option<String>,
    /// `--light` or `--dark`. Also of the made-up one, to take its pictures.
    pub theme: Theme,
}

impl Start {
    pub fn of(words: impl IntoIterator<Item = String>) -> Self {
        let mut start = Self::default();
        let mut words = words.into_iter();
        let (mut removes, mut quiet) = (false, false);
        while let Some(word) = words.next() {
            match word.to_lowercase().as_str() {
                "--demo" => start.demo = true,
                "--small" => start.small = true,
                "--light" => start.theme = Theme::Light,
                "--dark" => start.theme = Theme::Dark,
                "--bar" => start.bar = true,
                "--meter" => start.meter = true,
                "--moment" => start.moment = true,
                "--check" => start.does = Does::Check,
                "--page" | "-page" => {
                    let name = words.next().unwrap_or_default();
                    start.tab = BoostTab::named(&name);
                    start.part = Spot::named(&name);
                    start.page = start.part.map(Spot::page).or_else(|| Page::named(&name));
                }
                "--setup" => {
                    if let Some(setup) = words.next() {
                        start.does = Does::Install(setup.into());
                    }
                }
                "-uninstall" => removes = true,
                "-quiet" => quiet = true,
                word if word.starts_with('-') => {}
                word => start.language = Some(word.into()),
            }
        }
        // both windows have words like "home"
        if start.small {
            (start.page, start.part) = (None, None);
        } else {
            start.tab = None;
        }
        if removes {
            start.does = Does::Remove { quiet };
        }
        start
    }
}
