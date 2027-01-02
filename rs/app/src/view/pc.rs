//! The pieces of the PC: what each one is, and a sign with how it is. With a click, only its points are shown.

use optieleven_app::check::CheckMessage;
use optieleven_app::pc::{about, pieces};
use optieleven_app::state::Message;
use optieleven_core::check::rules::{Level, Part};
use windows_reactor::*;

use super::{DRAWING, Look, art, card, quiet, strong};

/// What a part is called.
pub fn name(look: &Look, part: Part) -> String {
    let letter = |number: u32| {
        let disk = look.state.check().disks().iter().find(|disk| disk.number == number)?;
        disk.volumes.first().map(|volume| volume.letter)
    };
    match part {
        Part::Cpu => look.t("Procesador"),
        Part::Ram => look.t("Memoria"),
        Part::Gpu => look.t("Gráfica"),
        Part::Screen => look.t("Pantalla"),
        Part::Windows => "Windows".into(),
        Part::Disk(number) => match letter(number) {
            Some(letter) => look.state.with("Disco {0}:", &[&letter.to_string()]),
            None => look.t("Disco"),
        },
    }
}

pub fn word(level: Level) -> &'static str {
    match level {
        Level::Risk => "En riesgo",
        Level::Better => "Se puede mejorar",
        Level::Fine => "Va bien",
    }
}

/// On a dark card, whatever the theme is.
pub fn light(level: Level) -> Color {
    match level {
        Level::Risk => Color::rgb(0xff, 0x6b, 0x61),
        Level::Better => Color::rgb(0xff, 0xc9, 0x4d),
        Level::Fine => Color::rgb(0x4f, 0xe0, 0xb0),
    }
}

/// Which of the drawings of `art` a part has.
pub fn drawing(look: &Look, part: Part) -> &'static str {
    match part {
        Part::Cpu => "chip",
        Part::Ram => "memory",
        Part::Gpu => "video_game",
        Part::Disk(_) => "drive",
        Part::Screen if look.state.check().is_laptop() => "laptop",
        Part::Screen => "desktop",
        Part::Windows => "window",
    }
}

/// How wide the drawing of a part is, with its sign.
pub const SIGNED: f64 = DRAWING + 10.0;

/// A drawing with a small round sign on its corner.
pub fn signed(name: &str, sign: Option<View>) -> Grid {
    let drawing = art(name, DRAWING)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Top);
    let sign = sign.unwrap_or_else(|| Border::new().into());
    let sign = Border::new()
        .horizontal_alignment(HorizontalAlignment::Right)
        .vertical_alignment(VerticalAlignment::Bottom)
        .content(sign);
    Grid::new().width(SIGNED).height(DRAWING + 5.0).children((drawing, sign))
}

/// It has a shape besides the colour. White is read on the three of them.
pub fn sign(level: Level) -> View {
    let (letter, color) = match level {
        Level::Risk => ("!", Color::rgb(0xd1, 0x3a, 0x2b)),
        Level::Better => ("↑", Color::rgb(0xb5, 0x70, 0x00)),
        Level::Fine => ("✓", Color::rgb(0x0b, 0x84, 0x5a)),
    };
    let letter = TextBlock::new()
        .text(letter)
        .font_family("Segoe UI, Segoe UI Symbol")
        .font_size(11.0)
        .font_weight(FontWeight::BOLD)
        .foreground(Color::rgb(255, 255, 255))
        .margin(Thickness::new(0.0, 0.0, 0.0, 1.0))
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center);
    let size = 17.0;
    Border::new()
        .width(size)
        .height(size)
        .corner_radius(size / 2.0)
        .background(color)
        .content(letter)
        .into()
}

/// The sign of the one that is being read, on something: over the drawing alone it is not seen.
fn reading(look: &Look) -> View {
    let back = if look.dark { Color::rgb(0x32, 0x32, 0x32) } else { Color::rgb(255, 255, 255) };
    Border::new()
        .corner_radius(10.0)
        .background(back)
        .padding(Thickness::uniform(2.0))
        .content(ProgressRing::new().is_active(true).width(16.0).height(16.0))
        .into()
}

/// What is looked at in a part, while it is not known what it is.
fn looked_at(part: Part) -> &'static str {
    match part {
        Part::Cpu => "Modelo y errores",
        Part::Ram => "Velocidad y módulos",
        Part::Gpu => "Controlador y temperatura",
        Part::Disk(_) => "Salud, errores y sitio libre",
        Part::Screen => "Resolución y hercios",
        Part::Windows => "Seguridad, fallos y arranque",
    }
}

/// Between two of them.
const SPACE: f64 = 2.0;
/// Around all of them.
const EDGE: f64 = 6.0;
/// At each side of a name.
const SIDE: f64 = 4.0;
/// The least that a name and a model need.
const LEAST: f64 = 112.0;

/// All of them, in as many lines as they need, and none much emptier than the others.
pub fn parts(look: &Look) -> View {
    let check = look.state.check();
    let all = pieces(check.disks());
    let room = look.room - 2.0 * EDGE - 2.0;
    let most = ((room / LEAST) as usize).clamp(2, 8);
    let lines = all.len().div_ceil(most);
    let across = all.len().div_ceil(lines);
    let width = ((room - SPACE * (across - 1) as f64) / across as f64).floor();
    // the first that is not read is the one being read
    let next = all.iter().copied().find(|part| !check.has_looked(*part));
    let next = next.filter(|_| check.is_looking());
    let tiles = all.iter().enumerate().map(|(i, part)| {
        let place = Border::new()
            .grid_column((i % across) as i32)
            .grid_row((i / across) as i32)
            .content(tile(look, *part, width, next == Some(*part)));
        KeyedView::new(format!("{part:?}"), place)
    });
    let grid = Grid::new()
        .columns(vec![GridLength::STAR; across])
        .rows(vec![GridLength::Auto; lines])
        .column_spacing(SPACE)
        .row_spacing(SPACE)
        .keyed_children(tiles);
    card(grid).padding(Thickness::uniform(EDGE)).into()
}

fn tile(look: &Look, part: Part, width: f64, is_next: bool) -> View {
    let check = look.state.check();
    let level = look.state.level(part);
    let sign_of = match level {
        Some(level) => Some(sign(level)),
        None if is_next => Some(reading(look)),
        None if check.is_looking() && check.has_looked(part) => Some(sign(Level::Fine)),
        None => None,
    };
    let more = match check.report() {
        None => look.t(looked_at(part)),
        Some(_) => about(check.facts(), part, look.state.words()).unwrap_or_else(|| "–".into()),
    };
    let name = name(look, part);
    let inside = (width - 2.0 * SIDE - 2.0).max(60.0);
    let center = |text: TextBlock| text.text_alignment(TextAlignment::Center).width(inside);
    let texts = StackPanel::new()
        .children((center(strong(name.clone())), center(quiet(more.clone()).font_size(12.0))));
    let icon =
        signed(drawing(look, part), sign_of).horizontal_alignment(HorizontalAlignment::Center);
    let inside = StackPanel::new()
        .spacing(6.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .children((icon, texts));
    let edge = Thickness::new(SIDE, 12.0, SIDE, 12.0);
    // only what has something to say can be pressed
    let Some(level) = level else {
        return Border::new().padding(edge).content(inside).into();
    };
    let is_picked = check.picked() == Some(part);
    let tone = if look.dark { 255 } else { 0 };
    let back = Color::argb(if is_picked { 20 } else { 0 }, tone, tone, tone);
    Button::new()
        .style(ButtonStyle::Subtle)
        .background(back)
        .padding(edge)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch)
        .vertical_content_alignment(VerticalAlignment::Top)
        .automation_id(format!("piece-{part:?}"))
        .automation_name(format!("{name}: {}", look.t(word(level))))
        .automation_help_text(more)
        .on_click(look.does(Message::Check(CheckMessage::Pick(part))))
        .content(inside)
        .into()
}
