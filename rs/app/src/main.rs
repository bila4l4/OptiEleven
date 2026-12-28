//! `OptiEleven.exe`: the window. It has no administrator rights.

#![windows_subsystem = "windows"]

mod view;

use optieleven_app::state::Accent;
use optieleven_app::this_pc;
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
    let mut arguments = std::env::args().skip(1);
    let demo = arguments.next().is_some_and(|argument| argument == "--demo");
    let language = arguments.next();
    if demo && !cfg!(feature = "demo") {
        return Ok(());
    }
    if demo || this_pc::settings().accent == Accent::Ours {
        let _ = ACCENT.set(TEAL.map(|(r, g, b)| Color { a: 255, r, g, b }));
    }
    App::run_component::<Shell>(Options { demo, language })
}
