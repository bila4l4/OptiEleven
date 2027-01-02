//! The page that checks the PC: how it is, its pieces, what was found, and the AI.

use optieleven_app::check::{Check, CheckMessage, Stand, button};
use optieleven_app::pc::{pieces, ring};
use optieleven_app::state::Message;
use optieleven_core::check::rules::{Fix, Level, Point};
use windows_reactor::*;

use super::shell::Event;
use super::{Look, art, ask, big, card, hero, page_head, parts_of, pc, quiet, sheet, strong};

/// From here on, the AI goes beside the points.
const BESIDE: f64 = 800.0;
/// Between two parts of the page.
const SPACE: f64 = 14.0;

pub fn page(look: &Look) -> View {
    let check = look.state.check();
    let mut parts =
        vec![KeyedView::new("title", page_head(look)), KeyedView::new("tabs", parts_of(look))];
    if look.state.parts().is_open() {
        sheet::parts(look, &mut parts);
        return StackPanel::new().spacing(SPACE).keyed_children(parts).into();
    }
    parts.push(KeyedView::new("top", top(look)));
    parts.push(KeyedView::new("pieces", pc::parts(look)));
    let beside = look.room >= BESIDE && check.report().is_some();
    let width = if beside { (look.room * 0.35).clamp(290.0, 370.0).floor() } else { look.room };
    let talk = ask::talk(look, width);
    let room = if beside && talk.is_some() { look.room - width - SPACE } else { look.room };
    let points = check.report().is_some().then(|| KeyedView::new("points", points(look, room)));
    if let (true, Some(talk)) = (beside, talk.clone()) {
        let left = StackPanel::new().keyed_children(points);
        let right = StackPanel::new().grid_column(1).width(width).keyed_children([talk]);
        let both = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(SPACE)
            .children((left, right));
        parts.push(KeyedView::new("both", both));
    } else {
        parts.extend(points);
        parts.extend(talk);
    }
    StackPanel::new().spacing(SPACE).keyed_children(parts).into()
}

fn does(look: &Look, message: CheckMessage) -> Callback<()> {
    look.does(Message::Check(message))
}

// ---------- how the PC is

/// In the order of `State::counts`.
const LEVELS: [Level; 3] = [Level::Risk, Level::Better, Level::Fine];
/// The side of the ring.
const RING: f64 = 92.0;

/// How it is, or what happens now, and the button.
fn top(look: &Look) -> View {
    let check = look.state.check();
    let (head, more) = words(look, check);
    let head = TextBlock::new()
        .text(head)
        .font_family("Segoe UI Variable Display")
        .font_size(if look.narrow { 20.0 } else { 24.0 })
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .automation_live_setting(AutomationLiveSetting::Polite);
    let mut texts = vec![KeyedView::new("head", head)];
    if check.report().is_some_and(|report| !report.points.is_empty()) {
        texts.push(KeyedView::new("counts", counts(look)));
    }
    if let Some(more) = more {
        texts.push(KeyedView::new("more", quiet(more).font_size(14.0)));
    }
    let first = check.report().is_none();
    // it is not disabled while it looks, because the keyboard would lose its place
    let name = match (check.is_looking(), first) {
        (true, _) => "Revisando…",
        (false, true) => "Revisar ahora",
        (false, false) => "Volver a revisar",
    };
    let start = Button::new()
        .automation_id("check-pc")
        .on_click(does(look, CheckMessage::Start))
        .content(look.t(name))
        .vertical_alignment(VerticalAlignment::Center);
    let start = if first { start.style(ButtonStyle::Accent) } else { start };
    let mut inside = vec![KeyedView::new("picture", picture(look))];
    if look.narrow {
        let start = start
            .horizontal_alignment(HorizontalAlignment::Left)
            .margin(Thickness::new(0.0, 8.0, 0.0, 0.0));
        texts.push(KeyedView::new("start", start));
    } else {
        inside.push(KeyedView::new("start", start.grid_column(2)));
    }
    let texts = StackPanel::new()
        .spacing(4.0)
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
    inside.push(KeyedView::new("texts", texts));
    let row = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .column_spacing(20.0)
        .keyed_children(inside);
    hero(look, row).into()
}

/// The ring: how far the check is, and then how many points of each kind there are.
fn picture(look: &Look) -> View {
    let check = look.state.check();
    let side = if look.narrow { 72.0 } else { RING };
    let place = || Grid::new().width(side).height(side).vertical_alignment(VerticalAlignment::Top);
    let middle = |text: String| {
        big(text)
            .font_size((side / 3.1).round())
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
    };
    if check.is_looking() {
        let all = pieces(check.disks());
        let done = all.iter().filter(|part| check.has_looked(**part)).count();
        let tone = if look.dark { 255 } else { 0 };
        let track = Border::new()
            .corner_radius(side / 2.0)
            .border_thickness(side / 9.0)
            .border_brush(Color::argb(28, tone, tone, tone));
        let full = ProgressRing::new()
            .is_indeterminate(false)
            .value((done as f64 * 100.0 / all.len() as f64).round())
            .width(side)
            .height(side)
            .automation_name(look.t("Revisando…"));
        let text = middle(format!("{done}/{}", all.len())).font_size((side / 4.6).round());
        return place().children((track, full, text)).into();
    }
    let counts = look.state.counts();
    if counts == [0; 3] {
        return place()
            .children((
                art("heart_pulse", side * 0.72).horizontal_alignment(HorizontalAlignment::Center),
            ))
            .into();
    }
    let inks = LEVELS.map(|level| {
        let ink = color(level, look.dark);
        format!("#{:02x}{:02x}{:02x}", ink.r, ink.g, ink.b)
    });
    let amounts: Vec<_> = counts.into_iter().zip(inks.iter().map(String::as_str)).collect();
    let svg = ring(&amounts);
    let ring =
        Image::new().source_svg(EncodedImage::new(svg.into_bytes())).width(side).height(side);
    let text: View = match counts[0] + counts[1] {
        0 => FontIcon::new()
            .glyph("\u{E73E}")
            .font_size((side / 3.0).round())
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
        count => middle(count.to_string()).into(),
    };
    place().children((ring, text)).into()
}

/// How many of each kind, with the colour that they have in the ring.
fn counts(look: &Look) -> View {
    let all = LEVELS.into_iter().zip(look.state.counts());
    let all = all.filter(|(_, count)| *count > 0).map(|(level, count)| {
        let dot = Ellipse::new()
            .width(9.0)
            .height(9.0)
            .fill(color(level, look.dark))
            .vertical_alignment(VerticalAlignment::Center);
        let name = quiet(look.t(pc::word(level))).text_wrapping(TextWrapping::NoWrap);
        let count = strong(count.to_string()).font_size(13.0);
        let one = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .children((dot, name, count));
        KeyedView::new(pc::word(level), one)
    });
    let (across, space) = if look.room < 640.0 {
        (Orientation::Vertical, 1.0)
    } else {
        (Orientation::Horizontal, 18.0)
    };
    StackPanel::new()
        .orientation(across)
        .spacing(space)
        .keyed_children(all.collect::<Vec<_>>())
        .into()
}

fn words(look: &Look, check: &Check) -> (String, Option<String>) {
    let state = look.state;
    if check.is_looking() {
        let next = pieces(check.disks()).into_iter().find(|part| !check.has_looked(*part));
        let head = match next {
            Some(part) => state.with("Mirando: {0}", &[&pc::name(look, part)]),
            None => look.t("Uniendo lo que se ha visto…"),
        };
        return (head, Some(look.t("Solo se lee. No cambia nada.")));
    }
    let Some(report) = check.report() else {
        return (
            look.t("Mira qué va mal y qué puede ir mejor"),
            Some(look.t("Solo se lee. No cambia nada.")),
        );
    };
    let [risk, better, _] = state.counts();
    let head = match (risk, better) {
        _ if report.points.is_empty() => look.t("Windows no ha dejado leer nada"),
        (0, 0) => look.t("Tu PC está bien"),
        (0, 1) => look.t("Hay una cosa que mejorar"),
        (0, n) => state.with("Hay {0} cosas que mejorar", &[&n.to_string()]),
        (1, _) => look.t("Hay una cosa en riesgo"),
        (n, _) => state.with("Hay {0} cosas en riesgo", &[&n.to_string()]),
    };
    let unread: Vec<String> = report.unread.iter().map(|part| pc::name(look, *part)).collect();
    let more = (!unread.is_empty())
        .then(|| state.with("No se ha podido leer: {0}.", &[&unread.join(", ")]));
    (head, more)
}

/// The colours of the light, dark enough on a clear card.
fn color(level: Level, dark: bool) -> Color {
    match (level, dark) {
        (_, true) => pc::light(level),
        (Level::Risk, false) => Color::rgb(0xd1, 0x3a, 0x2b),
        (Level::Better, false) => Color::rgb(0xe0, 0xa1, 0x1b),
        (Level::Fine, false) => Color::rgb(0x0b, 0x9a, 0x84),
    }
}

// ---------- what was found

/// The points in groups: first what cannot wait, and at the end what is fine.
fn points(look: &Look, room: f64) -> View {
    let check = look.state.check();
    let picked = check.picked();
    let mut groups = Vec::new();
    if let Some(part) = picked {
        let all = Button::new()
            .style(ButtonStyle::TextLink)
            .automation_id("all-points")
            .on_click(does(look, CheckMessage::Pick(part)))
            .content(look.t("Ver todos"));
        let name = strong(pc::name(look, part))
            .font_size(18.0)
            .vertical_alignment(VerticalAlignment::Center)
            .automation_heading_level(AutomationHeadingLevel::Level2);
        let head = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(10.0)
            .children((name, all));
        groups.push(KeyedView::new("picked", head));
    }
    let shown: Vec<&Point> = check.points();
    let shown = shown.into_iter().filter(|point| picked.is_none_or(|part| point.part == part));
    let shown: Vec<_> = shown.map(|point| (look.state.stand(point), point)).collect();
    for (stand, name) in [
        (Stand::Risk, "Lo primero"),
        (Stand::Better, "Puede ir mejor"),
        (Stand::Fixed, "Arreglado"),
        (Stand::Fine, "Va bien"),
    ] {
        let mine: Vec<_> = shown.iter().filter(|(s, _)| *s == stand).map(|(_, p)| *p).collect();
        if mine.is_empty() {
            continue;
        }
        let head = heading(look, name, mine.len());
        let rows = mine.into_iter().map(|one| {
            let row = point(look, one, stand, room);
            // each one that cannot wait is in its own card
            let row = if stand == Stand::Risk { risky(look, row) } else { row };
            KeyedView::new(one.key.clone(), row)
        });
        let rows: View = if stand == Stand::Risk {
            StackPanel::new().spacing(8.0).keyed_children(rows.collect::<Vec<_>>()).into()
        } else {
            list(rows.collect())
        };
        groups.push(KeyedView::new(name, StackPanel::new().spacing(7.0).children((head, rows))));
    }
    StackPanel::new()
        .spacing(SPACE)
        .children_transitions([ThemeTransition::Entrance])
        .keyed_children(groups)
        .into()
}

fn heading(look: &Look, name: &str, count: usize) -> View {
    let tone = if look.dark { 255 } else { 0 };
    let name = strong(look.t(name))
        .vertical_alignment(VerticalAlignment::Center)
        .automation_heading_level(AutomationHeadingLevel::Level2);
    let count = quiet(count.to_string()).font_size(12.0);
    let count = Border::new()
        .background(Color::argb(if look.dark { 22 } else { 14 }, tone, tone, tone))
        .corner_radius(9.0)
        .padding(Thickness::new(8.0, 0.0, 8.0, 1.0))
        .vertical_alignment(VerticalAlignment::Center)
        .content(count);
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((name, count))
        .into()
}

/// What cannot wait has its own colour behind.
fn risky(look: &Look, row: View) -> View {
    let (back, edge) = if look.dark {
        (Color::rgb(0x43, 0x2b, 0x29), Color::argb(0x50, 0xff, 0x6b, 0x61))
    } else {
        (Color::rgb(0xfd, 0xf1, 0xef), Color::argb(0x40, 0xc4, 0x2b, 0x1c))
    };
    card(row).background(back).border_brush(edge).padding(Thickness::uniform(3.0)).into()
}

/// Rows in one card, with a line between them that starts where the texts do.
fn list(rows: Vec<KeyedView>) -> View {
    let mut all = Vec::new();
    for row in rows {
        if !all.is_empty() {
            let line = Border::new()
                .height(1.0)
                .margin(Thickness::new(SIDE + pc::SIGNED + GAP, 0.0, 12.0, 0.0))
                .background(ThemeBrush::CardStroke);
            all.push(KeyedView::new(format!("line-{}", all.len()), line));
        }
        all.push(row);
    }
    card(StackPanel::new().keyed_children(all)).padding(Thickness::uniform(3.0)).into()
}

/// Before the drawing of a row, and after it.
const SIDE: f64 = 9.0;
const GAP: f64 = 10.0;
/// What an `Expander` leaves around its head and what is inside. It cannot be changed from here.
const OWN: f64 = 16.0;

fn text(text: String) -> TextBlock {
    TextBlock::new().text(text).font_size(14.0).text_wrapping(TextWrapping::Wrap)
}

/// What it is, what it means, and its button. Only the steps are inside: they are long.
fn point(look: &Look, point: &Point, stand: Stand, room: f64) -> View {
    let state = look.state;
    let level = match stand {
        Stand::Risk => Level::Risk,
        Stand::Better => Level::Better,
        Stand::Fixed | Stand::Fine => Level::Fine,
    };
    let name = point.title.of(state.words());
    let said: Vec<String> = point.text.iter().map(|part| part.of(state.words())).collect();
    let mut texts = vec![KeyedView::new("name", strong(name.clone()))];
    // once it is fixed, what was said of it is not true any more
    let is_fixed = stand == Stand::Fixed;
    if !is_fixed {
        texts.push(KeyedView::new("text", quiet(said.join(" "))));
    }
    if let Some(why) = state.check().why(&point.key).filter(|_| !is_fixed) {
        let who = art("magic_wand", 15.0)
            .vertical_alignment(VerticalAlignment::Top)
            .margin(Thickness::new(0.0, 2.0, 0.0, 0.0));
        let why = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR])
            .column_spacing(6.0)
            .margin(Thickness::new(0.0, 3.0, 0.0, 0.0))
            .children((who, quiet(why.to_string()).grid_column(1)));
        texts.push(KeyedView::new("why", why));
    }
    let row = state.fix_row(&point.key);
    if let Some(problem) = row.and_then(|row| row.problem.as_ref()) {
        let problem = strong(look.t(problem));
        let problem = problem.automation_live_setting(AutomationLiveSetting::Assertive);
        texts.push(KeyedView::new("problem", problem));
    }
    let fix = point.fix.as_ref().and_then(button).filter(|_| !is_fixed);
    let fix = fix.map(|word| {
        let busy = row.is_some_and(|row| row.busy);
        let style = if level == Level::Risk { ButtonStyle::Accent } else { ButtonStyle::Default };
        let fix = Button::new()
            .style(style)
            .automation_id(format!("fix-{}", point.key))
            // on a list of them, a button alone does not say of what it is
            .automation_help_text(name.clone())
            .is_enabled(!busy)
            .on_click(does(look, CheckMessage::Fix(point.key.clone())))
            .content(look.t(word));
        let mut all = vec![KeyedView::new("fix", fix)];
        if busy {
            let ring = ProgressRing::new().is_active(true).width(20.0).height(20.0);
            all.push(KeyedView::new("busy", ring));
        }
        StackPanel::new().orientation(Orientation::Horizontal).spacing(12.0).keyed_children(all)
    });
    let icon = pc::signed(pc::drawing(look, point.part), Some(pc::sign(level)));
    let icon = Border::new().vertical_alignment(VerticalAlignment::Top).content(icon);
    let texts = StackPanel::new()
        .grid_column(1)
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
    let mut inside = vec![KeyedView::new("icon", icon), KeyedView::new("texts", texts)];
    // where there is little room, the button goes under the texts
    let under = room < 500.0;
    if let Some(fix) = fix {
        let fix = if under {
            fix.grid_column(1).grid_row(1).margin(Thickness::new(0.0, 8.0, 0.0, 2.0))
        } else {
            fix.grid_column(2).vertical_alignment(VerticalAlignment::Center)
        };
        inside.push(KeyedView::new("fix", fix));
    }
    let grid = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .rows([GridLength::Auto, GridLength::Auto])
        .column_spacing(GAP)
        .keyed_children(inside);
    let Some(Fix::Steps(steps)) = &point.fix else {
        return Border::new()
            .min_height(56.0)
            .padding(Thickness::new(SIDE, 9.0, 12.0, 9.0))
            .content(grid)
            .into();
    };
    let word = look.t(pc::word(level));
    let steps = steps.iter().enumerate().map(|(i, step)| {
        KeyedView::new(i.to_string(), one_step(look, i + 1, step.of(state.words())))
    });
    let steps = StackPanel::new().spacing(8.0).keyed_children(steps.collect::<Vec<_>>());
    opens(look, point, format!("{name}. {word}"), grid, steps)
}

fn one_step(look: &Look, number: usize, what: String) -> View {
    let tone = if look.dark { 255 } else { 0 };
    let number = strong(number.to_string())
        .font_size(12.0)
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center);
    let number = Border::new()
        .width(22.0)
        .height(22.0)
        .corner_radius(11.0)
        .border_thickness(1.0)
        .border_brush(Color::argb(40, tone, tone, tone))
        .background(Color::argb(12, tone, tone, tone))
        .vertical_alignment(VerticalAlignment::Top)
        .content(number);
    Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(10.0)
        .children((number, text(what).grid_column(1)))
        .into()
}

/// A row with something inside. The card that it is in is the one that has the edges.
fn opens(look: &Look, point: &Point, name: String, head: Grid, inside: StackPanel) -> View {
    let is_open = look.state.check().opened().is_some_and(|open| open.key == point.key);
    let key = point.key.clone();
    let clear = Color::argb(0, 0, 0, 0);
    let none = Thickness::uniform(0.0);
    let bare = [
        "ExpanderHeaderBackground",
        "ExpanderContentBackground",
        "ExpanderHeaderBorderBrush",
        "ExpanderContentBorderBrush",
    ];
    let bare = bare.into_iter().fold(ResourceOverrides::new(), |all, name| all.set(name, clear));
    let bare = bare
        .set("ExpanderHeaderBorderThickness", none)
        .set("ExpanderContentDownBorderThickness", none);
    Expander::new()
        .resource_overrides(bare)
        .is_expanded(is_open)
        .on_is_expanded_changed(look.context.callback(move |open: bool| {
            if open == is_open {
                return Event::Nothing;
            }
            Event::State(Message::Check(CheckMessage::Open(key.clone(), open)))
        }))
        .automation_name(name)
        .header(head.margin(Thickness::new(SIDE - OWN, 9.0, 0.0, 9.0)))
        // as far as the texts, and not far from them
        .content(inside.margin(Thickness::new(SIDE - OWN + pc::SIGNED + GAP, -OWN, 0.0, -4.0)))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .into()
}
