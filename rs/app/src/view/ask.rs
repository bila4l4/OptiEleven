//! The AI of the page that checks the PC: a talk about its report, or the key to have one.

use std::rc::Rc;

use optieleven_app::check::{Brain, CheckMessage, Talk};
use optieleven_app::edition::STORE;
use optieleven_app::state::{Message, OurPage};
use optieleven_core::check::ai::Trouble;
use windows_reactor::*;

use super::shell::Event;
use super::{DRAWING, Look, beside, card, quiet, strong};

/// The edges of the card.
const EDGE: f64 = 16.0;
/// The questions that are one click away, until there is a talk.
const FIRST: [&str; 2] = ["¿Qué arreglo primero?", "¿Por qué me va lento un juego?"];

fn does(look: &Look, message: CheckMessage) -> Callback<()> {
    look.does(Message::Check(message))
}

/// What goes beside the points, or under them. `None`: there is nothing to ask about.
pub fn talk(look: &Look, width: f64) -> Option<KeyedView> {
    let check = look.state.check();
    let has_points = check.report().is_some_and(|report| !report.points.is_empty());
    if !has_points && !check.is_adding_key() {
        return None;
    }
    if check.wants_key() {
        return Some(KeyedView::new("key", key(look, width)));
    }
    check.brain().map(|_| KeyedView::new("ai", ai(look, width)))
}

fn head(name: String, more: String) -> View {
    let name =
        strong(name).font_size(16.0).automation_heading_level(AutomationHeadingLevel::Level2);
    beside("magic_wand", DRAWING, StackPanel::new().children((name, quiet(more)))).into()
}

fn framed(parts: Vec<KeyedView>) -> View {
    card(StackPanel::new().spacing(12.0).keyed_children(parts))
        .padding(Thickness::uniform(EDGE))
        .vertical_alignment(VerticalAlignment::Top)
        .into()
}

fn ai(look: &Look, width: f64) -> View {
    let check = look.state.check();
    let who = if check.brain() == Some(Brain::Own) {
        look.state.with("Con {0} y tu clave.", &[look.state.settings().model.name()])
    } else {
        look.t("Gratis, con un límite por semana.")
    };
    let mut parts = vec![KeyedView::new("head", head(look.t("Pregúntale a la IA"), who))];
    // what is said never gets to the other side
    let most = (width - 2.0 * EDGE - 2.0) * 0.92;
    let explained = matches!(check.explained(), Some(Ok(_)));
    if !explained && !check.is_explaining() {
        let explain = Button::new()
            .automation_id("explain")
            .is_enabled(!check.is_busy())
            .on_click(does(look, CheckMessage::Explain))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .content(strong(look.t("Explícame el informe")).foreground(ThemeBrush::AccentText));
        parts.push(KeyedView::new("explain", explain));
    }
    if check.is_explaining() {
        parts.push(KeyedView::new("explaining", theirs(look, most, thinking(look, most))));
    }
    match check.explained() {
        Some(Ok(answer)) if !answer.summary.is_empty() => {
            let said = theirs(look, most, answer_of(&answer.summary));
            parts.push(KeyedView::new("explained", said));
        }
        Some(Err(why)) => {
            parts.push(KeyedView::new("trouble", theirs(look, most, trouble(look, *why))));
        }
        _ => {}
    }
    for (i, talk) in check.talks().iter().enumerate() {
        parts.push(KeyedView::new(format!("mine {i}"), mine(look, most, &talk.question)));
        parts.push(KeyedView::new(
            format!("theirs {i}"),
            theirs(look, most, said(look, talk, most)),
        ));
    }
    if check.talks().is_empty() && !check.is_busy() {
        let round =
            || ResourceOverrides::new().set("ControlCornerRadius", CornerRadius::from(16.0));
        let chips = FIRST.into_iter().map(|question| {
            let question = look.t(question);
            let text = TextBlock::new()
                .text(question.clone())
                .font_size(13.0)
                .text_wrapping(TextWrapping::Wrap);
            let chip = Button::new()
                .resource_overrides(round())
                .padding(Thickness::new(12.0, 4.0, 12.0, 6.0))
                .on_click(does(look, CheckMessage::Entered(question.clone())))
                .content(text);
            KeyedView::new(question, chip)
        });
        let chips = StackPanel::new().spacing(6.0).keyed_children(chips.collect::<Vec<_>>());
        parts.push(KeyedView::new("first", chips));
    }
    parts.push(KeyedView::new("ask", ask(look)));
    parts.push(KeyedView::new("small", small(look)));
    parts.push(KeyedView::new("line", line()));
    parts.push(KeyedView::new("copy", other(look)));
    framed(parts)
}

fn line() -> Border {
    Border::new().height(1.0).background(ThemeBrush::CardStroke)
}

/// What is left of the week, and where to see what went out.
fn small(look: &Look) -> View {
    let check = look.state.check();
    let text = |text: String| quiet(text).font_size(12.0);
    let mut lines = Vec::new();
    if let Some(left) = check.left() {
        let numbers = [left.questions.to_string(), left.reports.to_string()];
        let left = look.state.with(
            "Te quedan esta semana: preguntas, {0}; informes, {1}.",
            &[&numbers[0], &numbers[1]],
        );
        lines.push(KeyedView::new("left", text(left)));
    }
    let wrong = text(look.t("La IA puede equivocarse. No cambia nada."));
    lines.push(KeyedView::new("wrong", wrong));
    let link = |text: &str, message: Message| {
        Button::new()
            .style(ButtonStyle::TextLink)
            .is_enabled(!check.is_busy())
            .on_click(look.does(message))
            // its letters start where the others do
            .padding(Thickness::new(4.0, 2.0, 4.0, 3.0))
            .margin(Thickness::new(-5.0, 0.0, 0.0, 0.0))
            .content(TextBlock::new().text(look.t(text)).font_size(12.0))
            .horizontal_alignment(HorizontalAlignment::Left)
    };
    if look.state.has_sent() {
        let see = link("Ver lo que se envió", Message::Check(CheckMessage::SeeSent));
        lines.push(KeyedView::new("see", see));
    }
    if STORE {
        let bad = link("Avisar de una mala respuesta", Message::Browse(OurPage::BadAnswer));
        lines.push(KeyedView::new("bad", bad));
    }
    StackPanel::new().spacing(2.0).keyed_children(lines).into()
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
        .margin(Thickness::new(0.0, 6.0, 0.0, 0.0))
        .horizontal_alignment(HorizontalAlignment::Left);
    let what = strong(look.t("¿Ya usas otra IA?"));
    let where_to = quiet(look.t("Pégalo en ChatGPT, Gemini o Copilot. No lleva tu nombre."));
    StackPanel::new().spacing(2.0).children((what, where_to, copy)).into()
}

/// What the person asked, at the end of the line.
fn mine(look: &Look, most: f64, question: &str) -> View {
    let (back, ink) = if look.dark {
        (Color::rgb(0x1d, 0x5f, 0x57), Color::rgb(255, 255, 255))
    } else {
        (Color::rgb(0xd3, 0xee, 0xe9), Color::rgb(0x06, 0x33, 0x2e))
    };
    let text = TextBlock::new()
        .text(question)
        .font_size(14.0)
        .foreground(ink)
        .text_wrapping(TextWrapping::Wrap);
    Border::new()
        .background(back)
        .corner_radius(CornerRadius::new(12.0, 12.0, 3.0, 12.0))
        .padding(Thickness::new(12.0, 7.0, 12.0, 8.0))
        .max_width(most)
        .horizontal_alignment(HorizontalAlignment::Right)
        .content(text)
        .into()
}

fn theirs(look: &Look, most: f64, content: View) -> View {
    let tone = if look.dark { 255 } else { 0 };
    Border::new()
        .background(Color::argb(if look.dark { 18 } else { 11 }, tone, tone, tone))
        .corner_radius(CornerRadius::new(12.0, 12.0, 12.0, 3.0))
        .padding(Thickness::new(12.0, 8.0, 12.0, 9.0))
        .max_width(most)
        .horizontal_alignment(HorizontalAlignment::Left)
        .content(content)
        .into()
}

fn answer_of(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(14.0)
        .is_text_selection_enabled(true)
        .text_wrapping(TextWrapping::Wrap)
        .automation_live_setting(AutomationLiveSetting::Polite)
        .into()
}

/// A drawing of the letters of Windows or a ring, and a text that takes what is left.
fn with_sign(sign: impl Into<View>, text: TextBlock) -> View {
    let sign = Border::new().vertical_alignment(VerticalAlignment::Center).content(sign);
    Grid::new()
        .columns([GridLength::Auto, GridLength::Auto])
        .column_spacing(10.0)
        .children((sign, text.grid_column(1)))
        .into()
}

fn thinking(look: &Look, most: f64) -> View {
    let text = quiet(look.t("Pensando… Puede tardar un minuto."))
        // the edges of what it says, the ring and its space
        .max_width(most - 24.0 - 26.0)
        .automation_live_setting(AutomationLiveSetting::Polite);
    with_sign(ProgressRing::new().is_active(true).width(16.0).height(16.0), text)
}

fn trouble(look: &Look, why: Trouble) -> View {
    strong(look.t(why.why())).automation_live_setting(AutomationLiveSetting::Assertive).into()
}

fn said(look: &Look, talk: &Talk, most: f64) -> View {
    match &talk.said {
        None => thinking(look, most),
        Some(Err(why)) => trouble(look, *why),
        Some(Ok(text)) => answer_of(text),
    }
}

fn ask(look: &Look) -> View {
    let check = look.state.check();
    let name = look.t("Tu pregunta");
    // this one says when Enter is pressed
    let write = AutoSuggestBox::new()
        .placeholder_text(look.t("Escribe tu pregunta"))
        .automation_name(name)
        .automation_id("question")
        .text(check.question())
        .on_text_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Check(CheckMessage::Typing(text.to_string())))
        }))
        .on_query_submitted(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Check(CheckMessage::Entered(text.to_string())))
        }));
    let name = look.t("Preguntar");
    let send = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("ask")
        .automation_name(name.clone())
        .on_click(does(look, CheckMessage::Ask))
        .padding(Thickness::new(10.0, 0.0, 10.0, 0.0))
        .vertical_alignment(VerticalAlignment::Stretch)
        // upwards, which is the same in the languages that go the other way
        .content(FontIcon::new().glyph("\u{E74A}").font_size(14.0))
        .grid_column(1)
        .tooltip(name);
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(6.0)
        .children((write, send))
        .into()
}

/// Until there is a server of ours, each person can add their own.
fn key(look: &Look, width: f64) -> View {
    let check = look.state.check();
    let name = look.t("Clave de Claude");
    let refused = check.brain() == Some(Brain::Own) && !check.is_adding_key();
    let what =
        if refused { "Claude no acepta la clave guardada" } else { "Que una IA te lo explique" };
    let more = "Con tu clave de Claude. Cada pregunta la pagas tú, y cuesta céntimos. Se guarda cifrada en este PC.";
    let mut parts = vec![KeyedView::new("head", head(look.t(what), look.t(more)))];
    if let Some(problem) = check.key_problem() {
        let problem = strong(look.t(problem));
        let problem = problem.automation_live_setting(AutomationLiveSetting::Assertive);
        parts.push(KeyedView::new("problem", problem));
    }
    let write = PasswordBox::new()
        .placeholder_text(name.clone())
        .automation_name(name)
        .automation_id("claude-key")
        .on_password_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Check(CheckMessage::Key(text.to_string().into())))
        }))
        .width((width - 2.0 * EDGE - 2.0).min(460.0))
        .horizontal_alignment(HorizontalAlignment::Left);
    parts.push(KeyedView::new("write", write));
    let save = Button::new()
        .style(ButtonStyle::Accent)
        .is_enabled(check.is_typing_key())
        .on_click(does(look, CheckMessage::SaveKey))
        .content(look.t("Guardar"));
    let get = Button::new()
        .on_click(does(look, CheckMessage::GetKey))
        .content(look.t("Conseguir mi clave"));
    let mut buttons = vec![KeyedView::new("save", save), KeyedView::new("get", get)];
    if check.is_adding_key() {
        let no = Button::new().on_click(does(look, CheckMessage::NotNow));
        buttons.push(KeyedView::new("no", no.content(look.t("Ahora no"))));
    }
    // three of them do not fit in the column
    let across = if width < 440.0 { Orientation::Vertical } else { Orientation::Horizontal };
    let buttons = StackPanel::new().orientation(across).spacing(8.0).keyed_children(buttons);
    parts.push(KeyedView::new("buttons", buttons));
    if check.report().is_some() {
        parts.push(KeyedView::new("line", line()));
        parts.push(KeyedView::new("copy", other(look)));
    }
    framed(parts)
}
