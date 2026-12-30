//! The game session, and the measures of FPS.

use optieleven_app::palette;
use optieleven_app::play::{
    Doing, Fps, Measuring, On, PlayMessage, Session, about, known_as, limit_words, share, warnings,
    without_exe,
};
use optieleven_app::state::Message;
use optieleven_app::this_pc::long_date;
use optieleven_core::check::rules::Level;
use optieleven_core::fps::record::Stage;
use optieleven_core::fps::{Limit, Measure, Verdict};
use optieleven_core::session::Rest;
use windows_reactor::*;

use super::clean::written;
use super::pc::light;
use super::programs::{bad, beside_ring, ring};
use super::shell::Event;
use super::{
    Bar, Look, alone, bars, big, card, cell, cells, hero, number, quiet, row, slot, strong,
    together,
};

fn does(look: &Look, message: PlayMessage) -> Callback<()> {
    look.does(Message::Play(message))
}

fn section(text: String) -> TextBlock {
    strong(text)
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .margin(Thickness::new(0.0, 8.0, 0.0, -6.0))
}

fn list(rows: Vec<KeyedView>) -> View {
    together(rows).into()
}

/// What the card is, how it goes, and what can be done. Without a card of its own: it is inside one.
fn head(look: &Look, first: impl Into<View>, text: String, end: impl Into<View>) -> View {
    let live = quiet(text).automation_live_setting(AutomationLiveSetting::Polite);
    let texts = StackPanel::new().spacing(1.0).children((first.into(), live));
    let end = Border::new().vertical_alignment(VerticalAlignment::Center).content(end);
    if look.narrow {
        let end = end.horizontal_alignment(HorizontalAlignment::Left);
        return StackPanel::new().spacing(10.0).children((texts, end)).into();
    }
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(16.0)
        .children((texts, end.grid_column(1)))
        .into()
}

fn wide(view: impl Into<View>) -> View {
    card(view).padding(Thickness::new(20.0, 14.0, 20.0, 16.0)).into()
}

// ---------- the session

pub fn session(look: &Look, parts: &mut Vec<KeyedView>) {
    let session = look.state.play().session();
    match session.on() {
        Some(on) => parts.push(KeyedView::new("on", going(look, session, on))),
        None => parts.push(KeyedView::new("off", start(look, session))),
    }
    for (index, why) in session.problems().iter().enumerate() {
        parts.push(KeyedView::new(format!("problem-{index}"), bad(why.clone())));
    }
    if session.on().is_none() {
        parts.push(KeyedView::new("apps-title", section(look.t("Lo que se cierra"))));
        parts.push(KeyedView::new("apps", apps(look, session)));
        parts.push(KeyedView::new("rests-title", section(look.t("Lo que Windows deja de hacer"))));
        parts.push(KeyedView::new("rests", rests(look, session)));
        parts.push(KeyedView::new("memory-title", section(look.t("Sin empezar una sesión"))));
    }
    parts.push(KeyedView::new("memory", alone(memory(look, session))));
}

fn doing(look: &Look, doing: Doing) -> Option<String> {
    let text = match doing {
        Doing::Nothing => return None,
        Doing::Pausing => "Pausando lo que hace Windows…",
        Doing::Closing => "Cerrando programas…",
        Doing::Resuming => "Devolviendo a Windows lo suyo…",
        Doing::Opening => "Abriendo tus programas…",
    };
    Some(look.t(text))
}

pub fn start(look: &Look, session: &Session) -> View {
    let busy = doing(look, session.doing());
    let button = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("session-start")
        .is_enabled(session.can_start() && busy.is_none())
        .on_click(does(look, PlayMessage::Start))
        .content(look.t("Empezar"));
    let end = beside_ring(button, busy.clone());
    let text = busy.unwrap_or_else(|| look.t("Al terminar, todo vuelve a estar como estaba."));
    let name = strong(look.t("Todo el PC para tu juego")).font_size(18.0);
    hero(look, head(look, name, text, end)).into()
}

fn check(
    look: &Look,
    [name, about]: [String; 2],
    id: &str,
    on: bool,
    says: impl Fn(bool) -> PlayMessage + 'static,
) -> View {
    let texts = StackPanel::new().children((TextBlock::new().text(name.clone()), quiet(about)));
    CheckBox::new()
        .is_checked(on)
        .automation_name(name)
        .automation_id(id)
        .is_enabled(look.state.play().session().doing() == Doing::Nothing)
        .on_is_checked_changed(
            look.context.callback(move |on: Option<bool>| {
                Event::State(Message::Play(says(on == Some(true))))
            }),
        )
        .content(texts)
        .into()
}

fn apps(look: &Look, session: &Session) -> View {
    let Some(running) = session.running() else { return ring(24.0).into() };
    if running.is_empty() {
        return quiet(look.t("Ahora no tienes abierto nada de lo que se puede cerrar.")).into();
    }
    let rows = running.iter().map(|one| {
        let name = one.name;
        let is_picked = session.picks().apps.iter().any(|app| app == name);
        let texts = [look.t(name), look.t(about(name))];
        let check = check(look, texts, name, is_picked, move |on| PlayMessage::App(name, on));
        let amount = TextBlock::new()
            .text(written(look, one.bytes))
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(1);
        let grid = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .children((check, amount));
        KeyedView::new(name, slot(grid))
    });
    list(rows.collect())
}

fn rests(look: &Look, session: &Session) -> View {
    let picks = session.picks();
    let mut rows: Vec<_> = Rest::ALL
        .into_iter()
        .map(|rest| {
            let texts = rest.words().map(|text| look.t(text));
            let id = format!("{rest:?}");
            let says = move |on| PlayMessage::Rest(rest, on);
            let row = check(look, texts, &id, picks.rests.contains(&rest), says);
            KeyedView::new(id, slot(row))
        })
        .collect();
    let texts = [
        look.t("Máximo rendimiento"),
        look.t("El modo de energía de Windows. En un portátil gasta más batería."),
    ];
    let power = check(look, texts, "session-power", picks.power, PlayMessage::Power);
    rows.push(KeyedView::new("power", slot(power)));
    list(rows)
}

/// `2026-12-29T21:04:11` is `21:04`, with the day if it is not today.
fn moment(look: &Look, time: &str) -> String {
    let (date, hour) = time.split_once('T').unwrap_or((time, ""));
    let hour = hour.get(..5).unwrap_or(hour);
    if optieleven_core::time::now().starts_with(date) {
        return hour.into();
    }
    format!("{}, {hour}", long_date(date, look.state.words().language()))
}

pub fn going(look: &Look, session: &Session, on: &On) -> View {
    let busy = doing(look, session.doing());
    let button = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("session-end")
        .is_enabled(busy.is_none())
        .on_click(does(look, PlayMessage::End))
        .content(look.t("Terminar y recuperar todo"));
    let end = beside_ring(button, busy.clone());
    let since = look.state.with("Desde: {0}", &[&moment(look, &on.since)]);
    let title = strong(look.t("Sesión en marcha")).font_size(18.0);
    let mut parts = vec![KeyedView::new("head", head(look, title, busy.unwrap_or(since), end))];
    let paused = on.rests.len() + usize::from(on.power);
    let mut numbers = vec![
        cell(look.t("Programas cerrados"), on.apps.len().to_string(), ""),
        cell(look.t("Cambios en Windows"), paused.to_string(), ""),
    ];
    if on.freed > 0 {
        numbers.insert(0, cell(look.t("Memoria recuperada"), written(look, on.freed), ""));
    }
    parts.push(KeyedView::new("numbers", cells(look, numbers)));
    let names: Vec<_> = on.apps.iter().map(|app| look.t(&app.name)).collect();
    if !names.is_empty() {
        let text = look.state.with("Cerrados: {0}", &[&names.join(", ")]);
        parts.push(KeyedView::new("apps", quiet(text)));
    }
    let mut rests: Vec<_> = on.rests.iter().map(|rest| look.t(rest.words()[0])).collect();
    if on.power {
        rests.push(look.t("Máximo rendimiento"));
    }
    if !rests.is_empty() {
        let text = look.state.with("En Windows: {0}", &[&rests.join(", ")]);
        parts.push(KeyedView::new("rests", quiet(text)));
    }
    wide(StackPanel::new().spacing(12.0).keyed_children(parts))
}

/// What freeing memory does, or did.
pub fn freed(look: &Look, session: &Session) -> String {
    match session.freed() {
        None => look.t("Recupera la que tus programas tienen y no están usando. No cierra nada."),
        Some(None) => look.t("Liberando memoria…"),
        // less than this comes and goes by itself
        Some(Some(..50_000_000)) => look.t("No había memoria que recuperar."),
        Some(Some(bytes)) => look.state.with("Recuperado: {0}", &[&written(look, bytes)]),
    }
}

pub fn memory(look: &Look, session: &Session) -> View {
    let texts = StackPanel::new().spacing(1.0).children((
        strong(look.t("Liberar memoria")),
        quiet(freed(look, session)).automation_live_setting(AutomationLiveSetting::Polite),
    ));
    let button = Button::new()
        .automation_id("free-memory")
        .is_enabled(session.freed() != Some(None))
        .on_click(does(look, PlayMessage::Free))
        .content(look.t("Liberar"));
    row(look, "memory", texts, button)
}

// ---------- the images of each second

pub fn fps(look: &Look, parts: &mut Vec<KeyedView>) {
    let fps = look.state.play().fps();
    parts.push(KeyedView::new("measure", measure(look, fps)));
    let Some(all) = fps.all() else { return };
    let Some(newest) = all.first() else {
        parts.push(KeyedView::new("none", quiet(look.t("Aún no hay medidas."))));
        return;
    };
    parts.push(KeyedView::new("newest", result(look, fps, newest)));
    if all.len() > 1 {
        parts.push(KeyedView::new("before-title", section(look.t("Medidas de antes"))));
        let rows = all.iter().enumerate().skip(1).map(|(index, one)| {
            KeyedView::new(format!("{index}-{}", one.time), older(look, fps, index, one))
        });
        parts.push(KeyedView::new("before", list(rows.collect())));
    }
    let tip = "Para comparar, mide la misma escena antes y después, con los mismos gráficos. Menos de un 3 % cuenta como igual.";
    parts.push(KeyedView::new("tip", quiet(look.t(tip))));
    let forget = Button::new()
        .automation_id("fps-forget")
        .is_enabled(!fps.is_busy())
        .on_click(does(look, PlayMessage::Forget))
        .content(look.t("Borrar medidas"))
        .horizontal_alignment(HorizontalAlignment::Left);
    parts.push(KeyedView::new("forget", forget));
}

pub fn measure(look: &Look, fps: &Fps) -> View {
    let now = fps.now();
    let text = match now {
        Measuring::Idle | Measuring::Failed(_) => look
            .t("Abre el juego, pulsa Medir y vuelve a él. Se mide un minuto, sin tocar el juego."),
        Measuring::Asking => look.t("Preparando la medida…"),
        Measuring::Going(Stage::Wait, left) => look
            .state
            .with("Cambia al juego. Empieza en {0} s y sonará un aviso.", &[&left.to_string()]),
        Measuring::Going(Stage::Record, left) => look
            .state
            .with("Midiendo: quedan {0} s. Sigue jugando con normalidad.", &[&left.to_string()]),
        Measuring::Thinking => look.t("Mirando lo que se ha visto…"),
        Measuring::Cancelling => look.t("Cancelando…"),
    };
    let button = match now {
        Measuring::Idle | Measuring::Failed(_) => Button::new()
            .style(ButtonStyle::Accent)
            .automation_id("fps-measure")
            .on_click(does(look, PlayMessage::Measure))
            .content(look.t("Medir")),
        _ => Button::new()
            .automation_id("fps-cancel")
            .is_enabled(matches!(now, Measuring::Asking | Measuring::Going(..)))
            .on_click(does(look, PlayMessage::Cancel))
            .content(look.t("Cancelar")),
    };
    let ends = matches!(now, Measuring::Thinking | Measuring::Cancelling);
    let end = beside_ring(button, ends.then(|| look.t("Un momento…")));
    let title = strong(look.t("Medir un juego")).font_size(18.0);
    let mut parts = vec![KeyedView::new("head", head(look, title, text, end))];
    if let Measuring::Going(stage, left) = now {
        let bar = ProgressBar::new()
            .maximum(1.0)
            .value(share(*stage, *left))
            .automation_name(look.t("Medir un juego"));
        parts.push(KeyedView::new("bar", bar));
    }
    if let Measuring::Failed(why) = now {
        parts.push(KeyedView::new("why", bad(look.t(why))));
    }
    if !fps.is_busy() {
        let careful = "Si un juego tiene antitrampas estricto, consulta antes sus normas.";
        parts.push(KeyedView::new("careful", quiet(look.t(careful)).font_size(12.0)));
    }
    wide(StackPanel::new().spacing(10.0).keyed_children(parts))
}

fn chip(look: &Look, change: Option<(f64, Verdict)>) -> Option<View> {
    let (percent, verdict) = change?;
    let sign = if percent > 0.0 { "+" } else { "" };
    let amount = format!("{sign}{}", number(look, percent, 1));
    let (level, text) = match verdict {
        Verdict::Better => (Level::Fine, look.state.with("{0} % que antes", &[&amount])),
        Verdict::Worse => (Level::Risk, look.state.with("{0} % que antes", &[&amount])),
        Verdict::Same => (Level::Better, look.t("Igual que antes")),
    };
    let dot = Border::new()
        .width(8.0)
        .height(8.0)
        .corner_radius(4.0)
        .vertical_alignment(VerticalAlignment::Center);
    let dot = match verdict {
        Verdict::Same => dot.background(Color::rgb(0x80, 0x80, 0x80)),
        _ => dot.background(light(level)),
    };
    let text = strong(text).font_size(13.0);
    let chip = StackPanel::new().orientation(Orientation::Horizontal).spacing(7.0);
    Some(chip.children((dot, text)).into())
}

pub fn result(look: &Look, fps: &Fps, one: &Measure) -> View {
    let mut under = moment(look, &one.time);
    if let Some(tweaks) = one.tweaks {
        under += " · ";
        under += &look.state.with("{0} ajustes", &[&tweaks.to_string()]);
    }
    let end = chip(look, fps.change(0)).unwrap_or_else(|| Border::new().into());
    let name = strong(without_exe(&one.game).into()).font_size(18.0);
    let mut parts = vec![KeyedView::new("head", head(look, name, under, end))];
    let average =
        StackPanel::new().children((quiet(look.t("FPS de media")), big(format!("{:.0}", one.fps))));
    let mut numbers =
        vec![average.into(), cell(look.t("1% más lento"), format!("{:.0}", one.low), "FPS")];
    if let Some(gpu) = one.gpu {
        numbers.push(cell(look.t("Trabajo de la gráfica"), format!("{gpu:.0}"), "%"));
    }
    if let Some(heat) = one.temp {
        numbers.push(cell(look.t("Gráfica"), format!("{heat:.0}"), "°C"));
    }
    parts.push(KeyedView::new("numbers", cells(look, numbers)));
    if let Some(line) = one.line.as_ref().filter(|line| line.len() > 3) {
        let top = line.iter().copied().max().unwrap_or(1).max(1);
        let (r, g, b) = palette::color(0);
        let all = line
            .iter()
            .map(|second| Bar {
                high: f64::from(*second) / f64::from(top),
                tone: Color::rgb(r, g, b),
            })
            .collect();
        let chart = StackPanel::new().spacing(4.0).children((
            bars(all, 64.0),
            quiet(
                look.t("Cada barra es un segundo. Si suben y bajan mucho, el juego va a tirones."),
            )
            .font_size(12.0),
        ));
        parts.push(KeyedView::new("line", chart));
    }
    if let (Some(limit), Some(gpu)) = (one.limit.as_deref().and_then(Limit::of), one.gpu) {
        let [what, how] = limit_words(limit);
        let what = look.state.with(what, &[&format!("{gpu:.0}")]);
        let texts = StackPanel::new().spacing(1.0).children((strong(what), quiet(look.t(how))));
        parts.push(KeyedView::new("limit", texts));
    }
    for (index, (text, holes)) in warnings(one).into_iter().enumerate() {
        let holes: Vec<_> = holes
            .iter()
            .map(|hole| number(look, *hole, usize::from(hole.fract() != 0.0)))
            .collect();
        let holes: Vec<&str> = holes.iter().map(String::as_str).collect();
        let text = quiet(look.state.with(text, &holes));
        parts.push(KeyedView::new(format!("warning-{index}"), text));
    }
    let busy: Vec<_> = one
        .busy
        .iter()
        .flatten()
        .map(|one| {
            let (name, is_ours) = known_as(one);
            let name = if is_ours { look.t(name) } else { name.into() };
            format!("{name} {:.0} %", one.percent)
        })
        .collect();
    if !busy.is_empty() {
        let text = "Mientras jugabas, otros programas gastaban procesador: {0}.";
        parts.push(KeyedView::new("busy", quiet(look.state.with(text, &[&busy.join(", ")]))));
    }
    wide(StackPanel::new().spacing(14.0).keyed_children(parts))
}

fn older(look: &Look, fps: &Fps, index: usize, one: &Measure) -> View {
    let name = without_exe(&one.game).to_string();
    let texts =
        StackPanel::new().spacing(1.0).children((strong(name), quiet(moment(look, &one.time))));
    let numbers = [format!("{:.0}", one.fps), format!("{:.0}", one.low)];
    let [average, low] = &numbers;
    let numbers = look.state.with("{0} FPS · 1% más lento: {1}", &[average, low]);
    let mut end = vec![KeyedView::new("numbers", TextBlock::new().text(numbers))];
    end.extend(chip(look, fps.change(index)).map(|chip| KeyedView::new("chip", chip)));
    alone(row(look, "rocket", texts, StackPanel::new().spacing(2.0).keyed_children(end)))
}
