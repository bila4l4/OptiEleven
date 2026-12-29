//! The tab of Optimize with what opens with Windows.

use optieleven_app::hands::Opening;
use optieleven_app::state::{Message, opening_id};
use optieleven_core::check::rules::Place;
use windows_reactor::*;

use super::optimize::{end, problem};
use super::shell::Event;
use super::{Look, card, picture, quiet, strong};

pub fn tab(look: &Look) -> View {
    let Some(all) = look.state.openings() else {
        return StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(12.0)
            .children((
                ProgressRing::new().is_active(true).width(20.0).height(20.0),
                quiet(look.t("Mirando qué se abre con Windows…")),
            ))
            .into();
    };
    let rows = all.iter().map(|one| KeyedView::new(opening_id(one), row(look, one)));
    let mut parts = vec![KeyedView::new("count", count(look, all))];
    parts.extend(rows);
    StackPanel::new()
        .spacing(5.0)
        .children_transitions([ThemeTransition::Entrance])
        .keyed_children(parts)
        .into()
}

fn count(look: &Look, all: &[Opening]) -> View {
    let on = all.iter().filter(|one| look.state.opens(&opening_id(one))).count();
    let text = match on {
        0 => look.t("Nada se abre con Windows"),
        1 => look.t("Se abre 1 programa con Windows"),
        _ => look.state.with("Se abren {0} programas con Windows", &[&on.to_string()]),
    };
    let texts =
        StackPanel::new().spacing(2.0).vertical_alignment(VerticalAlignment::Center).children((
            strong(text).automation_live_setting(AutomationLiveSetting::Polite),
            quiet(look.t("Apaga los que no uses a diario. Los puedes abrir tú cuando quieras.")),
        ));
    let store = Button::new()
        .on_click(look.does(Message::Open(Place::StartupApps)))
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .content(look.t("Apps de la Store"))
        .tooltip(look.t("Las apps de la Store se eligen en la Configuración de Windows."));
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, store)),
    )
    .into()
}

fn row(look: &Look, one: &Opening) -> View {
    let id = opening_id(one);
    let row = look.state.row(&id);
    let opens = look.state.opens(&id);
    let about = match &one.opens.maker {
        _ if one.opens.gone => look.t("Su programa ya no está en el PC"),
        Some(maker) => maker.clone(),
        None => look.t("No dice quién lo hizo"),
    };
    let mut texts = vec![
        KeyedView::new("name", strong(one.opens.title.clone())),
        KeyedView::new("about", quiet(about)),
    ];
    texts.extend(problem(look, row));
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .keyed_children(texts);
    let word = match (row.busy, opens) {
        (true, true) => "Encendiendo…",
        (true, false) => "Apagando…",
        (false, true) => "Se abre",
        (false, false) => "No se abre",
    };
    let wanted = id.clone();
    let switch = ToggleSwitch::new()
        .is_on(opens)
        .on_content("")
        .off_content("")
        .automation_name(one.opens.title.clone())
        .automation_id(id)
        .min_width(0.0)
        // the row says if it is off
        .on_toggled(
            look.context
                .callback(move |on: bool| Event::State(Message::Switch(wanted.clone(), !on))),
        )
        .margin(Thickness::new(0.0, 0.0, -8.0, 0.0))
        .vertical_alignment(VerticalAlignment::Center);
    let end = end(row, look.t(word), Some(KeyedView::new("switch", switch))).grid_column(2);
    let row = card(
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(14.0)
            .children((picture(one.icon.as_ref(), 32.0), texts, end)),
    )
    .min_height(60.0);
    match &one.opens.path {
        Some(path) => row.tooltip(path.to_string_lossy()),
        None => row.into(),
    }
}
