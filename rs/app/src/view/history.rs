//! History: what was changed, day by day.

use optieleven_app::art::of_tweak;
use optieleven_app::state::{Day, Line, Message};
use optieleven_app::this_pc::long_date;
use windows_reactor::*;

use super::{DRAWING, Look, beside, page_head, quiet, slot, strong, technical, together};

pub fn page(look: &Look) -> View {
    let days = look.state.history();
    let mut parts = vec![KeyedView::new("title", page_head(look))];
    if days.is_empty() {
        let text = look.t("Aquí verás cada cambio, y podrás deshacerlo.");
        parts.push(KeyedView::new("none", quiet(text)));
    }
    if !days.is_empty() {
        let copy = Button::new()
            .automation_id("copy-history")
            .on_click(look.does(Message::CopyHistory))
            .horizontal_alignment(HorizontalAlignment::Left)
            .content(look.t(match look.state.copied() {
                Some(true) => "Copiado",
                Some(false) => "No se pudo",
                None => "Copiar",
            }))
            .tooltip(
                look.t("Para pegarlo al pedir ayuda. Tapa el nombre de tu carpeta de usuario."),
            );
        parts.push(KeyedView::new("copy", copy));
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
    StackPanel::new().spacing(6.0).children((heading, together(lines))).into()
}

/// The drawing of its setting, or else the one of the page where it is done.
fn of_line(line: &Line) -> &'static str {
    match (of_tweak(&line.id), line.action) {
        ("gear", "Instalado" | "Actualizado" | "Desinstalado" | "Restos borrados") => "package",
        ("gear", "Empezada" | "Terminada") => "video_game",
        ("gear", "Cambiado") => "globe",
        ("gear", "Enviado") => "chat",
        ("gear", "Aplicado" | "Deshecho") => "rocket",
        ("gear", _) => "hammer",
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
    let texts = beside(of_line(line), DRAWING, texts);
    let end: View = if line.can_undo {
        Button::new()
            .on_click(look.does(Message::UndoEntry(line.id.clone())))
            .automation_help_text(line.name.clone())
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(1)
            .content(look.t("Deshacer"))
            .into()
    } else if let Some(sent) = &line.sent {
        Button::new()
            .on_click(look.does(Message::SeeSent(sent.clone())))
            .automation_help_text(line.name.clone())
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(1)
            .content(look.t("Ver detalles"))
            .into()
    } else {
        Border::new().into()
    };
    slot(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, end)),
    )
    .into()
}
