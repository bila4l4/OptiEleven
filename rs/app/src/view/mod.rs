//! What is seen. It only draws the state and says what the person did.

mod check;
mod files;
mod games;
mod history;
mod optimize;
mod pc;
mod settings;
mod shell;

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

fn quiet(text: String) -> TextBlock {
    TextBlock::new().text(text).font_size(13.0).opacity(0.78).text_wrapping(TextWrapping::Wrap)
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
