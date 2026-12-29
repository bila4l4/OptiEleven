//! `OptiEleven.exe`: the window. It has no administrator rights.

#![windows_subsystem = "windows"]

mod view;

use optieleven_app::state::{Accent, Page};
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
    let (mut demo, mut small, mut page, mut language) = (false, false, None, None);
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--demo" => demo = true,
            "--small" => small = true,
            "--page" => {
                page = arguments.next().and_then(|name| Page::named(&name));
            }
            // only the made-up one takes it
            _ => language = Some(argument),
        }
    }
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
    App::run_component::<Shell>(Options { demo, language, small, page })
}
