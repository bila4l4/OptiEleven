//! History: what was changed, day by day.

use optieleven_app::art::of_tweak;
use optieleven_app::state::{Day, Line, Message, Page};
use optieleven_app::this_pc::long_date;
use windows_reactor::*;

use super::{Look, beside, card, page_head, quiet, strong, technical};

pub fn page(look: &Look) -> View {
    let days = look.state.history();
    let mut parts = vec![KeyedView::new("title", page_head(look, Page::History))];
    if days.is_empty() {
        let text = look.t("Aquí verás cada cambio, y podrás deshacerlo.");
        parts.push(KeyedView::new("none", quiet(text)));
    }
    for day in &days {
        parts.push(KeyedView::new(day.date.clone(), one_day(look, day)));
    }
    StackPanel::new().spacing(18.0).keyed_children(parts).into()
}

fn one_day(look: &Look, day: &Day) -> View {
    let date = long_date(&day.date, look.state.words().language());
    let heading = strong(date).automation_heading_level(AutomationHeadingLevel::Level2);
    let lines = day.entries.iter().enumerate();
    let lines = lines.map(|(i, line)| KeyedView::new(day.entries.len() - i, one(look, line)));
    StackPanel::new()
        .spacing(6.0)
        .children((heading, StackPanel::new().spacing(5.0).keyed_children(lines)))
        .into()
}

/// The drawing of its setting, or else the one of the page where it is done.
fn of_line(line: &Line) -> &'static str {
    match (of_tweak(&line.id), line.action) {
        ("settings", "Instalado" | "Actualizado" | "Desinstalado" | "Restos borrados") => "apps",
        ("settings", "Empezada" | "Terminada") => "video_game",
        ("settings", "Cambiado") => "globe",
        ("settings", "Aplicado" | "Deshecho") => "gauge",
        ("settings", _) => "wrench",
        (own, _) => own,
    }
}

fn one(look: &Look, line: &Line) -> View {
    let what = if line.ok { line.action } else { "No se pudo" };
    let mut text = format!("{} · {}", line.time, look.t(what));
    if let Some(error) = &line.error {
        text += &format!(" · {error}");
    }
    let mut texts = vec![
        KeyedView::new("name", strong(line.name.clone())),
        KeyedView::new("text", quiet(text)),
    ];
    texts.extend(technical(&line.changes));
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
    let texts = beside(look, of_line(line), texts);
    let end: View = if line.can_undo {
        Button::new()
            .on_click(look.does(Message::UndoEntry(line.id.clone())))
            .automation_help_text(line.name.clone())
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(1)
            .content(look.t("Deshacer"))
            .into()
    } else {
        Border::new().into()
    };
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, end)),
    )
    .into()
}
