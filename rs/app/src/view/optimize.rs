//! Optimize: the tabs, how many recommended ones are left, and a row for each setting.

use optieleven_app::art::of_tweak;
use optieleven_app::state::{Message, Page, Row, Tab};
use optieleven_core::catalog::Tweak;
use windows_reactor::*;

use super::shell::Event;
use super::{Look, card, page_head, quiet, startup, strong, technical, tile};

pub fn page(look: &Look) -> View {
    let state = look.state;
    let mut parts = vec![KeyedView::new("title", page_head(look, Page::Optimize))];
    if state.is_one_result() {
        let all = Button::new()
            .on_click(look.does(Message::Pick(state.tab())))
            .content(look.t("Ver todos los ajustes"));
        parts.push(KeyedView::new("all", all.horizontal_alignment(HorizontalAlignment::Left)));
    } else {
        parts.push(KeyedView::new("tabs", tabs(look)));
        if state.tab() == Tab::Recommended {
            parts.push(KeyedView::new("recommended", recommended(look)));
        }
    }
    if state.tab() == Tab::Startup && !state.is_one_result() {
        parts.push(KeyedView::new("startup", startup::tab(look)));
        return StackPanel::new().spacing(14.0).keyed_children(parts).into();
    }
    parts.push(KeyedView::new(format!("{:?}", state.tab()), grid(look, &state.rows())));
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

/// Two cards side by side when there is room for their texts.
fn grid(look: &Look, all: &[&Tweak]) -> View {
    let across = if look.room >= 820.0 && all.len() > 1 { 2 } else { 1 };
    let cards = all.iter().enumerate().map(|(index, t)| {
        let place = Border::new()
            .grid_column((index % across) as i32)
            .grid_row((index / across) as i32)
            .content(row(look, t));
        KeyedView::new(t.id.clone(), place)
    });
    // another key for another tab: the cards come in together instead of moving
    Grid::new()
        .columns(vec![GridLength::STAR; across])
        .rows(vec![GridLength::Auto; all.len().div_ceil(across).max(1)])
        .column_spacing(10.0)
        .row_spacing(10.0)
        .children_transitions([ThemeTransition::Entrance])
        .keyed_children(cards)
        .into()
}

fn tabs(look: &Look) -> View {
    // the five of them do not fit in a narrow window with their whole names
    let name = |tab: Tab| match tab {
        Tab::Games if look.narrow => "Juegos",
        Tab::Privacy if look.narrow => "Privacidad",
        Tab::Startup if look.narrow => "Arranque",
        tab => tab.name(),
    };
    let names = Tab::ALL.map(|tab| (tab, look.t(name(tab))));
    let items = names.clone().map(|(tab, name)| {
        let item = SelectorBarItem::new().text(name).is_selected(tab == look.state.tab());
        KeyedView::new(format!("{tab:?}"), item)
    });
    let picked = look.context.callback(move |text: Option<std::rc::Rc<str>>| {
        let tab = names.iter().find(|(_, name)| text.as_deref() == Some(name.as_str()));
        tab.map_or(Event::Nothing, |(tab, _)| Event::State(Message::Pick(*tab)))
    });
    let bar = SelectorBar::new().keyed_items(items).on_selected_text_changed(picked);
    super::slides(bar)
}

fn recommended(look: &Look) -> View {
    let left = look.state.recommended_left();
    let working = look.state.steps().is_some();
    let (text, more) = match left {
        _ if working => {
            (look.t("Aplicando los cambios"), look.t("Puedes seguir usando la ventana."))
        }
        0 => (
            look.t("Todo lo recomendado está aplicado"),
            look.t("Si Windows cambia algo, lo verás aquí."),
        ),
        1 => (look.t("Falta 1 ajuste recomendado"), look.t("Es seguro y se puede deshacer.")),
        _ => (
            look.state.with("Faltan {0} ajustes recomendados", &[&left.to_string()]),
            look.t("Son seguros y se pueden deshacer uno a uno."),
        ),
    };
    let texts = StackPanel::new()
        .spacing(2.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .children((strong(text).font_size(16.0), quiet(more)));
    let button: View = if left == 0 || working {
        TextBlock::new().into()
    } else {
        Button::new()
            .style(ButtonStyle::Accent)
            .on_click(look.does(Message::ApplyAll))
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(2)
            .content(look.t("Aplicar todo"))
            .into()
    };
    card(
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(18.0)
            .children((done(look, left), texts, button)),
    )
    .corner_radius(12.0)
    .padding(Thickness::new(20.0, 16.0, 20.0, 16.0))
    .into()
}

/// How many of the recommended ones are applied.
fn done(look: &Look, left: usize) -> View {
    const SIZE: f64 = 64.0;
    let all = look.state.rows().len();
    let done = all.saturating_sub(left);
    let tone = if look.dark { 255 } else { 0 };
    let track = Border::new()
        .width(SIZE)
        .height(SIZE)
        .corner_radius(SIZE / 2.0)
        .border_thickness(SIZE / 8.0)
        .border_brush(Color::argb(28, tone, tone, tone));
    let words = look.state.with("{0} de {1} hechos", &[&done.to_string(), &all.to_string()]);
    let full = ProgressRing::new()
        .is_indeterminate(false)
        .value((100.0 * done as f64 / all.max(1) as f64).round())
        .width(SIZE)
        .height(SIZE)
        .automation_name(words);
    let number = strong(done.to_string())
        .font_size(20.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center);
    Grid::new().width(SIZE).height(SIZE).children((track, full, number)).into()
}

fn row(look: &Look, t: &Tweak) -> View {
    let row = look.state.row(&t.id);
    let words = look.state.words();
    let name = words.of(&t.name);

    let mut texts = vec![
        KeyedView::new("name", strong(name.clone())),
        KeyedView::new("summary", quiet(words.of(&t.summary))),
    ];
    texts.extend(technical(&look.state.technical(t)));
    texts.extend(problem(look, row));
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .keyed_children(texts);

    let end =
        if t.reversible { switch(look, &t.id, name, row) } else { button(look, t, name, row) };
    let end = end.grid_column(2);

    let first = tile(look, of_tweak(&t.id), if look.narrow { 40.0 } else { 56.0 });
    let grid = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .column_spacing(14.0)
        .children((first, texts, end));
    let row = card(grid)
        .corner_radius(10.0)
        .padding(Thickness::uniform(14.0))
        // the two of a line are as high as the highest
        .vertical_alignment(VerticalAlignment::Stretch);
    match &t.details {
        Some(details) => row.tooltip(words.of(details)),
        None => row.into(),
    }
}

/// Why the last try failed.
pub fn problem(look: &Look, row: &Row) -> Option<KeyedView> {
    let text = look.state.with("No se pudo: {0}", &[row.problem.as_ref()?]);
    let line = TextBlock::new()
        .text(text)
        .font_size(13.0)
        .foreground(ThemeBrush::SystemCritical)
        .text_wrapping(TextWrapping::Wrap)
        .automation_live_setting(AutomationLiveSetting::Polite);
    Some(KeyedView::new("problem", line))
}

/// The switch of a setting, with the word that says how it is.
pub fn switch(look: &Look, id: &str, name: String, row: &Row) -> StackPanel {
    let shown = row.wanted.or(row.on);
    let word = match (row.busy, shown) {
        (true, Some(false)) => "Deshaciendo…",
        (true, _) => "Aplicando…",
        (false, Some(true)) => "Activado",
        (false, Some(false)) => "Desactivado",
        (false, None) => "No se sabe",
    };
    let wanted = id.to_string();
    let switch = ToggleSwitch::new()
        .is_on(shown == Some(true))
        .on_content("")
        .off_content("")
        .automation_name(name)
        .automation_id(id)
        .min_width(0.0)
        .on_toggled(
            look.context.callback(move |on| Event::State(Message::Switch(wanted.clone(), on))),
        )
        // the control keeps room for the words that it does not have
        .margin(Thickness::new(0.0, 0.0, -8.0, 0.0))
        .vertical_alignment(VerticalAlignment::Center);
    end(row, look.t(word), Some(KeyedView::new("switch", switch)))
}

/// What has no way back is not a switch.
fn button(look: &Look, t: &Tweak, name: String, row: &Row) -> StackPanel {
    if row.busy || row.on == Some(true) {
        return end(row, look.t(if row.busy { "Aplicando…" } else { "Quitado" }), None);
    }
    let button = Button::new()
        .on_click(look.does(Message::Switch(t.id.clone(), true)))
        .automation_help_text(name)
        .automation_id(t.id.clone())
        .content(look.t("Quitar…"));
    end(row, String::new(), Some(KeyedView::new("button", button)))
}

/// The ring while it works, the word and the control.
pub fn end(row: &Row, word: String, control: Option<KeyedView>) -> StackPanel {
    let mut parts = Vec::new();
    if row.busy {
        let ring = ProgressRing::new().is_active(true).width(18.0).height(18.0);
        parts.push(KeyedView::new("ring", ring.vertical_alignment(VerticalAlignment::Center)));
    }
    if !word.is_empty() {
        let word = TextBlock::new().text(word).font_size(13.0).opacity(0.78);
        parts.push(KeyedView::new("word", word.vertical_alignment(VerticalAlignment::Center)));
    }
    parts.extend(control);
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(10.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(parts)
}
