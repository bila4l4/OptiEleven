//! The first page: what the person wants to do, the one thing that matters, how the PC is now, and the last game.

use optieleven_app::edition::STORE;
use optieleven_app::games::{Card, GameMessage, Who, in_a_row};
use optieleven_app::guide::Goal;
use optieleven_app::home::{HomeMessage, Matter};
use optieleven_app::play::{GameTab, PlayMessage};
use optieleven_app::state::{Message, Page, Tab};
use optieleven_app::updates::{News, UpdateMessage};
use windows_reactor::*;

use super::clean::written;
use super::games::cover;
use super::play::memory;
use super::shell::Event;
use super::{Look, alone, art, beside, hero, number, quiet, row, strong, title, together};

pub fn page(look: &Look) -> View {
    let mut parts = vec![KeyedView::new("matter", matter(look))];
    if let Some(news) = news(look) {
        parts.push(KeyedView::new("news", news));
    }
    let asks = title(look.t("¿Qué quieres hacer?")).font_size(20.0);
    parts.extend([
        KeyedView::new("title", asks.margin(Thickness::new(0.0, 6.0, 0.0, -4.0))),
        KeyedView::new("goals", goals(look)),
        KeyedView::new("now", now(look)),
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

/// Each thing that a person wants to do, on a big button that takes there.
fn goals(look: &Look) -> View {
    const SPACE: f64 = 10.0;
    let across = match look.room {
        room if room >= 780.0 => 3,
        room if room >= 480.0 => 2,
        _ => 1,
    };
    let width = ((look.room - SPACE * f64::from(across - 1)) / f64::from(across)).floor();
    let all = Goal::shown().iter().copied().enumerate().map(|(i, goal)| {
        let name = look.t(goal.name());
        let more = look.state.goal(goal);
        // the drawing, its space and the edges. Without a width, a text that just fits is measured in two lines
        let texts = StackPanel::new()
            .spacing(1.0)
            .width((width - 40.0 - 14.0 - 34.0).max(60.0))
            .children((strong(name.clone()).font_size(15.0), quiet(more.clone())));
        let round = ResourceOverrides::new().set("ControlCornerRadius", CornerRadius::from(8.0));
        let button = Button::new()
            .resource_overrides(round)
            .on_click(look.does(Message::Place(goal.spot())))
            .automation_id(format!("goal-{goal:?}"))
            .automation_name(name)
            .automation_help_text(more)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            // all the ones of a line are as tall as the tallest
            .vertical_alignment(VerticalAlignment::Stretch)
            .min_height(76.0)
            .padding(Thickness::new(16.0, 12.0, 16.0, 12.0))
            .content(beside(goal.drawing(), 40.0, texts));
        let place = Border::new()
            .grid_column(i as i32 % across)
            .grid_row(i as i32 / across)
            .content(button);
        KeyedView::new(format!("{goal:?}"), place)
    });
    Grid::new()
        .columns(vec![GridLength::STAR; across as usize])
        .rows(vec![GridLength::Auto; Goal::shown().len().div_ceil(across as usize)])
        .column_spacing(SPACE)
        .row_spacing(SPACE)
        .keyed_children(all)
        .into()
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
const TIP: Mark = ("light_bulb", (250, 190, 60));
const WELL: Mark = ("check_mark", (60, 190, 130));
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
            Some((
                "Ver cuáles",
                Message::Go(Page::Optimize),
                Some(Message::Pick(Tab::Recommended)),
            )),
        ),
        Matter::NotLooked if STORE => stage(
            look,
            TIP,
            look.t("¿Cómo está tu PC?"),
            look.t("Mira en un momento qué va bien y qué se puede mejorar."),
            Some(("Revisar", Message::Home(HomeMessage::Check), None)),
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

/// The one thing that matters now.
fn stage(look: &Look, (drawing, tone): Mark, text: String, more: String, does: Does) -> View {
    let mut buttons = Vec::new();
    let is_missing = matches!(look.state.matter(), Some(Matter::Missing(_)));
    let has_own = does.is_some();
    if let Some(does) = does {
        let button = button(look, "home-matter", text.clone(), does).style(if is_missing {
            ButtonStyle::Default
        } else {
            ButtonStyle::Accent
        });
        buttons.push(KeyedView::new("does", button));
    }
    let press = |id: &str, message, word: &str| {
        Button::new().automation_id(id).on_click(look.does(message)).content(look.t(word))
    };
    if is_missing {
        let all = press("home-all", Message::ApplyAll, "Ponerlos").style(ButtonStyle::Accent);
        buttons.push(KeyedView::new("all", all));
    } else {
        let check = press("home-check", Message::Home(HomeMessage::Check), "Revisar mi PC")
            .style(if has_own { ButtonStyle::Default } else { ButtonStyle::Accent });
        buttons.push(KeyedView::new("check", check));
    }
    let buttons = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(buttons);
    let text = TextBlock::new()
        .text(text)
        .font_family("Segoe UI Variable Display")
        .font_size(if look.narrow { 17.0 } else { 20.0 })
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
        .automation_live_setting(AutomationLiveSetting::Polite);
    let mut texts = vec![KeyedView::new("text", text)];
    if !more.is_empty() {
        texts.push(KeyedView::new("more", quiet(more)));
    }
    let texts = StackPanel::new()
        .spacing(2.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .keyed_children(texts);
    let grid = Grid::new().column_spacing(18.0).row_spacing(14.0);
    let grid = if look.narrow {
        grid.columns([GridLength::Auto, GridLength::STAR])
            .rows([GridLength::Auto, GridLength::Auto])
            .children((art(drawing, 44.0), texts, buttons.grid_column(1).grid_row(1)))
    } else {
        grid.columns([GridLength::Auto, GridLength::STAR, GridLength::Auto]).children((
            art(drawing, 56.0),
            texts,
            buttons.grid_column(2),
        ))
    };
    if tone != WARNING.1 {
        return hero(look, grid).into();
    }
    // what is wrong is not in our colour
    let (r, g, b) = tone;
    Border::new()
        .background(Color::argb(if look.dark { 26 } else { 34 }, r, g, b))
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(10.0)
        .padding(Thickness::new(20.0, 18.0, 20.0, 18.0))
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
    alone(row(look, drawing, texts, end))
}

/// How the PC is now, in one card: four thin bars, each one with a word that anybody understands.
fn now(look: &Look) -> View {
    let across = if look.room >= 700.0 { 4 } else { 2 };
    let bars = measures(look).into_iter().enumerate().map(|(i, one)| {
        let place = Border::new()
            .grid_column(i as i32 % across)
            .grid_row(i as i32 / across)
            .content(bar(look, one));
        KeyedView::new(i.to_string(), place)
    });
    let bars = Grid::new()
        .columns(vec![GridLength::STAR; across as usize])
        .rows(vec![GridLength::Auto; 4 / across as usize])
        .column_spacing(24.0)
        .row_spacing(16.0)
        .keyed_children(bars);
    let name = strong(look.t("Tu PC ahora"))
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .margin(Thickness::new(0.0, 0.0, 0.0, 12.0));
    let pc = Border::new()
        .padding(Thickness::new(17.0, 13.0, 17.0, 15.0))
        .content(StackPanel::new().children((name, bars)));
    let memory = memory(look, look.state.play().session());
    together([KeyedView::new("pc", pc), KeyedView::new("memory", memory)]).into()
}

fn bar(look: &Look, (name, percent, more): Measure) -> View {
    let word = if !more.is_empty() {
        more
    } else {
        match percent {
            None => "–".into(),
            Some(part) if part < 40.0 => look.t("Tranquilo"),
            Some(part) if part < 80.0 => look.t("Trabajando"),
            Some(_) => look.t("A tope"),
        }
    };
    let shown =
        percent.map_or_else(|| "–".into(), |percent| format!("{} %", number(look, percent, 0)));
    let name = look.t(name);
    let bar = ProgressBar::new()
        .is_indeterminate(false)
        .value(percent.unwrap_or(0.0).round())
        .automation_name(format!("{name}: {shown}"));
    let top = Grid::new().columns([GridLength::STAR, GridLength::Auto]).children((
        strong(name),
        quiet(shown).grid_column(1).vertical_alignment(VerticalAlignment::Center),
    ));
    StackPanel::new().spacing(6.0).children((top, bar, quiet(word))).into()
}

/// A name, how full it is and what there is to say.
type Measure = (&'static str, Option<f64>, String);

/// The processor, the graphics card, the memory and the disk.
pub fn measures(look: &Look) -> [Measure; 4] {
    let pulse = look.state.home().pulse();
    let percent = |part: u64, all: u64| (all > 0).then_some(100.0 * part as f64 / all as f64);
    let memory = pulse.memory;
    let used = memory.total.saturating_sub(memory.free);
    let of_card = pulse.card.as_ref();
    let heat = of_card.and_then(|card| card.heat).map(|heat| format!("{heat} °C"));
    let left = |free: u64| look.state.with("{0} libres", &[&written(look, free)]);
    let disk = pulse.disk;
    [
        ("Procesador", pulse.processor, String::new()),
        ("Gráfica", of_card.and_then(|card| card.busy), heat.unwrap_or_default()),
        (
            "Memoria",
            percent(used, memory.total),
            if memory.total > 0 { left(memory.free) } else { String::new() },
        ),
        (
            "Disco",
            disk.and_then(|disk| percent(disk.size - disk.free, disk.size)),
            disk.map(|disk| left(disk.free)).unwrap_or_default(),
        ),
    ]
}

/// How full something is, for the small window.
pub fn ring(look: &Look, name: &'static str, percent: Option<f64>, size: f64) -> View {
    let shown =
        percent.map_or_else(|| "–".into(), |percent| format!("{} %", number(look, percent, 0)));
    let name = look.t(name);
    let tone = if look.dark { 255 } else { 0 };
    // under the part that is full, and as thick as it
    let track = Border::new()
        .width(size)
        .height(size)
        .corner_radius(size / 2.0)
        .border_thickness(size / 8.0)
        .border_brush(Color::argb(28, tone, tone, tone));
    let full = ProgressRing::new()
        .is_indeterminate(false)
        .value(percent.unwrap_or(0.0).round())
        .width(size)
        .height(size)
        .automation_name(format!("{name}: {shown}"));
    let number = TextBlock::new()
        .text(shown)
        .font_family("Segoe UI Variable Display")
        .font_size((size / 4.6).round())
        .font_weight(FontWeight::SEMI_BOLD)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center);
    Grid::new().width(size).height(size).children((track, full, number)).into()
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
