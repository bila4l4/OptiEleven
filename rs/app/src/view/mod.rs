//! What is seen. It only draws the state and says what the person did.

mod check;
mod clean;
mod files;
mod games;
mod history;
mod home;
mod installer;
mod optimize;
mod pc;
mod play;
mod programs;
mod repair;
mod settings;
mod sheet;
mod shell;
mod slow;
mod small;
mod space;
mod startup;
mod tools;

use optieleven_app::state::{Message, Page, State};
use windows_reactor::*;

pub use installer::{Installer, Wants};
pub use shell::{Options, Shell};

use shell::Event;

/// What every part needs to draw itself.
struct Look<'a> {
    state: &'a State,
    dark: bool,
    /// There is little room: the drawings go away.
    narrow: bool,
    /// Files are being dragged over the window.
    over: bool,
    /// How wide the page is, without its edges.
    room: f64,
    context: &'a ViewContext<Shell>,
}

impl Look<'_> {
    fn t(&self, text: &str) -> String {
        self.state.t(text)
    }

    fn does(&self, message: Message) -> Callback<()> {
        self.context.message(Event::State(message))
    }
}

/// The parts of the place of the menu where the person is, all of them in sight: in as many lines as they need.
fn parts_of(look: &Look) -> View {
    /// Between two of them.
    const SPACE: f64 = 8.0;
    let now = look.state.spot();
    let area = look.state.area();
    let place = area.map(|area| area.name()).unwrap_or_default();
    let mut lines: Vec<Vec<KeyedView>> = vec![Vec::new()];
    let mut left = look.room;
    for (spot, name) in area.map(|area| area.parts()).unwrap_or_default() {
        let name = look.t(name);
        // about what the letters need, with the edges of the button
        let width = name.chars().count() as f64 * 8.2 + 34.0;
        if left < width && left < look.room {
            lines.push(Vec::new());
            left = look.room;
        }
        left -= width + SPACE;
        let round = ResourceOverrides::new().set("ControlCornerRadius", CornerRadius::from(18.0));
        let is_now = *spot == now;
        let button = Button::new()
            .resource_overrides(round)
            .style(if is_now { ButtonStyle::Accent } else { ButtonStyle::Default })
            .min_height(36.0)
            .padding(Thickness::new(16.0, 6.0, 16.0, 7.0))
            .automation_id(format!("part-{}", spot.word()))
            // on some pages there are buttons with the same word
            .automation_help_text(look.t(if is_now { "Estás aquí" } else { place }))
            .on_click(look.does(Message::Part(*spot)))
            .content(name);
        lines
            .last_mut()
            .expect("there is always one")
            .push(KeyedView::new(format!("{spot:?}"), button));
    }
    let lines = lines.into_iter().enumerate().map(|(index, line)| {
        let line = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(SPACE)
            .keyed_children(line);
        KeyedView::new(index.to_string(), line)
    });
    StackPanel::new().spacing(SPACE).keyed_children(lines).into()
}

/// One of the drawings of `art`. It says nothing to a screen reader: the text beside it does.
fn art(name: &str, size: f64) -> Border {
    let place =
        Border::new().width(size).height(size).vertical_alignment(VerticalAlignment::Center);
    match optieleven_app::art::file(name) {
        Some(file) => place.content(Image::new().source_svg(EncodedImage::from_static(file))),
        None => place,
    }
}

/// A drawing, and the texts of a card beside it.
fn beside(name: &str, texts: impl Into<View>) -> Grid {
    let texts =
        Border::new().grid_column(1).vertical_alignment(VerticalAlignment::Center).content(texts);
    Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(14.0)
        .children((art(name, 40.0), texts))
}

/// The top of a page: the place of the menu where it is, with its drawing, and what it is for.
fn page_head(look: &Look) -> View {
    let Some(area) = look.state.area() else {
        return Border::new().into();
    };
    let mut texts = vec![KeyedView::new("name", title(look.t(area.name())))];
    if !area.about().is_empty() {
        texts.push(KeyedView::new("about", quiet(look.t(area.about())).font_size(14.0)));
    }
    let texts = StackPanel::new()
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
    let head = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(16.0)
        .children((art(area.drawing(), 48.0), texts));
    if !look.state.is_guided() {
        return head.into();
    }
    let back = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("guide")
        .on_click(look.does(Message::Go(Page::Slow)))
        .horizontal_alignment(HorizontalAlignment::Left)
        .content(look.t("Volver a la guía"));
    StackPanel::new().spacing(12.0).children((back, head)).into()
}

fn title(text: String) -> TextBlock {
    TextBlock::new()
        .text(text)
        .font_family("Segoe UI Variable Display")
        .font_size(28.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .automation_heading_level(AutomationHeadingLevel::Level1)
}

fn strong(text: String) -> TextBlock {
    TextBlock::new()
        .text(text)
        .font_size(14.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
}

/// The number that a page is for.
fn big(text: String) -> TextBlock {
    TextBlock::new()
        .text(text)
        .font_family("Segoe UI Variable Display")
        .font_size(40.0)
        .font_weight(FontWeight::SEMI_BOLD)
}

fn quiet(text: String) -> TextBlock {
    TextBlock::new().text(text).font_size(13.0).opacity(0.78).text_wrapping(TextWrapping::Wrap)
}

/// The picture of a program, or an empty window when it has none.
fn picture(icon: Option<&optieleven_app::icon::Icon>, size: f64) -> View {
    let place =
        Border::new().width(size).height(size).vertical_alignment(VerticalAlignment::Center);
    match icon {
        Some(icon) => {
            let image = Image::new().source_data(EncodedImage::new(icon.clone()));
            place.content(image).into()
        }
        None => place
            .content(FontIcon::new().glyph("\u{E737}").font_size(size * 0.7).opacity(0.5))
            .into(),
    }
}

fn card(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(6.0)
        .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
        .content(content)
}

/// A picture, what it is, and what can be done.
fn row(look: &Look, drawing: &str, texts: impl Into<View>, end: impl Into<View>) -> View {
    let icon = art(drawing, 40.0);
    let texts =
        Border::new().grid_column(1).vertical_alignment(VerticalAlignment::Center).content(texts);
    let end = Border::new().vertical_alignment(VerticalAlignment::Center).content(end);
    let first = GridLength::Pixel(40.0);
    let grid = Grid::new().column_spacing(14.0);
    let grid: View = if look.narrow {
        let end = end
            .grid_column(1)
            .grid_row(1)
            .horizontal_alignment(HorizontalAlignment::Left)
            .margin(Thickness::new(0.0, 8.0, 0.0, 0.0));
        grid.columns([first, GridLength::STAR])
            .rows([GridLength::Auto, GridLength::Auto])
            .children((icon, texts, end))
            .into()
    } else {
        grid.columns([first, GridLength::STAR, GridLength::Auto])
            .children((icon, texts, end.grid_column(2)))
            .into()
    };
    card(grid).into()
}

#[derive(Clone, Copy)]
struct Bar {
    /// From 0 to 1.
    high: f64,
    tone: Color,
}

/// The oldest first. They say nothing to a screen reader: the numbers beside them do.
fn bars(all: Vec<Bar>, height: f64) -> View {
    let count = all.len();
    let views = all.into_iter().enumerate().map(|(index, bar)| {
        let bar = Border::new()
            .grid_column(index as i32)
            .height((bar.high.clamp(0.0, 1.0) * height).max(3.0))
            .corner_radius(2.0)
            .vertical_alignment(VerticalAlignment::Bottom)
            .background(bar.tone);
        KeyedView::new(index.to_string(), bar)
    });
    Grid::new()
        .height(height)
        .column_spacing(2.0)
        .columns(vec![GridLength::STAR; count.max(1)])
        .keyed_children(views)
        .into()
}

fn number(look: &Look, value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    match look.state.words().language() {
        "es" | "fr" => text.replace('.', ","),
        _ => text,
    }
}

/// A number with its name over it.
fn cell(name: String, value: String, unit: &str) -> View {
    let value = TextBlock::new()
        .text(value)
        .font_family("Segoe UI Variable Display")
        .font_size(24.0)
        .font_weight(FontWeight::SEMI_BOLD);
    let unit = quiet(unit.into())
        .vertical_alignment(VerticalAlignment::Bottom)
        .margin(Thickness::new(0.0, 0.0, 0.0, 4.0));
    let row =
        StackPanel::new().orientation(Orientation::Horizontal).spacing(5.0).children((value, unit));
    StackPanel::new().children((quiet(name), row)).into()
}

fn cells(look: &Look, all: Vec<View>) -> View {
    let across = if look.narrow { 2 } else { all.len() };
    let rows = all.len().div_ceil(across);
    let views = all.into_iter().enumerate().map(|(index, view)| {
        let place = Border::new()
            .grid_column((index % across) as i32)
            .grid_row((index / across) as i32)
            .content(view);
        KeyedView::new(index.to_string(), place)
    });
    Grid::new()
        .columns(vec![GridLength::STAR; across])
        .rows(vec![GridLength::Auto; rows])
        .column_spacing(12.0)
        .row_spacing(10.0)
        .keyed_children(views)
        .into()
}

/// Keys, services and tasks, as Windows writes them, to read them and to copy them.
pub fn technical(lines: &[String]) -> Option<KeyedView> {
    let text = TextBlock::new()
        .text(lines.join("\n"))
        .font_family("Cascadia Mono, Consolas")
        .font_size(12.0)
        .opacity(0.72)
        .text_wrapping(TextWrapping::Wrap)
        .is_text_selection_enabled(true)
        .margin(Thickness::new(0.0, 4.0, 0.0, 0.0));
    (!lines.is_empty()).then(|| KeyedView::new("technical", text))
}
