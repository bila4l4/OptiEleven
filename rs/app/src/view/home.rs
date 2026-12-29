//! The first page: the one thing that matters, how the PC is now, and the last game.

use optieleven_app::games::{Card, GameMessage, Who};
use optieleven_app::home::{HomeMessage, Matter};
use optieleven_app::play::{GameTab, PlayMessage};
use optieleven_app::state::{Message, Page, Tab};
use optieleven_app::updates::{News, UpdateMessage};
use windows_reactor::*;

use super::clean::written;
use super::games::cover;
use super::play::memory;
use super::shell::Event;
use super::{Look, card, cells, number, quiet, row, strong, title};

pub fn page(look: &Look) -> View {
    let check = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("home-check")
        .vertical_alignment(VerticalAlignment::Center)
        .on_click(look.does(Message::Home(HomeMessage::Check)))
        .content(look.t("Revisar mi PC"));
    let head = Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .children((title(look.t(Page::Home.name())), check.grid_column(1)));
    let mut parts = vec![KeyedView::new("title", head)];
    if let Some(news) = news(look) {
        parts.push(KeyedView::new("news", news));
    }
    parts.extend([
        KeyedView::new("matter", matter(look)),
        KeyedView::new("now", now(look)),
        KeyedView::new("memory", memory(look, look.state.play().session())),
    ]);
    if let Some(game) = look.state.games().last() {
        parts.push(KeyedView::new("last", last(look, game)));
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

/// A new version of OptiEleven. What goes on behind says nothing here.
fn news(look: &Look) -> Option<View> {
    let updates = look.state.updates();
    let does = |word, message| Some((word, Message::Updates(message), None));
    let (text, version, more, does) = match updates.news() {
        News::There(version) => (
            "Hay una versión nueva: OptiEleven {0}",
            version,
            "Windows te pedirá permiso.".to_string(),
            does("Actualizar", UpdateMessage::Bring),
        ),
        News::Waits(version) => (
            "OptiEleven {0} está lista",
            version,
            "Entra sola cuando cierres la ventana.".to_string(),
            does("Reiniciar", UpdateMessage::Restart),
        ),
        _ => return None,
    };
    let text = look.state.with(text, &[version]);
    Some(said(look, NEW, "home-news", text, look.t(&more), does))
}

/// The glyphs of Windows for a warning, for something to do and for all well.
const WARNING: &str = "\u{E7BA}";
const TIP: &str = "\u{EA80}";
const WELL: &str = "\u{E930}";
const NEW: &str = "\u{E895}";

fn matter(look: &Look) -> View {
    let said = |look, glyph, text, more, does| said(look, glyph, "home-matter", text, more, does);
    let with = |text: &str, count: usize| look.state.with(text, &[&count.to_string()]);
    let Some(matter) = look.state.matter() else {
        return said(look, TIP, look.t("Mirando cómo está tu PC…"), String::new(), None);
    };
    match matter {
        Matter::Session => said(
            look,
            TIP,
            look.t("Hay una sesión de juego en marcha"),
            look.t("Termínala para recuperar lo que se cerró."),
            Some((
                "Ver",
                Message::Go(Page::Games),
                Some(Message::Play(PlayMessage::Tab(GameTab::Session))),
            )),
        ),
        Matter::Risks(count) => said(
            look,
            WARNING,
            if count == 1 {
                look.t("Hay 1 cosa en riesgo")
            } else {
                with("Hay {0} cosas en riesgo", count)
            },
            look.t("Las encontró la última revisión."),
            Some(("Ver", Message::Go(Page::Check), None)),
        ),
        Matter::Undone(ids) => said(
            look,
            WARNING,
            if ids.len() == 1 {
                look.t("Windows ha deshecho 1 ajuste")
            } else {
                with("Windows ha deshecho {0} ajustes", ids.len())
            },
            look.t("Suele pasar después de una actualización."),
            Some(("Volver a aplicar", Message::Home(HomeMessage::Again), None)),
        ),
        Matter::LowDisk(disk) => said(
            look,
            WARNING,
            look.state.with("Quedan {0} en el disco de Windows", &[&written(look, disk.free)]),
            look.t("Windows y los juegos necesitan sitio para actualizarse."),
            Some(("Limpiar", Message::Go(Page::Clean), None)),
        ),
        Matter::Missing(count) => said(
            look,
            TIP,
            if count == 1 {
                look.t("Falta 1 ajuste recomendado")
            } else {
                with("Faltan {0} ajustes recomendados", count)
            },
            look.t("Son seguros y se pueden deshacer uno a uno."),
            Some(("Ver", Message::Go(Page::Optimize), Some(Message::Pick(Tab::Recommended)))),
        ),
        Matter::NotLooked => said(
            look,
            WELL,
            look.t("Tus ajustes están al día"),
            look.t("Revisa tu PC para saber si hay algo más que mejorar."),
            None,
        ),
        Matter::Fine => {
            said(look, WELL, look.t("Todo en orden"), look.t("No hay nada que hacer."), None)
        }
    }
}

/// A button, what it does, and what it does after that.
type Does = Option<(&'static str, Message, Option<Message>)>;

fn said(look: &Look, glyph: &str, id: &str, text: String, more: String, does: Does) -> View {
    let mut texts = vec![KeyedView::new(
        "text",
        strong(text.clone()).automation_live_setting(AutomationLiveSetting::Polite),
    )];
    if !more.is_empty() {
        texts.push(KeyedView::new("more", quiet(more)));
    }
    let texts = StackPanel::new().spacing(1.0).keyed_children(texts);
    let end: View = match does {
        Some((word, first, then)) => {
            let does = look.context.callback(move |()| Event::Both(first.clone(), then.clone()));
            let button = Button::new().automation_id(id).automation_help_text(text).on_click(does);
            button.content(look.t(word)).into()
        }
        None => Border::new().into(),
    };
    row(look, glyph, texts, end)
}

/// The four rings.
fn now(look: &Look) -> View {
    card(cells(look, rings(look))).padding(Thickness::new(16.0, 18.0, 16.0, 16.0)).into()
}

/// The processor, the graphics card, the memory and the disk.
pub fn rings(look: &Look) -> Vec<View> {
    let pulse = look.state.home().pulse();
    let percent = |part: u64, all: u64| (all > 0).then_some(100.0 * part as f64 / all as f64);
    let memory = pulse.memory;
    let used = memory.total.saturating_sub(memory.free);
    let of_card = pulse.card.as_ref();
    let heat = of_card.and_then(|card| card.heat).map(|heat| format!("{heat} °C"));
    let left = |free: u64| look.state.with("{0} libres", &[&written(look, free)]);
    let disk = pulse.disk;
    vec![
        ring(look, "Procesador", pulse.processor, String::new()),
        ring(look, "Gráfica", of_card.and_then(|card| card.busy), heat.unwrap_or_default()),
        ring(
            look,
            "Memoria",
            percent(used, memory.total),
            if memory.total > 0 { left(memory.free) } else { String::new() },
        ),
        ring(
            look,
            "Disco",
            disk.and_then(|disk| percent(disk.size - disk.free, disk.size)),
            disk.map(|disk| left(disk.free)).unwrap_or_default(),
        ),
    ]
}

fn ring(look: &Look, name: &'static str, percent: Option<f64>, more: String) -> View {
    const SIZE: f64 = 96.0;
    let shown =
        percent.map_or_else(|| "–".into(), |percent| format!("{} %", number(look, percent, 0)));
    let name = look.t(name);
    let tone = if look.dark { 255 } else { 0 };
    // under the part that is full, and as thick as it
    let track = Border::new()
        .width(SIZE)
        .height(SIZE)
        .corner_radius(SIZE / 2.0)
        .border_thickness(SIZE / 8.0)
        .border_brush(Color::argb(28, tone, tone, tone));
    let full = ProgressRing::new()
        .is_indeterminate(false)
        .value(percent.unwrap_or(0.0).round())
        .width(SIZE)
        .height(SIZE)
        .automation_name(format!("{name}: {shown}"));
    let number = TextBlock::new()
        .text(shown)
        .font_family("Segoe UI Variable Display")
        .font_size(20.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center);
    let ring = Grid::new().width(SIZE).height(SIZE).children((track, full, number));
    let middle = |text: TextBlock| text.horizontal_alignment(HorizontalAlignment::Center);
    StackPanel::new()
        .spacing(2.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .children((
            ring,
            middle(strong(name)).margin(Thickness::new(0.0, 8.0, 0.0, 0.0)),
            middle(quiet(more)),
        ))
        .into()
}

fn last(look: &Look, game: &Card) -> View {
    let games = look.state.games();
    let wide = games.wide(&game.id);
    let color = games.cover(&game.id).or(wide).map_or_else(
        || Color::argb(20, 128, 128, 128),
        |picture| {
            let (r, g, b) = picture.color;
            // soft enough for the text of either theme
            Color::argb(if look.dark { 84 } else { 52 }, r, g, b)
        },
    );
    let above: View = match wide {
        Some(wide) => Border::new()
            .height(if look.narrow { 120.0 } else { 190.0 })
            .corner_radius(CornerRadius::new(8.0, 8.0, 0.0, 0.0))
            .content(
                Image::new()
                    .stretch(Stretch::UniformToFill)
                    .source_data(EncodedImage::new(wide.image.clone())),
            )
            .into(),
        None => Border::new().into(),
    };
    let name = TextBlock::new()
        .text(game.name.clone())
        .font_family("Segoe UI Variable Display")
        .font_size(20.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap);
    let texts = StackPanel::new()
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .children((quiet(look.t("Lo último que jugaste")), name));
    let mut buttons = Vec::new();
    if let Who::Steam(id) = game.who {
        let play = Button::new()
            .automation_id("home-play")
            .on_click(look.does(Message::Games(GameMessage::Play(id))))
            .content(look.t("Jugar"));
        buttons.push(KeyedView::new("play", play));
    }
    let see = Button::new()
        .automation_id("home-game")
        .automation_help_text(game.name.clone())
        .on_click(look.does(Message::Home(HomeMessage::Game)))
        .content(look.t("Ver"));
    buttons.push(KeyedView::new("see", see));
    let buttons = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(2)
        .keyed_children(buttons);
    // the wide picture already says which one it is
    let first: View = if wide.is_some() || look.narrow {
        Border::new().into()
    } else {
        cover(games.cover(&game.id), &game.name, (64.0, 96.0))
    };
    let below = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .column_spacing(if wide.is_some() || look.narrow { 0.0 } else { 16.0 })
        .margin(Thickness::new(16.0, 12.0, 16.0, 12.0))
        .children((first, texts, buttons))
        .grid_row(1);
    Border::new()
        .background(color)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .content(Grid::new().rows([GridLength::Auto, GridLength::Auto]).children((above, below)))
        .into()
}
