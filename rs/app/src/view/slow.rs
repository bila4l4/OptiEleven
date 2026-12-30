//! The guide for a slow PC: four steps in order, each one with its button.

use optieleven_app::guide::Advice;
use optieleven_app::state::{Message, Page};
use windows_reactor::*;

use super::{Look, art, card, quiet, strong, title};

pub fn page(look: &Look) -> View {
    let back = Button::new()
        .automation_id("back")
        .on_click(look.does(Message::Go(Page::Home)))
        .horizontal_alignment(HorizontalAlignment::Left)
        .content(look.t("Volver"));
    let about = "Haz los pasos en orden. Puedes parar cuando quieras.";
    let texts = StackPanel::new()
        .spacing(4.0)
        .children((title(look.t("Mi PC va lento")), quiet(look.t(about)).font_size(15.0)));
    let left: Vec<_> = Advice::ALL.map(|step| (step, look.state.step(step))).into();
    let first = left.iter().find(|(_, text)| text.is_some()).map(|(step, _)| *step);
    let steps = left.into_iter().enumerate().map(|(index, (step, text))| {
        KeyedView::new(format!("{step:?}"), one(look, index + 1, step, text, first == Some(step)))
    });
    let steps = StackPanel::new().spacing(10.0).keyed_children(steps);
    let mut parts = vec![
        KeyedView::new("back", back),
        KeyedView::new("title", texts),
        KeyedView::new("steps", steps),
    ];
    if first.is_none() {
        let end = look.t("Ya está todo. Reinicia el PC y mira si va mejor.");
        let end = strong(end).automation_live_setting(AutomationLiveSetting::Polite);
        parts.push(KeyedView::new("end", end));
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn one(look: &Look, number: usize, step: Advice, text: Option<String>, is_next: bool) -> View {
    const SIZE: f64 = 32.0;
    let is_done = text.is_none();
    let sign: View = if is_done {
        SymbolIcon::new()
            .symbol(Symbol::Accept)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .into()
    } else {
        strong(number.to_string())
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .into()
    };
    let tone = if look.dark { 255 } else { 0 };
    let sign = Border::new()
        .width(SIZE)
        .height(SIZE)
        .corner_radius(SIZE / 2.0)
        .vertical_alignment(VerticalAlignment::Center)
        .background(if is_done {
            Color::argb(70, 60, 190, 130)
        } else {
            Color::argb(22, tone, tone, tone)
        })
        .content(sign);
    let name = look.t(step.name());
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(2)
        .children((
            strong(name.clone()).font_size(15.0),
            quiet(text.unwrap_or_else(|| look.t("Hecho."))),
        ));
    let button = Button::new()
        .style(if is_next { ButtonStyle::Accent } else { ButtonStyle::Default })
        .automation_id(format!("step-{step:?}"))
        .automation_help_text(name)
        .vertical_alignment(VerticalAlignment::Center)
        .on_click(look.does(Message::Step(step)))
        // one that is done can be opened again, but there is nothing to apply twice
        .is_enabled(!is_done || step.spot().is_some())
        .content(look.t(step.button()));
    let drawing: View =
        if look.narrow { Border::new().into() } else { art(step.drawing(), 44.0).into() };
    let end = Border::new().vertical_alignment(VerticalAlignment::Center).content(button);
    let grid = Grid::new().column_spacing(16.0);
    let grid = if look.narrow {
        grid.columns([GridLength::Auto, GridLength::Auto, GridLength::STAR])
            .rows([GridLength::Auto, GridLength::Auto])
            .children((
                sign,
                Border::new().grid_column(1).content(drawing),
                texts,
                end.grid_column(2)
                    .grid_row(1)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .margin(Thickness::new(0.0, 8.0, 0.0, 0.0)),
            ))
    } else {
        grid.columns([GridLength::Auto, GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .children((
                sign,
                Border::new().grid_column(1).content(drawing),
                texts,
                end.grid_column(3),
            ))
    };
    card(grid).corner_radius(12.0).padding(Thickness::new(18.0, 14.0, 18.0, 14.0)).into()
}
