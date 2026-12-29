//! The drawing of the PC. Its parts are buttons.

use optieleven_app::check::CheckMessage;
use optieleven_app::pc::{HEIGHT, Light, Spot, WIDTH, spots, svg};
use optieleven_app::state::Message;
use optieleven_core::check::rules::{Level, Part};
use windows_reactor::*;

use super::Look;

/// What a part is called in the drawing.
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

/// On the dark of the drawing, whatever the theme is.
pub fn light(level: optieleven_core::check::rules::Level) -> Color {
    color(Light::Is(level))
}

pub fn color(light: Light) -> Color {
    match light {
        Light::Is(Level::Risk) => Color::rgb(0xff, 0x6b, 0x61),
        Light::Is(Level::Better) => Color::rgb(0xff, 0xc9, 0x4d),
        Light::Is(Level::Fine) => Color::rgb(0x4f, 0xe0, 0xb0),
        Light::Looking => Color::rgb(0xff, 0xff, 0xff),
        Light::Off => Color::rgb(0x55, 0x72, 0x6e),
    }
}

fn at(x: f64, y: f64) -> Thickness {
    Thickness::new(x, y, 0.0, 0.0)
}

/// Only the drawing is seen, and a little light when the mouse is over it.
fn bare() -> ResourceOverrides {
    let edges = ["ButtonBorderBrush", "ButtonBorderBrushPointerOver", "ButtonBorderBrushPressed"];
    let edges = edges
        .into_iter()
        .fold(ResourceOverrides::new(), |all, name| all.set(name, Color::argb(0, 0, 0, 0)));
    edges
        .set("ButtonBackgroundPointerOver", Color::argb(0x30, 255, 255, 255))
        .set("ButtonBackgroundPressed", Color::argb(0x18, 255, 255, 255))
}

pub fn drawing(look: &Look, width: f64) -> View {
    let check = look.state.check();
    let mut disks: Vec<_> = check.disks().iter().collect();
    disks.sort_by_key(|disk| (!disk.windows, disk.number));
    let disks: Vec<u32> = disks.into_iter().map(|disk| disk.number).collect();
    let spots = spots(check.is_laptop(), &disks);
    // the first that is not read is the one being read
    let next = spots.iter().find(|spot| !check.has_looked(spot.part)).map(|spot| spot.part);
    let light = |spot: &Spot| match look.state.level(spot.part) {
        Some(level) => Light::Is(level),
        None if check.is_looking() && next == Some(spot.part) => Light::Looking,
        None => Light::Off,
    };
    let lights: Vec<Light> = spots.iter().map(light).collect();
    let picked = check.opened().map(|point| point.part);
    let mirror = look.state.words().right_to_left();
    let picture = svg(check.is_laptop(), &spots, &lights, picked, mirror);
    let scale = width / WIDTH;
    let mut over = Vec::new();
    for (spot, light) in spots.iter().zip(&lights) {
        let name = name(look, spot.part);
        let key = format!("{:?}", spot.part);
        let (x, y) = (spot.label.0 * scale, spot.label.1 * scale);
        let dot = Ellipse::new().width(9.0).height(9.0).fill(color(*light));
        let label = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(5.0)
            .margin(at(x, y - 9.0))
            .horizontal_alignment(HorizontalAlignment::Left)
            .vertical_alignment(VerticalAlignment::Top)
            .children((
                dot.vertical_alignment(VerticalAlignment::Center),
                TextBlock::new()
                    .text(name.clone())
                    .font_size(12.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(Color::rgb(255, 255, 255)),
            ));
        over.push(KeyedView::new(format!("{key} name"), label));
        // only what has something to say can be pressed
        if let Light::Is(level) = light {
            let button = Button::new()
                .background(Color::argb(0, 0, 0, 0))
                .resource_overrides(bare())
                .width((spot.w + 10.0) * scale)
                .height((spot.h + 10.0) * scale)
                .margin(at((spot.x - 5.0) * scale, (spot.y - 5.0) * scale))
                .horizontal_alignment(HorizontalAlignment::Left)
                .vertical_alignment(VerticalAlignment::Top)
                .automation_name(format!("{name}: {}", look.t(word(*level))))
                .on_click(look.does(Message::Check(CheckMessage::Pick(spot.part))));
            over.push(KeyedView::new(key, button));
        }
    }
    let picture = Image::new()
        .source_svg(EncodedImage::new(picture.into_bytes()))
        .width(width)
        .height(HEIGHT * scale);
    Border::new()
        .background(Color::rgb(0x0f, 0x24, 0x22))
        .corner_radius(8.0)
        .width(width)
        .height(HEIGHT * scale)
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Top)
        .content(Grid::new().children((picture, Grid::new().keyed_children(over))))
        .into()
}
