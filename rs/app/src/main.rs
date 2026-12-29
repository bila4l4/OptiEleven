//! `OptiEleven.exe`: the window. It has no administrator rights.

#![windows_subsystem = "windows"]

mod view;

use optieleven_app::state::Accent;
use optieleven_app::this_pc;
use optieleven_core::ours::{self, Lock};
use view::{Options, Shell};
use windows_reactor::{ACCENT, App, Color};

/// Ours: the colour, the three lighter ones and the three darker ones.
const TEAL: [(u8, u8, u8); 7] = [
    (0x0b, 0x76, 0x6c),
    (0x1f, 0x9c, 0x8f),
    (0x55, 0xcd, 0xbf),
    (0x93, 0xe5, 0xdb),
    (0x0b, 0x76, 0x6c),
    (0x08, 0x5c, 0x54),
    (0x05, 0x40, 0x3a),
];

fn main() -> windows_core::Result<()> {
    let (words, language): (Vec<_>, Vec<_>) =
        std::env::args().skip(1).partition(|argument| argument.starts_with("--"));
    let has = |word: &str| words.iter().any(|one| one == word);
    let (demo, small) = (has("--demo"), has("--small"));
    let language = language.into_iter().next();
    if demo && !cfg!(feature = "demo") {
        return Ok(());
    }
    // the made-up Windows can be open many times, and touches nothing of this one
    let title = if small { ours::SMALL } else { ours::WINDOW };
    let only = (!demo).then(|| Lock::take(title));
    if matches!(only, Some(None)) {
        ours::show_soon(title);
        return Ok(());
    }
    if !demo {
        this_pc::open_icon();
    }
    if demo || this_pc::settings().accent == Accent::Ours {
        let _ = ACCENT.set(TEAL.map(|(r, g, b)| Color { a: 255, r, g, b }));
    }
    App::run_component::<Shell>(Options { demo, language, small })
}
