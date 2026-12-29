//! The first page: the one thing that matters, how the PC is now, and the last game.

use optieleven_app::games::{Card, GameMessage, Who, in_a_row};
use optieleven_app::home::{HomeMessage, Matter};
use optieleven_app::play::{GameTab, PlayMessage};
use optieleven_app::state::{Message, Page, Tab};
use optieleven_app::updates::{News, UpdateMessage};
use windows_reactor::*;

use super::clean::written;
use super::games::cover;
use super::play::memory;
use super::shell::Event;
use super::{Look, art, card, cells, number, page_head, quiet, row, strong};

pub fn page(look: &Look) -> View {
    let mut parts = vec![KeyedView::new("title", page_head(look, Page::Home))];
    if let Some(news) = news(look) {
        parts.push(KeyedView::new("news", news));
    }
    parts.extend([
        KeyedView::new("matter", matter(look)),
        KeyedView::new("now", now(look)),
        KeyedView::new("memory", memory(look, look.state.play().session())),
    ]);
    let games = look.state.games().recent();
    if let Some((game, others)) = games.split_first() {
        parts.push(KeyedView::new("last", last(look, game)));
        if !others.is_empty() {
            parts.push(KeyedView::new("others", others_played(look, others)));
        }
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
    Some(said(look, "gift", "home-news", text, look.t(&more), does))
}

/// A drawing, and the colour that goes under it.
type Mark = (&'static str, (u8, u8, u8));

const WARNING: Mark = ("warning", (245, 160, 40));
const TIP: Mark = ("lightbulb", (250, 190, 60));
const WELL: Mark = ("checkmark_circle", (60, 190, 130));
const PLAYING: Mark = ("trophy", (250, 190, 60));

fn matter(look: &Look) -> View {
    let with = |text: &str, count: usize| look.state.with(text, &[&count.to_string()]);
    let Some(matter) = look.state.matter() else {
        return stage(look, TIP, look.t("Mirando cómo está tu PC…"), String::new(), None);
    };
    match matter {
        Matter::Session => stage(
            look,
            PLAYING,
            look.t("Hay una sesión de juego en marcha"),
            look.t("Termínala para recuperar lo que se cerró."),
            Some((
                "Ver",
                Message::Go(Page::Games),
                Some(Message::Play(PlayMessage::Tab(GameTab::Session))),
            )),
        ),
        Matter::Risks(count) => stage(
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
        Matter::Undone(ids) => stage(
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
        Matter::LowDisk(disk) => stage(
            look,
            WARNING,
            look.state.with("Quedan {0} en el disco de Windows", &[&written(look, disk.free)]),
            look.t("Windows y los juegos necesitan sitio para actualizarse."),
            Some(("Limpiar", Message::Go(Page::Clean), None)),
        ),
        Matter::Missing(count) => stage(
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
        Matter::NotLooked => stage(
            look,
            WELL,
            look.t("Tus ajustes están al día"),
            look.t("Revisa tu PC para saber si hay algo más que mejorar."),
            None,
        ),
        Matter::Fine => {
            stage(look, WELL, look.t("Todo en orden"), look.t("No hay nada que hacer."), None)
        }
    }
}

/// A button, what it does, and what it does after that.
type Does = Option<(&'static str, Message, Option<Message>)>;

fn button(
    look: &Look,
    id: &str,
    help: String,
    (word, first, then): (&str, Message, Option<Message>),
) -> Button {
    let does = look.context.callback(move |()| Event::Both(first.clone(), then.clone()));
    let button = Button::new().automation_id(id).automation_help_text(help).on_click(does);
    button.content(look.t(word))
}

/// The one thing that matters, big: what a person sees first when the window opens.
fn stage(look: &Look, (drawing, tone): Mark, text: String, more: String, does: Does) -> View {
    let mut buttons = Vec::new();
    let is_first = does.is_some();
    if let Some(does) = does {
        let button = button(look, "home-matter", text.clone(), does).style(ButtonStyle::Accent);
        buttons.push(KeyedView::new("does", button));
    }
    let check = Button::new()
        .style(if is_first { ButtonStyle::Default } else { ButtonStyle::Accent })
        .automation_id("home-check")
        .on_click(look.does(Message::Home(HomeMessage::Check)))
        .content(look.t("Revisar mi PC"));
    buttons.push(KeyedView::new("check", check));
    let buttons = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .margin(Thickness::new(0.0, 14.0, 0.0, 0.0))
        .keyed_children(buttons);
    let text = TextBlock::new()
        .text(text)
        .font_family("Segoe UI Variable Display")
        .font_size(if look.narrow { 22.0 } else { 28.0 })
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
        .automation_live_setting(AutomationLiveSetting::Polite);
    let mut texts = vec![KeyedView::new("text", text)];
    if !more.is_empty() {
        texts.push(KeyedView::new("more", quiet(more).font_size(14.0)));
    }
    texts.push(KeyedView::new("buttons", buttons));
    let texts = StackPanel::new()
        .spacing(4.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
    let (r, g, b) = tone;
    let beside: View = if look.narrow {
        Border::new().into()
    } else {
        // three circles, each one softer than the one inside it
        let ring = |size: f64, alpha: u8| {
            Border::new()
                .width(size)
                .height(size)
                .corner_radius(size / 2.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .background(Color::argb(alpha, r, g, b))
        };
        let middle = Border::new()
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .content(art(drawing, 92.0));
        Grid::new()
            .width(180.0)
            .height(180.0)
            .grid_column(1)
            .children((ring(180.0, 16), ring(148.0, 22), ring(116.0, 30), middle))
            .into()
    };
    let grid = Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(if look.narrow { 0.0 } else { 24.0 })
        .children((texts, beside));
    Border::new()
        .background(Color::argb(if look.dark { 26 } else { 34 }, r, g, b))
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(12.0)
        .padding(if look.narrow {
            Thickness::uniform(20.0)
        } else {
            Thickness::new(32.0, 16.0, 28.0, 16.0)
        })
        .content(grid)
        .into()
}

fn said(look: &Look, drawing: &str, id: &str, text: String, more: String, does: Does) -> View {
    let mut texts = vec![KeyedView::new(
        "text",
        strong(text.clone()).automation_live_setting(AutomationLiveSetting::Polite),
    )];
    if !more.is_empty() {
        texts.push(KeyedView::new("more", quiet(more)));
    }
    let texts = StackPanel::new().spacing(1.0).keyed_children(texts);
    let end: View = match does {
        Some(does) => button(look, id, text, does).into(),
        None => Border::new().into(),
    };
    row(look, drawing, texts, end)
}

/// The four rings, each one on its card.
fn now(look: &Look) -> View {
    let all = rings(look).into_iter();
    let all = all
        .map(|ring| card(ring).corner_radius(12.0).padding(Thickness::new(12.0, 18.0, 12.0, 14.0)));
    cells(look, all.map(Into::into).collect())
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

/// The last game: its wide picture whole, with the name over it.
fn last(look: &Look, game: &Card) -> View {
    let games = look.state.games();
    let wide = games.wide(&game.id);
    let has = wide.is_some();
    let color = games.cover(&game.id).or(wide).map_or_else(
        || Color::argb(20, 128, 128, 128),
        |picture| {
            let (r, g, b) = picture.color;
            // soft enough for the text of either theme
            Color::argb(if look.dark { 84 } else { 52 }, r, g, b)
        },
    );
    let on_picture = |text: TextBlock| {
        if has { text.foreground(Color::rgb(255, 255, 255)) } else { text }
    };
    let name = TextBlock::new()
        .text(game.name.clone())
        .font_family("Segoe UI Variable Display")
        .font_size(if look.narrow { 20.0 } else { 26.0 })
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap);
    let above = quiet(look.t("Lo último que jugaste")).opacity(if has { 0.9 } else { 0.78 });
    let texts = StackPanel::new()
        .vertical_alignment(VerticalAlignment::Bottom)
        .grid_column(1)
        .children((on_picture(above), on_picture(name)));
    let mut buttons = Vec::new();
    if let Who::Steam(id) = game.who {
        let play = Button::new()
            .style(ButtonStyle::Accent)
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
    // the button of Windows lets the picture be seen through it
    let see: View = if has {
        Border::new().corner_radius(4.0).background(ThemeBrush::SolidBackground).content(see).into()
    } else {
        see.into()
    };
    buttons.push(KeyedView::new("see", see));
    let buttons = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .vertical_alignment(VerticalAlignment::Bottom)
        .grid_column(2)
        .keyed_children(buttons);
    let first: View = if look.narrow {
        Border::new().into()
    } else {
        cover(games.cover(&game.id), &game.name, (92.0, 138.0))
    };
    let below = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .column_spacing(if look.narrow { 0.0 } else { 18.0 })
        .margin(20.0)
        .vertical_alignment(VerticalAlignment::Bottom)
        .children((first, texts, buttons));
    let content = match wide {
        Some(wide) => {
            let picture = Image::new()
                .stretch(Stretch::UniformToFill)
                .source_data(EncodedImage::new(wide.image.clone()));
            // dark at the bottom, so that the white name is read over any picture
            let shade = Image::new()
                .stretch(Stretch::Fill)
                // Windows draws it a few points short of its place
                .margin(Thickness::new(-8.0, 0.0, -8.0, -12.0))
                .source_svg(EncodedImage::from_static(SHADE.as_bytes()));
            Grid::new()
                .height(if look.narrow { 190.0 } else { 280.0 })
                .children((picture, shade, below))
        }
        None => Grid::new().children((below,)),
    };
    Border::new()
        .background(color)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(12.0)
        .content(content)
        .into()
}

const SHADE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="280" viewBox="0 0 1000 280" preserveAspectRatio="none"><defs><linearGradient id="a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity="0"/><stop offset=".35" stop-color="#000" stop-opacity=".12"/><stop offset="1" stop-color="#000" stop-opacity=".86"/></linearGradient></defs><rect width="1000" height="280" fill="url(#a)"/></svg>"##;

/// The ones before the last, only with their covers.
fn others_played(look: &Look, others: &[&Card]) -> View {
    let count = in_a_row(look.room);
    let covers = others
        .iter()
        .take(count)
        .map(|card| KeyedView::new(card.id.clone(), super::games::one_cover(look, card)));
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        // the edges of each cover are only for when the mouse is over it
        .margin(Thickness::new(-8.0, 0.0, 0.0, 0.0))
        .keyed_children(covers)
        .into()
}
