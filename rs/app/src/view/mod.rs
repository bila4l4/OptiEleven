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
mod small;
mod space;
mod startup;

use optieleven_app::state::State;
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

    fn does(&self, message: optieleven_app::state::Message) -> Callback<()> {
        self.context.message(Event::State(message))
    }
}

/// The parts of a page.
fn tabs<T: Copy + PartialEq + std::fmt::Debug + 'static>(
    look: &Look,
    all: &[T],
    name: fn(T) -> &'static str,
    now: T,
    pick: fn(T) -> optieleven_app::state::Message,
) -> View {
    let names: Vec<_> = all.iter().map(|tab| (*tab, look.t(name(*tab)))).collect();
    let items = names.clone().into_iter().map(|(tab, name)| {
        let item = SelectorBarItem::new().text(name).is_selected(tab == now);
        KeyedView::new(format!("{tab:?}"), item)
    });
    let bar = SelectorBar::new().keyed_items(items);
    let picked = look.context.callback(move |text: Option<std::rc::Rc<str>>| {
        let tab = names.iter().find(|(_, name)| text.as_deref() == Some(name.as_str()));
        match tab {
            Some((tab, _)) if *tab != now => Event::State(pick(*tab)),
            _ => Event::Nothing,
        }
    });
    slides(bar.on_selected_text_changed(picked))
}

/// The tabs start where the texts start, and slide when there is no room for all of them.
fn slides(bar: SelectorBar) -> View {
    ScrollViewer::new()
        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
        .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
        .margin(Thickness::new(-12.0, -6.0, 0.0, 0.0))
        .content(bar)
        .into()
}

/// One of the colour drawings of `art`. It says nothing to a screen reader: the text beside it does.
fn art(name: &str, size: f64) -> View {
    let place =
        Border::new().width(size).height(size).vertical_alignment(VerticalAlignment::Center);
    let Some(file) = optieleven_app::art::file(name) else { return place.into() };
    let picture = EncodedImage::from_static(file);
    place
        .content(if optieleven_app::art::is_svg(file) {
            Image::new().source_svg(picture)
        } else {
            Image::new().source_data(picture)
        })
        .into()
}

/// The drawing on a soft square, as big as the texts beside it.
fn tile(look: &Look, name: &str, size: f64) -> Border {
    let tone = if look.dark { 255 } else { 0 };
    Border::new()
        .width(size)
        .height(size)
        .corner_radius(size / 5.0)
        .background(Color::argb(if look.dark { 15 } else { 10 }, tone, tone, tone))
        .vertical_alignment(VerticalAlignment::Center)
        .content(
            Grid::new()
                .horizontal_alignment(HorizontalAlignment::Center)
                .children((art(name, size * 0.62),)),
        )
}

/// A drawing, and the texts of a card beside it.
fn beside(look: &Look, name: &str, texts: impl Into<View>) -> Grid {
    let texts =
        Border::new().grid_column(1).vertical_alignment(VerticalAlignment::Center).content(texts);
    Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(14.0)
        .children((tile(look, name, 40.0), texts))
}

/// The top of a page: its drawing, the same one of the menu, and its name.
fn page_head(look: &Look, page: optieleven_app::state::Page) -> StackPanel {
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(14.0)
        .children((art(optieleven_app::art::of_page(page), 36.0), title(look.t(page.name()))))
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
    let icon = tile(look, drawing, 40.0);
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
