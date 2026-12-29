//! The page that repairs: what goes wrong and its button, how the connection is, and what failed in the last days.

use optieleven_app::pc::Light;
use optieleven_app::repair::{
    BEATS, Lag, MOMENTS, RepairMessage, RepairTab, Repairs, State, Testing, busy, result, says,
    words,
};
use optieleven_app::speed::{Phase, Speed};
use optieleven_app::spots::dns_words;
use optieleven_app::state::{Message, Page};
use optieleven_core::check::rules;
use optieleven_core::network::dns::Dns;
use optieleven_core::network::lag::{Stretch, Verdict};
use optieleven_core::repair::battery::Battery;
use optieleven_core::repair::crashes::{Crash, DAYS, Kind, Level, Report};
use optieleven_core::repair::{Ending, Repair};
use windows_reactor::*;

use super::pc::color;
use super::programs::{bad, head, ring, waiting};
use super::{Look, big, card, quiet, strong, tabs, title};

pub fn page(look: &Look) -> View {
    let repairs = look.state.repairs();
    let tab = repairs.tab();
    let pick = |tab| Message::Repair(RepairMessage::Tab(tab));
    let mut parts = vec![
        KeyedView::new("title", title(look.t(Page::Repair.name()))),
        KeyedView::new("tabs", tabs(look, &RepairTab::ALL, RepairTab::name, tab, pick)),
    ];
    match tab {
        RepairTab::Fix => fix(look, repairs, &mut parts),
        RepairTab::Net => net(look, repairs, &mut parts),
        RepairTab::Crashes => crashes(look, repairs, &mut parts),
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn does(look: &Look, message: RepairMessage) -> Callback<()> {
    look.does(Message::Repair(message))
}

fn list(rows: Vec<KeyedView>) -> View {
    StackPanel::new()
        .spacing(5.0)
        .children_transitions([ThemeTransition::Entrance])
        .keyed_children(rows)
        .into()
}

fn light(level: rules::Level) -> Color {
    color(Light::Is(level))
}

// ---------- to fix

const FIXES: [Repair; 7] = [
    Repair::Files,
    Repair::Network,
    Repair::Updates,
    Repair::Disk,
    Repair::Store,
    Repair::Icons,
    Repair::Components,
];

fn sign(repair: Repair) -> &'static str {
    match repair {
        Repair::Files => "\u{E90F}",
        Repair::Network => "\u{EB5E}",
        Repair::Updates => "\u{E895}",
        Repair::Disk => "\u{EDA2}",
        Repair::Components => "\u{E7B8}",
        Repair::Names => "\u{E774}",
        Repair::Store => "\u{E719}",
        Repair::Icons => "\u{E8B9}",
    }
}

fn fix(look: &Look, repairs: &Repairs, parts: &mut Vec<KeyedView>) {
    let intro =
        quiet(look.t("Busca lo que te pasa. Lo arregla Windows con sus propias herramientas."));
    parts.push(KeyedView::new("intro", intro));
    let rows = FIXES.map(|one| KeyedView::new(one.id(), repair(look, repairs, one)));
    parts.push(KeyedView::new("fixes", list(rows.into())));
    if let Some(one) = repairs.battery() {
        parts.push(KeyedView::new("battery", battery(look, one)));
    }
}

fn repair(look: &Look, repairs: &Repairs, one: Repair) -> View {
    let [what, about] = words(one).map(|text| look.t(text));
    let state = repairs.state(one);
    let mut texts =
        vec![KeyedView::new("what", strong(what.clone())), KeyedView::new("about", quiet(about))];
    match state {
        State::Idle => {}
        State::Doing(going) => {
            let text = match going {
                Some(going) if going.steps > 1 => look.state.with(
                    "Paso {0} de {1}: {2} %",
                    &[
                        &going.step.to_string(),
                        &going.steps.to_string(),
                        &going.percent.to_string(),
                    ],
                ),
                Some(going) if going.percent > 0 => format!("{} %", going.percent),
                _ => look.t("Trabajando…"),
            };
            let percent = going.map_or(0, |going| going.percent);
            let bar = ProgressBar::new()
                .maximum(100.0)
                .value(f64::from(percent))
                .is_indeterminate(percent == 0)
                .automation_name(what.clone());
            let more = match one {
                Repair::Files | Repair::Components => {
                    " · ".to_string() + &look.t("Puedes seguir usando el PC.")
                }
                _ => String::new(),
            };
            let line = StackPanel::new()
                .spacing(6.0)
                .margin(Thickness::new(0.0, 8.0, 0.0, 2.0))
                .children((bar, quiet(text + &more)));
            texts.push(KeyedView::new("going", line));
        }
        State::Ended(Ok(ending)) => {
            texts.push(KeyedView::new("ended", ended(look, result(one, *ending), *ending)));
        }
        State::Ended(Err(why)) => texts.push(KeyedView::new("ended", bad(why.clone()))),
    }
    let button = Button::new()
        .automation_id(one.id())
        .automation_name(format!("{}: {what}", look.t("Arreglar")))
        .is_enabled(!matches!(state, State::Doing(_)))
        .on_click(does(look, RepairMessage::Run(one)))
        .content(look.t(if matches!(state, State::Ended(_)) { "Repetir" } else { "Arreglar" }));
    row(look, sign(one), StackPanel::new().spacing(1.0).keyed_children(texts), button)
}

/// A picture, what it is, and what can be done.
fn row(look: &Look, glyph: &str, texts: impl Into<View>, end: impl Into<View>) -> View {
    let icon = FontIcon::new()
        .glyph(glyph)
        .font_size(20.0)
        .opacity(0.8)
        .vertical_alignment(VerticalAlignment::Center);
    let texts =
        Border::new().grid_column(1).vertical_alignment(VerticalAlignment::Center).content(texts);
    let end = Border::new().vertical_alignment(VerticalAlignment::Center).content(end);
    let first = GridLength::Pixel(28.0);
    let grid = Grid::new().column_spacing(12.0);
    let grid: View = if look.narrow {
        let end = end
            .grid_column(1)
            .grid_row(1)
            .horizontal_alignment(HorizontalAlignment::Left)
            .margin(Thickness::new(0.0, 8.0, 0.0, 0.0));
        grid.columns([first, GridLength::STAR])
            .rows([GridLength::Auto, GridLength::Auto])
            .children((icon, texts, end))
            .into()
    } else {
        grid.columns([first, GridLength::STAR, GridLength::Auto])
            .children((icon, texts, end.grid_column(2)))
            .into()
    };
    card(grid).into()
}

fn ended(look: &Look, text: &str, ending: Ending) -> View {
    let is_good = ending != Ending::Stays;
    let icon = FontIcon::new()
        .glyph(if is_good { "\u{E73E}" } else { "\u{E7BA}" })
        .font_size(13.0)
        .vertical_alignment(VerticalAlignment::Center);
    let text = strong(look.t(text))
        .font_size(13.0)
        .automation_live_setting(AutomationLiveSetting::Polite)
        .grid_column(1);
    Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(8.0)
        .margin(Thickness::new(0.0, 5.0, 0.0, 0.0))
        .children((icon, text))
        .into()
}

fn battery(look: &Look, one: &Battery) -> View {
    let left = one.left();
    let says = match left {
        80.. => "La batería está bien.",
        60..80 => "La batería aguanta menos que de nueva. Es normal con los años.",
        _ => "La batería está gastada. Una nueva te devolvería horas de uso.",
    };
    let hours = |power: u64| number(look, power as f64 / 1000.0, 1);
    let mut more = look.state.with(
        "Guarda {0} de los {1} Wh que tenía de nueva.",
        &[&hours(one.full), &hours(one.design)],
    );
    if let Some(cycles) = one.cycles.filter(|cycles| *cycles > 0) {
        more += " ";
        more += &look.state.with("Cargas completas: {0}.", &[&cycles.to_string()]);
    }
    let texts = StackPanel::new().spacing(1.0).children((
        big(format!("{left} %")),
        strong(look.t(says)),
        quiet(more),
    ));
    let past: Vec<_> = one.past.iter().rev().take(26).rev().collect();
    let tone = light(match left {
        80.. => rules::Level::Fine,
        60..80 => rules::Level::Better,
        _ => rules::Level::Risk,
    });
    let bars_ = past.iter().map(|(_, share)| Bar { high: f64::from(*share) / 100.0, tone });
    let mut parts = vec![KeyedView::new("texts", texts)];
    if past.len() > 3 && !look.narrow {
        let first = past.first().map(|(date, _)| date.clone()).unwrap_or_default();
        let chart = StackPanel::new()
            .width(280.0)
            .spacing(4.0)
            .grid_column(1)
            .vertical_alignment(VerticalAlignment::Center)
            .children((
                bars(bars_.collect(), 56.0),
                quiet(look.state.with("Lo que aguantaba, desde el {0}", &[&first])).font_size(12.0),
            ));
        parts.push(KeyedView::new("chart", chart));
    }
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(24.0)
            .keyed_children(parts),
    )
    .padding(Thickness::new(20.0, 14.0, 20.0, 18.0))
    .into()
}

#[derive(Clone, Copy)]
struct Bar {
    /// From 0 to 1.
    high: f64,
    tone: Color,
}

/// The oldest first. They say nothing to a screen reader: the numbers beside them do.
fn bars(all: Vec<Bar>, height: f64) -> View {
    let count = all.len();
    let views = all.into_iter().enumerate().map(|(index, bar)| {
        let bar = Border::new()
            .grid_column(index as i32)
            .height((bar.high.clamp(0.0, 1.0) * height).max(3.0))
            .corner_radius(2.0)
            .vertical_alignment(VerticalAlignment::Bottom)
            .background(bar.tone);
        KeyedView::new(index.to_string(), bar)
    });
    Grid::new()
        .height(height)
        .column_spacing(2.0)
        .columns(vec![GridLength::STAR; count.max(1)])
        .keyed_children(views)
        .into()
}

fn number(look: &Look, value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    match look.state.words().language() {
        "es" | "fr" => text.replace('.', ","),
        _ => text,
    }
}

fn milliseconds(look: &Look, time: Option<f64>) -> String {
    match time {
        Some(time) if time < 1.0 => "< 1 ms".into(),
        Some(time) => format!("{time:.0} ms"),
        None => look.t("sin respuesta"),
    }
}

// ---------- the network

fn net(look: &Look, repairs: &Repairs, parts: &mut Vec<KeyedView>) {
    match (repairs.adapters(), repairs.adapter()) {
        (None, _) => {
            parts.push(KeyedView::new("reading", waiting(look, "Mirando la conexión…")));
            return;
        }
        (Some(_), None) => {
            let none = look.t("No hay ninguna conexión por cable ni por Wi-Fi.");
            parts.push(KeyedView::new("none", quiet(none)));
        }
        (Some(_), Some(_)) => parts.push(KeyedView::new("line", line(look, repairs))),
    }
    parts.push(KeyedView::new("speed", speed(look, repairs)));
    parts.push(KeyedView::new("lag", lag(look, repairs)));
    parts.push(KeyedView::new("dns", dns(look, repairs)));
    parts.push(KeyedView::new("names", repair(look, repairs, Repair::Names)));
}

/// A number with its name over it.
fn cell(name: String, value: String, unit: &str) -> View {
    let value = TextBlock::new()
        .text(value)
        .font_family("Segoe UI Variable Display")
        .font_size(24.0)
        .font_weight(FontWeight::SEMI_BOLD);
    let unit = quiet(unit.into())
        .vertical_alignment(VerticalAlignment::Bottom)
        .margin(Thickness::new(0.0, 0.0, 0.0, 4.0));
    let row =
        StackPanel::new().orientation(Orientation::Horizontal).spacing(5.0).children((value, unit));
    StackPanel::new().children((quiet(name), row)).into()
}

fn cells(look: &Look, all: Vec<View>) -> View {
    let across = if look.narrow { 2 } else { all.len() };
    let rows = all.len().div_ceil(across);
    let views = all.into_iter().enumerate().map(|(index, view)| {
        let place = Border::new()
            .grid_column((index % across) as i32)
            .grid_row((index / across) as i32)
            .content(view);
        KeyedView::new(index.to_string(), place)
    });
    Grid::new()
        .columns(vec![GridLength::STAR; across])
        .rows(vec![GridLength::Auto; rows])
        .column_spacing(12.0)
        .row_spacing(10.0)
        .keyed_children(views)
        .into()
}

/// The connection and its last minute.
fn line(look: &Look, repairs: &Repairs) -> View {
    let one = repairs.adapter().expect("the caller has seen it");
    let icon = FontIcon::new()
        .glyph(if one.wifi { "\u{E701}" } else { "\u{E839}" })
        .font_size(22.0)
        .vertical_alignment(VerticalAlignment::Center);
    let speed = match one.speed {
        0 => String::new(),
        bits if bits >= 1_000_000_000 => {
            format!(" · {} Gbps", number(look, bits as f64 / 1e9, 1))
        }
        bits => format!(" · {} Mbps", bits / 1_000_000),
    };
    let texts = StackPanel::new()
        .children((strong(one.name.clone()), quiet(one.about.clone() + &speed)))
        .grid_column(1);
    let top = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(12.0)
        .children((icon, texts));
    let beats = repairs.beats();
    let last = beats.back().copied();
    let time = |time: Option<Option<f64>>| match time {
        None => "…".to_string(),
        Some(Some(time)) => format!("{time:.0}"),
        Some(None) => "–".to_string(),
    };
    let lost = beats.iter().filter(|beat| beat.internet.is_none()).count();
    let numbers = cells(
        look,
        vec![
            cell(look.t("Hasta tu router"), time(last.map(|beat| beat.router)), "ms"),
            cell(look.t("Hasta Internet"), time(last.map(|beat| beat.internet)), "ms"),
            cell(look.t("Perdidos en el último minuto"), lost.to_string(), ""),
        ],
    );
    // the ones that are still to come leave their place empty
    let empty = Bar { high: 0.0, tone: Color::rgb(0x80, 0x80, 0x80) };
    let top_time = beats.iter().filter_map(|beat| beat.internet).fold(40.0, f64::max);
    let tall = beats.iter().map(|beat| match beat.internet {
        Some(time) => {
            let level = match time {
                ..60.0 => rules::Level::Fine,
                ..120.0 => rules::Level::Better,
                _ => rules::Level::Risk,
            };
            Bar { high: time / top_time, tone: light(level) }
        }
        None => Bar { high: 1.0, tone: light(rules::Level::Risk) },
    });
    let mut all = vec![empty; BEATS - beats.len().min(BEATS)];
    all.extend(tall);
    card(
        StackPanel::new().spacing(14.0).children((
            top,
            numbers,
            bars(all, 64.0),
            quiet(look.t("El último minuto. Cada barra es un segundo: cuanto más baja, mejor."))
                .font_size(12.0),
        )),
    )
    .padding(Thickness::new(20.0, 14.0, 20.0, 14.0))
    .into()
}

fn speed(look: &Look, repairs: &Repairs) -> View {
    let testing = repairs.speed();
    let none = Speed::default();
    let now = match testing {
        Testing::Doing(now) | Testing::Ended(now) => now,
        Testing::Idle | Testing::Failed(_) => &none,
    };
    let is_doing = matches!(testing, Testing::Doing(_));
    let about = match testing {
        Testing::Doing(now) => match now.phase {
            Phase::Start => "Conectando con Cloudflare…",
            Phase::Ping => "Midiendo la latencia…",
            Phase::Down => "Midiendo la descarga…",
            Phase::Up => "Midiendo la subida…",
        },
        _ => "Con el motor de speed.cloudflare.com. Gasta entre 100 y 500 MB de datos.",
    };
    let button = if is_doing {
        Button::new()
            .on_click(does(look, RepairMessage::StopSpeed))
            .automation_id("speed-stop")
            .content(look.t("Parar"))
    } else {
        Button::new()
            .style(ButtonStyle::Accent)
            .automation_id("speed")
            .is_enabled(!matches!(repairs.lag(), Lag::Doing(_)))
            .on_click(does(look, RepairMessage::StartSpeed))
            .content(look.t(if matches!(testing, Testing::Idle) {
                "Iniciar test"
            } else {
                "Repetir"
            }))
    };
    let texts = StackPanel::new().spacing(1.0).children((
        strong(look.t("Test de velocidad")),
        quiet(look.t(about)).automation_live_setting(AutomationLiveSetting::Polite),
    ));
    let top =
        Grid::new().columns([GridLength::STAR, GridLength::Auto]).column_spacing(16.0).children((
            texts,
            Border::new()
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center)
                .content(button),
        ));
    let mut parts = vec![KeyedView::new("top", top)];
    if let Testing::Failed(why) = testing {
        parts.push(KeyedView::new("failed", bad(why.clone())));
    }
    if matches!(testing, Testing::Doing(_) | Testing::Ended(_)) {
        let mega = |value: Option<f64>| match value {
            None => "–".into(),
            Some(value) if value < 10.0 => number(look, value, 1),
            Some(value) => format!("{value:.0}"),
        };
        let small = |value: Option<f64>| value.map_or("–".into(), |value| format!("{value:.0}"));
        let numbers = vec![
            cell(look.t("Descarga"), mega(now.down), "Mbps"),
            cell(look.t("Subida"), mega(now.up), "Mbps"),
            cell(look.t("Ping"), small(now.ping), "ms"),
            cell(look.t("Jitter"), now.jitter.map_or("–".into(), |j| number(look, j, 1)), "ms"),
        ];
        parts.push(KeyedView::new("numbers", cells(look, numbers)));
        let top = repairs.moments().iter().map(|(value, _)| *value).fold(1.0, f64::max);
        let (r, g, b) = optieleven_app::palette::color(0);
        let (r2, g2, b2) = optieleven_app::palette::color(1);
        let mut all: Vec<_> = repairs
            .moments()
            .iter()
            .map(|(value, up)| Bar {
                high: value / top,
                tone: if *up { Color::rgb(r2, g2, b2) } else { Color::rgb(r, g, b) },
            })
            .collect();
        if is_doing {
            all.resize(MOMENTS, Bar { high: 0.0, tone: Color::rgb(0x80, 0x80, 0x80) });
        }
        parts.push(KeyedView::new("chart", bars(all, 64.0)));
    }
    if is_doing {
        let bar = ProgressBar::new()
            .maximum(1.0)
            .value(now.done)
            .automation_name(look.t("Test de velocidad"));
        parts.push(KeyedView::new("bar", bar));
    }
    if let (Testing::Ended(_), Some(more), Some(full)) = (testing, now.more(), now.busy) {
        let first = look.state.with(
            "Ping con la conexión ocupada: {0} ms (+{1}).",
            &[&format!("{full:.0}"), &format!("{more:.0}")],
        );
        parts.push(KeyedView::new("busy", strong(format!("{first} {}", look.t(busy(more))))));
    }
    card(StackPanel::new().spacing(14.0).keyed_children(parts))
        .padding(Thickness::new(20.0, 14.0, 20.0, 16.0))
        .into()
}

fn lag(look: &Look, repairs: &Repairs) -> View {
    let lag = repairs.lag();
    let about = match lag {
        Lag::Doing(left) => look.state.with(
            "Midiendo: quedan {0} s. No descargues nada mientras tanto.",
            &[&left.to_string()],
        ),
        _ => look
            .t("Mira durante 20 segundos si se pierden datos, y si es en tu casa o fuera de ella."),
    };
    let mut texts = vec![
        KeyedView::new("name", strong(look.t("Prueba de lag"))),
        KeyedView::new("about", quiet(about)),
    ];
    match lag {
        Lag::Idle => {}
        Lag::Doing(left) => {
            let bar = ProgressBar::new()
                .maximum(20.0)
                .value(20.0 - f64::from(*left))
                .margin(Thickness::new(0.0, 8.0, 0.0, 0.0))
                .automation_name(look.t("Prueba de lag"));
            texts.push(KeyedView::new("bar", bar));
        }
        Lag::Ended { router, internet, verdict } => {
            let first = stretch(look, &look.t("Router"), router);
            texts.push(KeyedView::new("router", first));
            texts.push(KeyedView::new("internet", stretch(look, "Internet", internet)));
            let ending = if *verdict == Verdict::Fine { Ending::Nothing } else { Ending::Stays };
            texts.push(KeyedView::new("says", ended(look, says(*verdict), ending)));
        }
    }
    let is_free = !matches!(lag, Lag::Doing(_)) && !matches!(repairs.speed(), Testing::Doing(_));
    let button = Button::new()
        .automation_id("lag")
        .is_enabled(is_free)
        .on_click(does(look, RepairMessage::StartLag))
        .content(look.t(if matches!(lag, Lag::Ended { .. }) { "Repetir" } else { "Medir" }));
    row(look, "\u{E95E}", StackPanel::new().spacing(1.0).keyed_children(texts), button)
}

fn stretch(look: &Look, name: &str, one: &Stretch) -> TextBlock {
    let text = match (one.usual, one.high) {
        (Some(usual), Some(high)) => look.state.with(
            "{0}: {1} ms, en los peores momentos {2} ms, {3}% perdido",
            &[name, &format!("{usual:.0}"), &format!("{high:.0}"), &number(look, one.lost, 1)],
        ),
        _ => look.state.with("{0}: sin respuesta", &[name]),
    };
    TextBlock::new().text(text).font_size(13.0).text_wrapping(TextWrapping::Wrap)
}

fn dns(look: &Look, repairs: &Repairs) -> View {
    let (state, wanted) = repairs.dns();
    let is_doing = matches!(state, State::Doing(_));
    let texts = StackPanel::new().spacing(1.0).children((
        strong(look.t("Servidores DNS")),
        quiet(look.t(
            "Cambiar de DNS no baja el ping del juego: acelera la búsqueda de servidores y la carga de webs y launchers.",
        )),
    ));
    let mut rows = vec![KeyedView::new("about", texts)];
    if let State::Ended(Err(why)) = state {
        rows.push(KeyedView::new("problem", bad(why.clone())));
    }
    let mut all: Vec<Dns> = Dns::ALL.into();
    // the ones that somebody wrote: in use now, or before
    if !repairs.had().is_empty() || (repairs.adapter().is_some() && repairs.now().is_none()) {
        all.push(Dns::Own);
    }
    let slowest = all.iter().filter_map(|dns| repairs.time(*dns)?).fold(1.0, f64::max);
    for one in all {
        let [name, about] = dns_words(one).map(|text| look.t(text));
        let is_now = repairs.now() == Some(one) || (one == Dns::Own && repairs.now().is_none());
        let time = repairs.time(one);
        let time_text = match time {
            _ if one == Dns::Own => String::new(),
            None => "…".into(),
            // the ones of the router are only known when they are in use
            Some(None) if one == Dns::Auto => String::new(),
            Some(time) => milliseconds(look, time),
        };
        let is_quickest = repairs.quickest() == Some(one)
            && Dns::ALL.iter().all(|dns| repairs.time(*dns).is_some());
        let share = time.flatten().map_or(0.0, |time| time / slowest);
        let tone = light(if is_quickest { rules::Level::Fine } else { rules::Level::Better });
        let gauge = Grid::new()
            .width(110.0)
            .height(5.0)
            .horizontal_alignment(HorizontalAlignment::Left)
            .columns([GridLength::Star(share.max(0.01)), GridLength::Star((1.0 - share).max(0.01))])
            .children((Border::new()
                .corner_radius(2.5)
                .opacity(if share > 0.0 { 1.0 } else { 0.0 })
                .background(tone),));
        let times = StackPanel::new()
            .width(120.0)
            .spacing(4.0)
            .grid_column(1)
            .vertical_alignment(VerticalAlignment::Center)
            .children((TextBlock::new().text(time_text).font_size(13.0), gauge));
        let end: View = if is_doing && wanted == Some(one) {
            ring(20.0).into()
        } else if is_now {
            strong(look.t("En uso")).font_size(13.0).foreground(ThemeBrush::AccentText).into()
        } else {
            Button::new()
                .automation_id(one.id())
                .automation_name(look.state.with("Usar {0}", &[&name]))
                .is_enabled(!is_doing && repairs.adapter().is_some())
                .on_click(does(look, RepairMessage::Dns(one)))
                .content(look.t("Usar"))
                .into()
        };
        let texts = StackPanel::new()
            .vertical_alignment(VerticalAlignment::Center)
            .children((strong(name), quiet(about)));
        let end = Border::new()
            .width(96.0)
            .grid_column(2)
            .vertical_alignment(VerticalAlignment::Center)
            .content(Border::new().horizontal_alignment(HorizontalAlignment::Right).content(end));
        let line = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto, GridLength::Auto])
            .column_spacing(12.0)
            .min_height(40.0)
            .children((texts, times, end));
        rows.push(KeyedView::new(one.id(), line));
    }
    card(StackPanel::new().spacing(10.0).keyed_children(rows))
        .padding(Thickness::new(20.0, 14.0, 20.0, 14.0))
        .into()
}

// ---------- what failed

fn crashes(look: &Look, repairs: &Repairs, parts: &mut Vec<KeyedView>) {
    let report = match repairs.crashes() {
        None => {
            parts.push(KeyedView::new("reading", waiting(look, "Leyendo lo que guardó Windows…")));
            return;
        }
        Some(None) => {
            parts.push(KeyedView::new(
                "problem",
                bad(look.t("No se pudo leer el registro de Windows.")),
            ));
            return;
        }
        Some(Some(report)) => report,
    };
    let of_pc = |row: &&Crash| row.kind != Kind::Program;
    let pc: u32 = report.rows.iter().filter(of_pc).map(|row| row.count).sum();
    let programs: u32 = report.rows.iter().filter(|row| !of_pc(row)).map(|row| row.count).sum();
    let text = match (pc, programs) {
        (0, 0) => look.t("Nada ha fallado en los últimos 30 días."),
        (0, _) => look.t("fallos del PC en 30 días. Lo de abajo es solo de programas."),
        _ => look.t("fallos del PC en los últimos 30 días"),
    };
    let copy = Button::new()
        .automation_id("copy")
        .is_enabled(!report.rows.is_empty())
        .on_click(does(look, RepairMessage::Copy(look.state.crashes_text())))
        .content(look.t(match repairs.copied() {
            Some(true) => "Copiado",
            Some(false) => "No se pudo",
            None => "Copiar",
        }))
        .tooltip(
            look.t("Para pegarlo en un foro o en un chat de soporte. No lleva rutas ni tu nombre."),
        );
    let more = Button::new()
        .on_click(does(look, RepairMessage::Reliability))
        .content(look.t("Ver en Windows"))
        .tooltip(look.t("El Monitor de confiabilidad de Windows, con el detalle de cada día."));
    let buttons =
        StackPanel::new().orientation(Orientation::Horizontal).spacing(8.0).children((copy, more));
    parts.push(KeyedView::new("head", head(look, big(pc.to_string()), text, buttons)));
    parts.push(KeyedView::new("days", days(look, report)));
    if report.rows.is_empty() {
        return;
    }
    let rows = report.rows.iter().take(24).enumerate();
    let rows = rows.map(|(index, row)| {
        KeyedView::new(format!("{index}{:?}{}", row.kind, row.name), crash(look, report, row))
    });
    parts.push(KeyedView::new("rows", list(rows.collect())));
}

fn tone(level: Level) -> Color {
    match level {
        Level::Fine => light(rules::Level::Fine),
        Level::Program => Color::rgb(0x6f, 0x9c, 0xe8),
        Level::Warning => light(rules::Level::Better),
        Level::Bad => light(rules::Level::Risk),
    }
}

/// A square for each day.
fn days(look: &Look, report: &Report) -> View {
    let word = |level| match level {
        Level::Fine => "Sin fallos",
        Level::Program => "Falló un programa",
        Level::Warning => "Falló el PC",
        Level::Bad => "Fallo grave",
    };
    let views = report.days.iter().enumerate().map(|(index, level)| {
        let ago = DAYS - 1 - index;
        let when = match ago {
            0 => look.t("Hoy"),
            1 => look.t("Ayer"),
            _ => look.state.with("Hace {0} días", &[&ago.to_string()]),
        };
        let day = Border::new()
            .grid_column(index as i32)
            .height(28.0)
            .corner_radius(4.0)
            .background(tone(*level))
            .opacity(if *level == Level::Fine { 0.35 } else { 1.0 })
            .tooltip(format!("{when}: {}", look.t(word(*level))));
        KeyedView::new(index.to_string(), day)
    });
    let strip =
        Grid::new().column_spacing(3.0).columns(vec![GridLength::STAR; DAYS]).keyed_children(views);
    let legend = [Level::Bad, Level::Warning, Level::Program, Level::Fine].map(|level| {
        let dot = Border::new()
            .width(10.0)
            .height(10.0)
            .corner_radius(5.0)
            .background(tone(level))
            .vertical_alignment(VerticalAlignment::Center);
        let text = quiet(look.t(word(level))).font_size(12.0);
        let one = StackPanel::new().orientation(Orientation::Horizontal).spacing(6.0);
        KeyedView::new(format!("{level:?}"), one.children((dot, text)))
    });
    let legend =
        StackPanel::new().orientation(Orientation::Horizontal).spacing(16.0).keyed_children(legend);
    let ends = Grid::new().columns([GridLength::STAR, GridLength::Auto]).children((
        quiet(look.t("Hace 30 días")).font_size(12.0),
        quiet(look.t("Hoy")).font_size(12.0).grid_column(1),
    ));
    card(StackPanel::new().spacing(8.0).children((strip, ends, legend)))
        .padding(Thickness::new(20.0, 16.0, 20.0, 14.0))
        .into()
}

fn crash(look: &Look, report: &Report, row_: &Crash) -> View {
    let side = if look.narrow { HorizontalAlignment::Left } else { HorizontalAlignment::Right };
    let glyph = match row_.kind {
        Kind::Blue(_) => "\u{EB90}",
        Kind::Hardware => "\u{E950}",
        Kind::Disk => "\u{EDA2}",
        Kind::Graphics => "\u{E7F4}",
        Kind::Power | Kind::Held => "\u{E7E8}",
        Kind::Memory => "\u{E964}",
        Kind::Program => "\u{ECAA}",
    };
    let [name, text] = look.state.crash(row_);
    let times = match row_.count {
        1 => look.t("1 vez"),
        count => look.state.with("{0} veces", &[&count.to_string()]),
    };
    let mark = Border::new()
        .corner_radius(9.0)
        .padding(Thickness::new(9.0, 1.0, 9.0, 2.0))
        .horizontal_alignment(side)
        .background(tone(row_.kind.level()))
        .content(
            TextBlock::new()
                .text(times)
                .font_size(12.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(Color::rgb(0x10, 0x1c, 0x1a)),
        );
    let when = quiet(row_.date(report.ahead)).font_size(12.0).horizontal_alignment(side);
    let mut end = vec![KeyedView::new("mark", mark), KeyedView::new("when", when)];
    if let Some(helps) = optieleven_app::repair::tell(row_).helps {
        let button = Button::new()
            .on_click(does(look, RepairMessage::Tab(RepairTab::Fix)))
            .horizontal_alignment(side)
            .content(look.t(helps.text()));
        end.push(KeyedView::new("helps", button));
    }
    let end = StackPanel::new().spacing(4.0).keyed_children(end);
    let texts = StackPanel::new().spacing(1.0).children((strong(name), quiet(text)));
    row(look, glyph, texts, end)
}
