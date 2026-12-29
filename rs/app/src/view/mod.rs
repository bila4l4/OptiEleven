//! What is seen. It only draws the state and says what the person did.

mod check;
mod clean;
mod files;
mod games;
mod history;
mod optimize;
mod pc;
mod programs;
mod repair;
mod settings;
mod shell;
mod space;
mod startup;

use optieleven_app::state::State;
use windows_reactor::*;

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
    bar.on_selected_text_changed(picked).margin(Thickness::new(-12.0, -6.0, 0.0, 0.0)).into()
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
