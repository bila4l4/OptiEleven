//! The page that checks the PC: its drawing, what was found, and the AI.

use std::rc::Rc;

use optieleven_app::check::{Brain, Check, CheckMessage, Talk, button};
use optieleven_app::pc::{Spot, spots};
use optieleven_app::sheet::SheetMessage;
use optieleven_app::state::{Message, Page};
use optieleven_core::check::ai::Trouble;
use optieleven_core::check::rules::{Fix, Level, Part, Point};
use windows_reactor::*;

use super::shell::Event;
use super::{Look, beside, card, page_head, pc, quiet, sheet, strong, tabs};

/// From here on, the points go beside the drawing.
const BESIDE: f64 = 800.0;
/// How wide the drawing is when the points go under it: some of them have to be seen too.
const ALONE: f64 = 480.0;

pub fn page(look: &Look) -> View {
    let check = look.state.check();
    let open = look.state.parts().is_open();
    let name = |parts| if parts { "Piezas" } else { "Revisión" };
    let pick = |parts| Message::Sheet(SheetMessage::Show(parts));
    let mut parts = vec![
        KeyedView::new("title", page_head(look, Page::Check)),
        KeyedView::new("tabs", tabs(look, &[false, true], name, open, pick)),
    ];
    if open {
        sheet::parts(look, &mut parts);
        return StackPanel::new().spacing(14.0).keyed_children(parts).into();
    }
    parts.push(KeyedView::new("top", top(look)));
    let beside = look.room >= BESIDE;
    let width = if beside { look.room * 0.5 } else { look.room.min(ALONE) };
    let drawing = pc::drawing(look, width);
    let mut talk = None;
    let has_points = check.report().is_some_and(|report| !report.points.is_empty());
    if has_points || check.is_adding_key() {
        if check.wants_key() {
            talk = Some(KeyedView::new("key", key(look)));
        } else if check.brain().is_some() {
            talk = Some(KeyedView::new("ai", ai(look)));
        }
    }
    let rows = if check.report().is_some() { points(look) } else { looked(look) };
    let points = StackPanel::new()
        .spacing(5.0)
        .children_transitions([ThemeTransition::Entrance])
        .keyed_children(rows);
    let mut left = vec![KeyedView::new("drawing", drawing)];
    // when all goes in one column, what was found is first
    let last = if beside { None } else { talk.take() };
    left.extend(talk);
    let left = StackPanel::new().spacing(14.0).keyed_children(left);
    let both = Grid::new().column_spacing(20.0).row_spacing(14.0);
    let both = if beside {
        both.columns([GridLength::Auto, GridLength::STAR])
            .children((left.width(width), points.grid_column(1)))
    } else {
        both.rows([GridLength::Auto, GridLength::Auto]).children((left, points.grid_row(1)))
    };
    parts.push(KeyedView::new("pc", both));
    parts.extend(last);
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn does(look: &Look, message: CheckMessage) -> Callback<()> {
    look.does(Message::Check(message))
}

/// What happens now, in one line, and the button.
fn top(look: &Look) -> View {
    let check = look.state.check();
    let (head, more) = words(look, check);
    let mut texts = vec![KeyedView::new(
        "head",
        strong(head).font_size(18.0).automation_live_setting(AutomationLiveSetting::Polite),
    )];
    if let Some(more) = more {
        texts.push(KeyedView::new("more", quiet(more).font_size(14.0)));
    }
    let texts = StackPanel::new()
        .spacing(3.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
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
    let row = Grid::new().row_spacing(12.0).column_spacing(16.0);
    if look.narrow {
        row.rows([GridLength::Auto, GridLength::Auto])
            .children((texts, start.grid_row(1).horizontal_alignment(HorizontalAlignment::Left)))
            .into()
    } else {
        row.columns([GridLength::STAR, GridLength::Auto])
            .children((texts, start.grid_column(1)))
            .into()
    }
}

fn words(look: &Look, check: &Check) -> (String, Option<String>) {
    let state = look.state;
    if check.is_looking() {
        let next = spots(check.is_laptop(), &[]).into_iter().find(|s| !check.has_looked(s.part));
        let head = match next {
            Some(spot) => state.with("Mirando: {0}", &[&pc::name(look, spot.part)]),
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
    let count = |level| report.points.iter().filter(|point| point.level == level).count();
    let head = match (count(Level::Risk), count(Level::Better)) {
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
    match check.explained() {
        Some(Ok(answer)) if !answer.summary.is_empty() => (head, Some(answer.summary.clone())),
        _ => (head, more),
    }
}

/// Before there are points: what is looked at, and how far it has gone.
fn looked(look: &Look) -> Vec<KeyedView> {
    let check = look.state.check();
    let mut is_next = check.is_looking();
    let row = |spot: Spot| {
        let what = match spot.part {
            Part::Cpu => "Modelo y errores",
            Part::Ram => "Velocidad y módulos",
            Part::Gpu => "Controlador y temperatura",
            Part::Disk(_) => "Salud, errores y sitio libre",
            Part::Screen => "Resolución y hercios",
            Part::Windows => "Seguridad, fallos y arranque",
        };
        let sign: View = if check.has_looked(spot.part) {
            SymbolIcon::new().symbol(Symbol::Accept).into()
        } else if std::mem::take(&mut is_next) {
            ProgressRing::new().is_active(true).width(18.0).height(18.0).into()
        } else {
            Border::new().into()
        };
        let drawing = match spot.part {
            Part::Cpu => "chip",
            Part::Ram => "memory",
            Part::Gpu => "video_game",
            Part::Disk(_) => "drive",
            Part::Screen => "desktop",
            Part::Windows => "window",
        };
        let sign = Border::new()
            .grid_column(1)
            .vertical_alignment(VerticalAlignment::Center)
            .content(sign);
        let texts = StackPanel::new()
            .children((strong(pc::name(look, spot.part)), quiet(look.t(what)).font_size(12.0)));
        let row = Grid::new()
            .columns([GridLength::STAR, GridLength::Pixel(20.0)])
            .column_spacing(12.0)
            .children((beside(drawing, texts), sign));
        KeyedView::new(format!("{:?}", spot.part), card(row))
    };
    spots(check.is_laptop(), &[]).into_iter().map(row).collect()
}

fn points(look: &Look) -> Vec<KeyedView> {
    let points = look.state.check().points();
    points.into_iter().map(|p| KeyedView::new(p.key.clone(), point(look, p))).collect()
}

/// The colours of the light, dark enough on a clear card.
fn color(level: Level, dark: bool) -> Color {
    match (level, dark) {
        (Level::Risk, false) => Color::rgb(0xc4, 0x2b, 0x1c),
        (Level::Risk, true) => Color::rgb(0xff, 0x6b, 0x61),
        (Level::Better, false) => Color::rgb(0xd1, 0x8a, 0x00),
        (Level::Better, true) => Color::rgb(0xff, 0xc9, 0x4d),
        (Level::Fine, false) => Color::rgb(0x0b, 0x76, 0x6c),
        (Level::Fine, true) => Color::rgb(0x4f, 0xe0, 0xb0),
    }
}

fn point(look: &Look, point: &Point) -> View {
    let state = look.state;
    let is_open = state.check().opened().is_some_and(|open| open.key == point.key);
    let fixed = state.is_fixed(&point.key);
    let level = if fixed { Level::Fine } else { point.level };
    let name = point.title.of(state.words());
    let word = look.t(if fixed { "Arreglado" } else { pc::word(level) });
    let head =
        Grid::new().columns([GridLength::Auto, GridLength::STAR]).column_spacing(12.0).children((
            Ellipse::new()
                .width(10.0)
                .height(10.0)
                .fill(color(level, look.dark))
                .vertical_alignment(VerticalAlignment::Center),
            StackPanel::new()
                .grid_column(1)
                .margin(Thickness::new(0.0, 8.0, 0.0, 8.0))
                .children((strong(name.clone()), quiet(word.clone()).font_size(12.0))),
        ));
    let key = point.key.clone();
    let now = is_open;
    Expander::new()
        .is_expanded(is_open)
        .on_is_expanded_changed(look.context.callback(move |open: bool| {
            if open == now {
                return Event::Nothing;
            }
            Event::State(Message::Check(CheckMessage::Open(key.clone(), open)))
        }))
        .automation_name(format!("{name}. {word}"))
        .header(head)
        .content(inside(look, point, fixed))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .into()
}

fn inside(look: &Look, point: &Point, fixed: bool) -> View {
    let state = look.state;
    let text = |text: String| {
        TextBlock::new().text(text).font_size(14.0).text_wrapping(TextWrapping::Wrap)
    };
    let said: Vec<String> = point.text.iter().map(|part| part.of(state.words())).collect();
    let mut parts = vec![KeyedView::new("text", text(said.join(" ")))];
    if let Some(why) = state.check().why(&point.key) {
        parts.push(KeyedView::new("why", quiet(why.to_string())));
    }
    if let Some(Fix::Steps(steps)) = &point.fix {
        let steps = steps.iter().enumerate().map(|(i, step)| {
            let row = Grid::new().columns([GridLength::Pixel(22.0), GridLength::STAR]).children((
                strong(format!("{}.", i + 1)),
                text(step.of(state.words())).grid_column(1),
            ));
            KeyedView::new(i.to_string(), row)
        });
        let steps = StackPanel::new().spacing(6.0).keyed_children(steps.collect::<Vec<_>>());
        parts.push(KeyedView::new("steps", steps));
    }
    let row = state.fix_row(&point.key);
    if let Some(problem) = row.and_then(|row| row.problem.as_ref()) {
        let problem = strong(look.t(problem));
        let problem = problem.automation_live_setting(AutomationLiveSetting::Assertive);
        parts.push(KeyedView::new("problem", problem));
    }
    if let Some(name) = point.fix.as_ref().and_then(button).filter(|_| !fixed) {
        let busy = row.is_some_and(|row| row.busy);
        let fix = Button::new()
            .style(if point.level == Level::Risk {
                ButtonStyle::Accent
            } else {
                ButtonStyle::Default
            })
            .automation_id(format!("fix-{}", point.key))
            .is_enabled(!busy)
            .on_click(does(look, CheckMessage::Fix(point.key.clone())))
            .content(look.t(name));
        let mut row = vec![KeyedView::new("fix", fix)];
        if busy {
            let ring = ProgressRing::new().is_active(true).width(20.0).height(20.0);
            row.push(KeyedView::new("busy", ring));
        }
        let across = StackPanel::new().orientation(Orientation::Horizontal).spacing(12.0);
        parts.push(KeyedView::new("fix", across.keyed_children(row)));
    }
    StackPanel::new().spacing(10.0).keyed_children(parts).into()
}

fn ai(look: &Look) -> View {
    let check = look.state.check();
    let mut parts = Vec::new();
    let who = if check.brain() == Some(Brain::Own) {
        look.state.with("Con {0} y tu clave.", &[look.state.settings().model.name()])
    } else {
        look.t("Gratis, con un límite por semana.")
    };
    let texts = StackPanel::new()
        .spacing(2.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(look.t("Pregúntale a la IA")).font_size(16.0), quiet(who)));
    let mut head = vec![KeyedView::new("texts", texts)];
    if !matches!(check.explained(), Some(Ok(_))) {
        let explain = Button::new()
            .automation_id("explain")
            .is_enabled(!check.is_busy())
            .on_click(does(look, CheckMessage::Explain))
            .content(look.t("Explícame el informe"))
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(i32::from(!look.narrow))
            .grid_row(i32::from(look.narrow));
        head.push(KeyedView::new("explain", explain));
    }
    let row = Grid::new().row_spacing(10.0).column_spacing(16.0);
    let row = if look.narrow {
        row.rows([GridLength::Auto, GridLength::Auto])
    } else {
        row.columns([GridLength::STAR, GridLength::Auto])
    };
    parts.push(KeyedView::new("head", row.keyed_children(head)));
    if check.is_explaining() {
        parts.push(KeyedView::new("explaining", thinking(look)));
    }
    if let Some(Err(why)) = check.explained() {
        parts.push(KeyedView::new("trouble", trouble(look, *why)));
    }
    for (i, talk) in check.talks().iter().enumerate() {
        parts.push(KeyedView::new(format!("talk {i}"), said(look, talk)));
    }
    parts.push(KeyedView::new("ask", ask(look)));
    parts.push(KeyedView::new("copy", other(look)));
    let mut last = Vec::new();
    if let Some(left) = check.left() {
        let numbers = [left.questions.to_string(), left.reports.to_string()];
        let text = look.state.with(
            "Te quedan esta semana: preguntas, {0}; informes, {1}.",
            &[&numbers[0], &numbers[1]],
        );
        last.push(KeyedView::new("left", quiet(text)));
    }
    last.push(KeyedView::new("wrong", quiet(look.t("La IA puede equivocarse. No cambia nada."))));
    let see = Button::new()
        .style(ButtonStyle::TextLink)
        .is_enabled(!check.is_busy())
        .on_click(does(look, CheckMessage::SeeSent))
        .content(look.t("Ver lo que se envía"))
        .horizontal_alignment(HorizontalAlignment::Left);
    last.push(KeyedView::new("see", see));
    parts.push(KeyedView::new("last", StackPanel::new().spacing(2.0).keyed_children(last)));
    card(StackPanel::new().spacing(12.0).keyed_children(parts))
        .padding(Thickness::new(18.0, 14.0, 18.0, 14.0))
        .into()
}

/// The report for the AI that the person already uses: it works without a server, a key or a limit.
fn other(look: &Look) -> View {
    let copy = Button::new()
        .automation_id("copy-report")
        .on_click(does(look, CheckMessage::Copy))
        .content(look.t(match look.state.check().copied() {
            Some(true) => "Copiado",
            Some(false) => "No se pudo",
            None => "Copiar para tu IA",
        }))
        .horizontal_alignment(HorizontalAlignment::Left);
    let where_to = quiet(look.t("Pégalo en ChatGPT, Gemini o Copilot. No lleva tu nombre."));
    StackPanel::new().spacing(4.0).children((copy, where_to)).into()
}

fn thinking(look: &Look) -> View {
    let text = quiet(look.t("Pensando… Puede tardar un minuto."))
        .automation_live_setting(AutomationLiveSetting::Polite);
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(10.0)
        .children((ProgressRing::new().is_active(true).width(18.0).height(18.0), text))
        .into()
}

fn trouble(look: &Look, why: Trouble) -> View {
    strong(look.t(why.why())).automation_live_setting(AutomationLiveSetting::Assertive).into()
}

fn said(look: &Look, talk: &Talk) -> View {
    let answer = match &talk.said {
        None => thinking(look),
        Some(Err(why)) => trouble(look, *why),
        Some(Ok(text)) => TextBlock::new()
            .text(text.clone())
            .font_size(14.0)
            .is_text_selection_enabled(true)
            .text_wrapping(TextWrapping::Wrap)
            .automation_live_setting(AutomationLiveSetting::Polite)
            .into(),
    };
    StackPanel::new().spacing(4.0).children((strong(talk.question.clone()), answer)).into()
}

fn ask(look: &Look) -> View {
    let check = look.state.check();
    let name = look.t("Tu pregunta");
    // this one says when Enter is pressed
    let write = AutoSuggestBox::new()
        .placeholder_text(look.t("¿Por qué me va lento un juego?"))
        .automation_name(name)
        .automation_id("question")
        .text(check.question())
        .on_text_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Check(CheckMessage::Typing(text.to_string())))
        }))
        .on_query_submitted(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Check(CheckMessage::Entered(text.to_string())))
        }));
    let send = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("ask")
        .on_click(does(look, CheckMessage::Ask))
        .content(look.t("Preguntar"))
        .grid_column(1);
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(8.0)
        .children((write, send))
        .into()
}

/// Until there is a server of ours, each person can add their own.
fn key(look: &Look) -> View {
    let check = look.state.check();
    let name = look.t("Clave de Claude");
    let refused = check.brain() == Some(Brain::Own) && !check.is_adding_key();
    let what =
        if refused { "Claude no acepta la clave guardada" } else { "Que una IA te lo explique" };
    let more = "Con tu clave de Claude. Cada pregunta la pagas tú, y cuesta céntimos. Se guarda cifrada en este PC.";
    let mut texts = vec![
        KeyedView::new("what", strong(look.t(what))),
        KeyedView::new("more", quiet(look.t(more))),
    ];
    if let Some(problem) = check.key_problem() {
        let problem = strong(look.t(problem));
        let problem = problem.automation_live_setting(AutomationLiveSetting::Assertive);
        texts.push(KeyedView::new("problem", problem));
    }
    let write = PasswordBox::new()
        .placeholder_text(name.clone())
        .automation_name(name)
        .automation_id("claude-key")
        .on_password_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Check(CheckMessage::Key(text.to_string().into())))
        }))
        .width((if look.room >= BESIDE { look.room * 0.5 } else { look.room }).min(494.0) - 34.0)
        .horizontal_alignment(HorizontalAlignment::Left);
    let save = Button::new()
        .style(ButtonStyle::Accent)
        .is_enabled(check.is_typing_key())
        .on_click(does(look, CheckMessage::SaveKey))
        .content(look.t("Guardar"));
    let get = Button::new()
        .on_click(does(look, CheckMessage::GetKey))
        .content(look.t("Conseguir mi clave"));
    let across = if look.narrow { Orientation::Vertical } else { Orientation::Horizontal };
    let mut buttons = vec![KeyedView::new("save", save), KeyedView::new("get", get)];
    if check.is_adding_key() {
        let no = Button::new().on_click(does(look, CheckMessage::NotNow));
        buttons.push(KeyedView::new("no", no.content(look.t("Ahora no"))));
    }
    let buttons = StackPanel::new().orientation(across).spacing(8.0).keyed_children(buttons);
    let mut parts = vec![
        KeyedView::new("texts", StackPanel::new().spacing(2.0).keyed_children(texts)),
        KeyedView::new("write", write),
        KeyedView::new("buttons", buttons),
    ];
    if check.report().is_some() {
        parts.push(KeyedView::new("copy", other(look)));
    }
    card(StackPanel::new().spacing(10.0).keyed_children(parts)).into()
}
