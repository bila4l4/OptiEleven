//! The page that deletes what is not needed: how much there is, a bar with what takes it, and a line for each thing.

use optieleven_app::clean::{Amount, Clean, CleanMessage, Item, words};
use optieleven_app::palette::color;
use optieleven_app::space::{CleanTab, SpaceMessage};
use optieleven_app::state::{Message, Page};
use optieleven_core::clean::Junk;
use optieleven_core::size::size;
use windows_reactor::*;

use super::shell::Event;
use super::{Look, big, card, quiet, space, strong, title};

pub fn page(look: &Look) -> View {
    let tab = look.state.space().tab();
    let mut parts = vec![
        KeyedView::new("title", title(look.t(Page::Clean.name()))),
        KeyedView::new("tabs", tabs(look, tab)),
    ];
    match tab {
        CleanTab::Junk => {
            let clean = look.state.clean();
            let items = clean.items().iter();
            let items = items.map(|item| KeyedView::new(item.junk.id(), one(look, item)));
            let items = StackPanel::new()
                .spacing(5.0)
                .children_transitions([ThemeTransition::Entrance])
                .keyed_children(items);
            parts.push(KeyedView::new("amount", amount(look, clean)));
            parts.push(KeyedView::new("items", items));
        }
        _ => parts.extend(space::parts(look, tab)),
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn tabs(look: &Look, now: CleanTab) -> View {
    let names = CleanTab::ALL.map(|tab| (tab, look.t(tab.name())));
    let items = names.clone().map(|(tab, name)| {
        let item = SelectorBarItem::new().text(name).is_selected(tab == now);
        KeyedView::new(format!("{tab:?}"), item)
    });
    let picked = look.context.callback(move |text: Option<std::rc::Rc<str>>| {
        let tab = names.iter().find(|(_, name)| text.as_deref() == Some(name.as_str()));
        match tab {
            Some((tab, _)) if *tab != now => Event::State(Message::Space(SpaceMessage::Tab(*tab))),
            _ => Event::Nothing,
        }
    });
    let bar = SelectorBar::new().keyed_items(items).on_selected_text_changed(picked);
    bar.margin(Thickness::new(-12.0, -6.0, 0.0, 0.0)).into()
}

pub fn written(look: &Look, bytes: u64) -> String {
    size(bytes, look.state.words().language())
}

/// What the page is for, in one number.
fn amount(look: &Look, clean: &Clean) -> View {
    let (number, text) = if clean.is_working() {
        (clean.freed(), look.t("liberados"))
    } else if clean.has_ended() && clean.freed() > 0 {
        (clean.freed(), look.t("Liberados. Listo."))
    } else if clean.has_ended() && !clean.has_problems() {
        (0, look.t("Ya estaba limpio."))
    } else if clean.is_measuring() {
        (clean.total(), look.t("Mirando cuánto se puede liberar…"))
    } else if clean.is_more() {
        (clean.total(), look.t("se pueden liberar, y algo más que solo se ve al limpiar"))
    } else {
        (clean.total(), look.t("se pueden liberar"))
    };
    let texts = StackPanel::new().spacing(0.0).children((
        big(written(look, number)),
        quiet(text).automation_live_setting(AutomationLiveSetting::Polite),
    ));
    let end: View = if clean.is_working() {
        ProgressRing::new()
            .is_active(true)
            .width(28.0)
            .height(28.0)
            .automation_name(look.t("Limpiando…"))
            .grid_column(1)
            .vertical_alignment(VerticalAlignment::Center)
            .into()
    } else {
        Button::new()
            .style(ButtonStyle::Accent)
            .automation_id("clean")
            .is_enabled(clean.can_start())
            .on_click(look.does(Message::Clean(CleanMessage::Start)))
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(1)
            .content(look.t("Limpiar"))
            .into()
    };
    let head = Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(16.0)
        .children((texts, end));
    card(StackPanel::new().spacing(14.0).children((head, bar(look, clean))))
        .padding(Thickness::new(20.0, 14.0, 20.0, 18.0))
        .into()
}

fn tone(junk: Junk) -> Color {
    let place = Junk::ALL.iter().position(|one| *one == junk).unwrap_or(0);
    let (r, g, b) = color(place);
    Color::rgb(r, g, b)
}

/// Each piece is as wide as what it takes. The ones that are not chosen are not there.
fn bar(look: &Look, clean: &Clean) -> View {
    let total = clean.total().max(1) as f64;
    let pieces: Vec<_> = clean
        .items()
        .iter()
        .filter(|item| item.picked)
        .filter_map(|item| match item.amount {
            Amount::Bytes(bytes) if bytes > 0 => Some((item.junk, bytes)),
            _ => None,
        })
        .collect();
    let columns =
        pieces.iter().map(|(_, bytes)| GridLength::Star((*bytes as f64 / total).max(0.004)));
    let columns: Vec<_> = columns.collect();
    let views = pieces.iter().enumerate().map(|(index, (junk, bytes))| {
        let piece = Border::new()
            .background(tone(*junk))
            .grid_column(index as i32)
            .tooltip(format!("{}: {}", look.t(words(*junk)[0]), written(look, *bytes)));
        KeyedView::new(junk.id(), piece)
    });
    let pieces = Grid::new().column_spacing(2.0).columns(columns).keyed_children(views);
    Border::new()
        .height(10.0)
        .corner_radius(5.0)
        .background(ThemeBrush::CardStroke)
        .content(pieces)
        .into()
}

fn one(look: &Look, item: &Item) -> View {
    let junk = item.junk;
    let [name, about] = words(junk).map(|text| look.t(text));
    let mut texts =
        vec![KeyedView::new("name", strong(name.clone())), KeyedView::new("about", quiet(about))];
    if let Some(problem) = &item.problem {
        let line = TextBlock::new()
            .text(look.state.with("No se pudo: {0}", &[problem]))
            .font_size(13.0)
            .foreground(ThemeBrush::SystemCritical)
            .text_wrapping(TextWrapping::Wrap)
            .automation_live_setting(AutomationLiveSetting::Polite);
        texts.push(KeyedView::new("problem", line));
    }
    let texts = StackPanel::new()
        .spacing(1.0)
        .margin(Thickness::new(6.0, 0.0, 0.0, 0.0))
        .keyed_children(texts);
    let check = CheckBox::new()
        .is_checked(item.picked)
        .automation_name(name)
        .automation_id(junk.id())
        .is_enabled(!look.state.clean().is_working())
        .on_is_checked_changed(look.context.callback(move |on: Option<bool>| {
            Event::State(Message::Clean(CleanMessage::Pick(junk, on == Some(true))))
        }))
        .content(texts);
    let amount = match item.amount {
        _ if item.busy => look.t("Limpiando…"),
        Amount::Measuring => "…".into(),
        Amount::Hidden => look.t("Se ve al limpiar"),
        Amount::Bytes(0) => look.t("Nada"),
        Amount::Bytes(bytes) => written(look, bytes),
    };
    let dot = Border::new()
        .width(10.0)
        .height(10.0)
        .corner_radius(5.0)
        .background(tone(junk))
        .opacity(if item.picked { 1.0 } else { 0.25 })
        .vertical_alignment(VerticalAlignment::Center);
    let end = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(10.0)
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .children((TextBlock::new().text(amount).font_size(13.0), dot));
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((check, end)),
    )
    .into()
}
