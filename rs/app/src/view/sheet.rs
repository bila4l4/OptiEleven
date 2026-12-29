//! What the PC is made of, in groups, and the button that copies it.

use optieleven_app::sheet::{Group, SheetMessage, groups};
use optieleven_app::state::Message;
use windows_reactor::*;

use super::{Look, card, quiet, strong};

/// From here on there are two columns.
const TWO: f64 = 760.0;

pub fn parts(look: &Look, parts: &mut Vec<KeyedView>) {
    let known = look.state.parts();
    let Some(sheet) = known.sheet() else {
        let ring = ProgressRing::new().is_indeterminate(true).width(20.0).height(20.0);
        let text = quiet(look.t("Leyendo las piezas…"))
            .automation_live_setting(AutomationLiveSetting::Polite)
            .vertical_alignment(VerticalAlignment::Center);
        let line = StackPanel::new().orientation(Orientation::Horizontal).spacing(12.0);
        parts.push(KeyedView::new("reading", line.children((ring, text))));
        return;
    };
    let copy = Button::new()
        .automation_id("copy-parts")
        .on_click(look.does(Message::Sheet(SheetMessage::Copy)))
        .content(look.t(match known.copied() {
            Some(true) => "Copiado",
            Some(false) => "No se pudo",
            None => "Copiar",
        }))
        .tooltip(look.t("Para pegarlo en un foro o en un chat de soporte. No lleva tu nombre."));
    parts.push(KeyedView::new(
        "copy",
        Border::new().horizontal_alignment(HorizontalAlignment::Left).content(copy),
    ));
    let groups = groups(sheet, look.state.words());
    let column = |which: Option<usize>| {
        let mine = groups.iter().enumerate();
        let mine = mine.filter(|(place, _)| which.is_none_or(|which| place % 2 == which));
        let cards = mine.map(|(_, group)| KeyedView::new(group.name, one(look, group)));
        StackPanel::new()
            .spacing(14.0)
            .children_transitions([ThemeTransition::Entrance])
            .keyed_children(cards)
    };
    let all: View = if look.room >= TWO {
        Grid::new()
            .columns([GridLength::STAR, GridLength::STAR])
            .column_spacing(14.0)
            .children((column(Some(0)), column(Some(1)).grid_column(1)))
            .into()
    } else {
        column(None).into()
    };
    parts.push(KeyedView::new("parts", all));
}

fn one(look: &Look, group: &Group) -> View {
    let head = strong(look.t(group.name)).automation_heading_level(AutomationHeadingLevel::Level2);
    let mut lines = vec![KeyedView::new("head", head)];
    // two cards or two disks can have the same name
    lines.extend(group.lines.iter().enumerate().map(|(place, (name, value))| {
        let value = TextBlock::new()
            .text(value.clone())
            .font_size(14.0)
            .text_wrapping(TextWrapping::Wrap)
            .is_text_selection_enabled(true);
        let line = StackPanel::new().spacing(1.0).children((quiet(name.clone()), value));
        KeyedView::new(format!("{place}"), line)
    }));
    card(StackPanel::new().spacing(10.0).keyed_children(lines))
        .padding(Thickness::new(20.0, 14.0, 20.0, 18.0))
        .into()
}
