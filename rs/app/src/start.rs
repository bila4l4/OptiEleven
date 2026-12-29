//! What the command line asks for. The words of 2.9 are here too: its shortcuts and its updater still use them.

use std::path::PathBuf;

use crate::state::Page;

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
    pub page: Option<Page>,
    /// Only the made-up one takes it.
    pub language: Option<String>,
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
                "--bar" => start.bar = true,
                "--check" => start.does = Does::Check,
                "--page" | "-page" => {
                    start.page = words.next().and_then(|name| Page::named(&name));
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
        if removes {
            start.does = Does::Remove { quiet };
        }
        start
    }
}
