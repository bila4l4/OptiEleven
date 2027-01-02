//! The page with the tools that Windows hides, the windows that open by themselves and the app that opens each thing.

use optieleven_app::art::{of_kind, of_tool};
use optieleven_app::edition::STORE;
use optieleven_app::state::Message;
use optieleven_app::this_pc::long_date;
use optieleven_app::tools::{ToolMessage, ToolTab, Tools, day_and_hour, words};
use optieleven_core::icon::Corner;
use optieleven_core::time::now;
use optieleven_core::tools::defaults::{Apps, Kind};
use optieleven_core::tools::popups::Seen;
use optieleven_core::tools::toolbox::Tool;
use windows_reactor::*;

use super::programs::waiting;
use super::settings::{choice, line_named, switch};
use super::{
    DRAWING, Look, alone, beside, card, page_head, parts_of, quiet, row, strong, together,
};

pub fn page(look: &Look) -> View {
    let tools = look.state.tools();
    let mut parts =
        vec![KeyedView::new("title", page_head(look)), KeyedView::new("tabs", parts_of(look))];
    match tools.tab() {
        ToolTab::Shortcuts => shortcuts(look, tools, &mut parts),
        ToolTab::Popups => popups(look, tools, &mut parts),
        ToolTab::Defaults => defaults(look, tools, &mut parts),
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn does(look: &Look, message: ToolMessage) -> Callback<()> {
    look.does(Message::Tools(message))
}

fn list(rows: Vec<KeyedView>) -> View {
    together(rows).into()
}

fn texts(name: String, more: Vec<String>) -> StackPanel {
    let more = more.into_iter().enumerate();
    let more = more.map(|(i, text)| KeyedView::new(i.to_string(), quiet(text)));
    let all = std::iter::once(KeyedView::new("name", strong(name))).chain(more);
    StackPanel::new().spacing(1.0).keyed_children(all)
}

/// What the icon does, with its switch.
fn work(
    look: &Look,
    [drawing, name, more]: [&str; 3],
    id: &str,
    on: bool,
    says: fn(bool) -> Message,
) -> View {
    let mut more = look.t(more);
    if on && look.state.tray().starts() == Some(false) {
        more += "\n";
        more += &look.t("Al reiniciar se apaga: en Configuración, abre el icono con Windows.");
    }
    line_named(drawing, look.t(name), more, switch(look, name, id, on, says))
}

// ---------- the tools of Windows

/// Between two of them.
const SPACE: f64 = 2.0;
/// Around all of them.
const EDGE: f64 = 6.0;

/// The bar over the desktop. It is with the icon, that draws it.
pub fn bar(look: &Look) -> View {
    work(
        look,
        [
            "sidebar",
            "Barra flotante",
            "La memoria en uso, siempre a la vista, y tres botones: liberarla, recortar la pantalla y la ventana pequeña.",
        ],
        "bar",
        look.state.settings().bar,
        |on| Message::Tools(ToolMessage::Bar(on)),
    )
}

/// The one over the games, and while it is on, what it shows and where.
pub fn meter(look: &Look) -> Vec<KeyedView> {
    let settings = look.state.settings();
    let more = if STORE {
        "Gráfica, procesador y memoria en una esquina. No toca el juego ni recibe clics. No se ve con pantalla completa exclusiva: usa ventana sin bordes."
    } else {
        "FPS, gráfica, procesador y memoria en una esquina. No toca el juego ni recibe clics. No se ve con pantalla completa exclusiva: usa ventana sin bordes."
    };
    let on = work(look, ["speed", "Medidor sobre el juego", more], "meter", settings.meter, |on| {
        Message::Tools(ToolMessage::Meter(on))
    });
    let mut all = vec![KeyedView::new("meter", on)];
    if settings.meter && !STORE {
        let more = "Los mide PresentMon, de Intel. Si un juego tiene antitrampas estricto, consulta antes sus normas.";
        let id = "meter-fps";
        let name = ["video_game", "Ver los FPS", more];
        let fps = work(look, name, id, settings.meter_fps, |on| {
            Message::Tools(ToolMessage::MeterFps(on))
        });
        all.push(KeyedView::new(id, fps));
    }
    if settings.meter {
        let names = Corner::ALL.map(|corner| look.t(corner.name())).to_vec();
        let now = Corner::ALL.iter().position(|corner| *corner == settings.meter_corner);
        let texts = ["Sitio del medidor", "En la pantalla principal."];
        let corner = choice(look, "desktop", texts, names, now, |i| {
            Message::Tools(ToolMessage::MeterCorner(
                Corner::ALL.get(i).copied().unwrap_or_default(),
            ))
        });
        all.push(KeyedView::new("meter-corner", corner));
    }
    all
}

pub fn shortcuts(look: &Look, tools: &Tools, parts: &mut Vec<KeyedView>) {
    let Some(there) = tools.there() else {
        parts.push(KeyedView::new("wait", waiting(look, "Buscando…")));
        return;
    };
    let across = match look.room {
        room if room >= 860.0 => 4,
        room if room >= 600.0 => 3,
        _ => 2,
    };
    let width = ((look.room - 2.0 * EDGE - 2.0 - SPACE * f64::from(across - 1))
        / f64::from(across))
    .floor();
    let tiles = there.iter().enumerate().map(|(i, one)| {
        let place = Border::new()
            .grid_column(i as i32 % across)
            .grid_row(i as i32 / across)
            .content(tile(look, *one, width));
        KeyedView::new(format!("{one:?}"), place)
    });
    let grid = Grid::new()
        .columns(vec![GridLength::STAR; across as usize])
        .rows(vec![GridLength::Auto; there.len().div_ceil(across as usize)])
        .column_spacing(SPACE)
        .row_spacing(SPACE)
        .keyed_children(tiles);
    parts.push(KeyedView::new("tools", card(grid).padding(Thickness::uniform(EDGE))));
}

fn tile(look: &Look, tool: Tool, width: f64) -> View {
    let name = look.t(words(tool)[0]);
    Button::new()
        .style(ButtonStyle::Subtle)
        .on_click(does(look, ToolMessage::Open(tool)))
        .automation_id(format!("tool-{tool:?}"))
        .automation_name(name.clone())
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .min_height(56.0)
        .padding(Thickness::new(14.0, 10.0, 12.0, 10.0))
        .content(beside(
            of_tool(tool),
            DRAWING,
            // the drawing, its space and the edges. Without a width, a text that just fits is measured in two lines
            strong(name).width((width - DRAWING - 14.0 - 28.0).max(60.0)),
        ))
        .into()
}

// ---------- the windows that open by themselves

fn popups(look: &Look, tools: &Tools, parts: &mut Vec<KeyedView>) {
    let on = look.state.settings().popups;
    let watch = work(
        look,
        [
            "window",
            "Vigilar las ventanas que se abren solas",
            "Apunta aquí las que salen sin que las pidas, y tú eliges cuáles cerrar. Al apagarlo se borra la lista.",
        ],
        "popups",
        on,
        |on| Message::Tools(ToolMessage::WatchPopups(on)),
    );
    parts.push(KeyedView::new("watch", alone(watch)));
    if !on {
        return;
    }
    let Some((notes, blocked)) = tools.popups() else {
        parts.push(KeyedView::new("wait", waiting(look, "Buscando…")));
        return;
    };
    if notes.seen.is_empty() {
        let none = quiet(look.t("Todavía no se ha abierto ninguna."));
        parts.push(KeyedView::new("none", none));
        return;
    }
    let care =
        "Cuidado con las de tu antivirus: si las bloqueas, puedes perderte un aviso de verdad.";
    parts.push(KeyedView::new("care", quiet(look.t(care))));
    let rows = notes.seen.iter().map(|one| {
        let key = format!("{} {} {}", one.key.program, one.key.class, one.key.title);
        KeyedView::new(key, popup(look, one, blocked.has(&one.key)))
    });
    parts.push(KeyedView::new("seen", list(rows.collect())));
}

fn popup(look: &Look, one: &Seen, blocked: bool) -> View {
    let count = |count: u32| match count {
        1 => look.t("1 vez"),
        count => look.state.with("{0} veces", &[&count.to_string()]),
    };
    let mut about = Vec::new();
    if !one.title.is_empty() {
        about.push(format!("«{}»", one.title));
    }
    let mut when = vec![count(one.times)];
    if let Some((day, hour)) = day_and_hour(&one.last) {
        let day = match now().starts_with(day) {
            true => look.t("Hoy"),
            false => long_date(day, look.state.words().language()),
        };
        when.push(look.state.with("{0}, {1}", &[&day, hour]));
    }
    if blocked && one.stays {
        when.push(look.t("No se deja cerrar"));
    } else if one.closed > 0 {
        when.push(look.state.with("Cerrada por OptiEleven: {0}", &[&count(one.closed)]));
    }
    about.push(when.join(" · "));
    let word = if blocked { "Permitir" } else { "Bloquear" };
    let button = Button::new()
        .on_click(does(look, ToolMessage::Block(one.key.clone(), !blocked)))
        .automation_help_text(format!("{} {}", one.name, one.title))
        .content(look.t(word));
    let drawing = if blocked { "stop" } else { "window" };
    row(look, drawing, texts(one.name.clone(), about), button)
}

// ---------- the app that opens each thing

fn defaults(look: &Look, tools: &Tools, parts: &mut Vec<KeyedView>) {
    let watch = work(
        look,
        [
            "pushpin",
            "Avisarme si cambia una app predeterminada",
            "Algunos programas se ponen ellos solos. El icono junto al reloj te lo dice.",
        ],
        "defaults",
        look.state.settings().defaults,
        |on| Message::Tools(ToolMessage::WatchDefaults(on)),
    );
    parts.push(KeyedView::new("watch", alone(watch)));
    let Some((now, before)) = tools.defaults() else {
        parts.push(KeyedView::new("wait", waiting(look, "Buscando…")));
        return;
    };
    let rows = Kind::ALL.map(|kind| KeyedView::new(kind.name(), opener(look, kind, now, before)));
    parts.push(KeyedView::new("kinds", list(rows.into())));
}

fn opener(look: &Look, kind: Kind, now: &Apps, before: &Apps) -> View {
    let name = look.t(kind.name());
    let app = now.get(&kind).map_or_else(|| look.t("Ninguna"), |app| app.name.clone());
    let Some(old) = before.get(&kind) else {
        let button = Button::new()
            .on_click(does(look, ToolMessage::Choose(kind)))
            .automation_help_text(name.clone())
            .content(look.t("Cambiar"));
        return row(look, of_kind(kind), texts(name, vec![app]), button);
    };
    let back = Button::new()
        .style(ButtonStyle::Accent)
        .on_click(does(look, ToolMessage::Choose(kind)))
        .automation_help_text(name.clone())
        .content(look.state.with("Volver a {0}", &[&old.name]));
    let fine = Button::new()
        .on_click(does(look, ToolMessage::Accept(kind)))
        .automation_help_text(name.clone())
        .content(look.t("Está bien así"));
    let buttons =
        StackPanel::new().orientation(Orientation::Horizontal).spacing(8.0).children((back, fine));
    let changed = look.state.with("Ha cambiado: ahora es {0}. Antes era {1}.", &[&app, &old.name]);
    row(look, of_kind(kind), texts(name, vec![changed]), buttons)
}
