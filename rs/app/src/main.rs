//! `OptiEleven.exe`: the window. It has no administrator rights.

#![windows_subsystem = "windows"]

mod view;

use std::process::ExitCode;
use std::sync::atomic::Ordering::Relaxed;

use optieleven_app::edition::STORE;
use optieleven_app::setup::Job;
use optieleven_app::spots::Spot;
use optieleven_app::start::{Does, Start};
use optieleven_app::state::Accent;
#[cfg(feature = "demo")]
use optieleven_app::state::Theme;
use optieleven_app::this_pc;
use optieleven_core::ours::{self, Lock};
use view::{Installer, Options, Shell, Wants};
use windows_reactor::{ACCENT, App, Color, UNSEEN};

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

fn main() -> ExitCode {
    let start = Start::of(std::env::args().skip(1));
    if start.demo && !cfg!(feature = "demo") {
        return ExitCode::SUCCESS;
    }
    #[cfg(feature = "demo")]
    if start.demo && start.bar {
        return ended(&optieleven_app::demo_bar::run(start.language.as_deref().unwrap_or("en")));
    }
    #[cfg(feature = "demo")]
    if start.demo && start.moment {
        optieleven_bar::sharp();
        let light = match start.theme {
            Theme::Light => Some(true),
            Theme::Dark => Some(false),
            _ => None,
        };
        optieleven_app::demo_bar::moments(start.language.as_deref().unwrap_or("es"), light);
        return ExitCode::SUCCESS;
    }
    if start.meter {
        optieleven_bar::sharp();
        return ended(&optieleven_app::over::run(start.demo));
    }
    let opened = match start.does {
        Does::Window => return window(start),
        Does::Check => {
            UNSEEN.store(true, Relaxed);
            App::run_component::<Shell>(Options { check: true, ..options(start) })
        }
        Does::Remove { quiet: true } if !start.demo => {
            return ExitCode::from(this_pc::step_out(true) as u8);
        }
        Does::Remove { .. } => installer(start, Job::Remove),
        Does::Install(_) => installer(start, Job::Install),
    };
    ended(&opened)
}

fn ended(opened: &windows_core::Result<()>) -> ExitCode {
    if opened.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn options(start: Start) -> Options {
    let Start { demo, small, page, part, tab, language, theme, .. } = start;
    Options { demo, language, small, theme, page, part, tab, check: false }
}

fn our_colour() {
    let _ = ACCENT.set(TEAL.map(|(r, g, b)| Color { a: 255, r, g, b }));
}

fn installer(start: Start, job: Job) -> windows_core::Result<()> {
    our_colour();
    let Start { demo, language, does, .. } = start;
    let setup = if let Does::Install(setup) = does { setup } else { "".into() };
    App::run_component::<Installer>(Wants { job, setup, demo, language })
}

fn window(start: Start) -> ExitCode {
    // the made-up Windows can be open many times, and touches nothing of this one
    if !start.demo {
        if !STORE && let Some(ended) = this_pc::first_time(start.page) {
            return ended;
        }
        this_pc::name_in_the_taskbar();
    }
    let title = if start.small { ours::SMALL } else { ours::WINDOW };
    let only = (!start.demo).then(|| Lock::take(title));
    if matches!(only, Some(None)) {
        if let Some(spot) = start.part.or(start.page.map(Spot::In)).filter(|_| !start.small) {
            ours::go_soon(spot.number());
        }
        ours::show_soon(title);
        return ExitCode::SUCCESS;
    }
    if !start.demo {
        this_pc::open_icon();
        if !STORE {
            this_pc::settle();
        }
    }
    if start.demo || this_pc::settings().accent == Accent::Ours {
        our_colour();
    }
    ended(&App::run_component::<Shell>(options(start)))
}
