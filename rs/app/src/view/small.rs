//! The small window of the icon next to the clock: what is done in a moment, before and after playing.

use optieleven_app::play::Doing;
use optieleven_app::state::Message;
use optieleven_app::tray::TrayMessage;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows_reactor::*;

use super::clean::amount;
use super::home::rings;
use super::play::{going, measure, memory, result, start};
use super::programs::bad;
use super::{Look, card, quiet};

/// Its content, in points. The rest of the pages use what fits.
pub const WIDTH: f64 = 420.0;
pub const HEIGHT: f64 = 640.0;

/// The corner of the screen where the icon is, over the taskbar.
pub fn beside_the_clock() -> Option<WindowPlacement> {
    const EDGE: f64 = 12.0;
    let mut free = RECT::default();
    let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    // SAFETY: the place has the size that Windows writes, and lives through the call.
    let scale = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut free).cast()), flags).ok()?;
        f64::from(GetDpiForSystem()) / 96.0
    };
    let points = |points: f64| (points * scale).round() as i32;
    let edge = points(EDGE);
    let width = points(WIDTH).min(free.right - free.left - 2 * edge);
    let height = points(HEIGHT).min(free.bottom - free.top - 2 * edge);
    let (x, y) = (free.right - edge - width, free.bottom - edge - height);
    (width > 0 && height > 0).then_some(WindowPlacement { x, y, width, height, maximized: false })
}

fn now(look: &Look) -> View {
    // the disk is below, with what can be cleaned
    let all = rings(look).into_iter().take(3).enumerate();
    let all = all.map(|(at, ring)| {
        KeyedView::new(at.to_string(), Border::new().grid_column(at as i32).content(ring))
    });
    card(Grid::new().columns([GridLength::STAR; 3]).keyed_children(all)).into()
}

pub fn page(look: &Look) -> View {
    let (session, fps) = (look.state.play().session(), look.state.play().fps());
    let mut parts =
        vec![KeyedView::new("now", now(look)), KeyedView::new("memory", memory(look, session))];
    parts.push(match session.on() {
        Some(on) => KeyedView::new("on", going(look, session, on)),
        None => KeyedView::new("off", start(look, session)),
    });
    for (index, why) in session.problems().iter().enumerate() {
        parts.push(KeyedView::new(format!("problem-{index}"), bad(why.clone())));
    }
    let closes = session.to_close();
    if session.on().is_none() && session.doing() == Doing::Nothing && !closes.is_empty() {
        let names: Vec<_> = closes.into_iter().map(|name| look.t(name)).collect();
        let text = look.state.with("Se cerrarán: {0}", &[&names.join(", ")]);
        parts.push(KeyedView::new("closes", quiet(text)));
    }
    parts.push(KeyedView::new("measure", measure(look, fps)));
    if let Some(newest) = fps.all().and_then(|all| all.first()) {
        parts.push(KeyedView::new("newest", result(look, fps, newest)));
    }
    parts.push(KeyedView::new("clean", amount(look, look.state.clean())));
    let whole = Button::new()
        .automation_id("whole")
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .on_click(look.does(Message::Tray(TrayMessage::Whole)))
        .content(look.t("Abrir OptiEleven"));
    parts.push(KeyedView::new("whole", whole));
    StackPanel::new().spacing(10.0).keyed_children(parts).into()
}
