//! The page that checks a file: where it is dropped, the answer and what it is made of.

use std::path::PathBuf;
use std::rc::Rc;

use optieleven_app::drawing::ring;
use optieleven_app::files::{Asked, Checked, FileMessage, trouble, word};
use optieleven_app::state::Message;
use optieleven_core::files::answer::{Defender, Signature, Word};
use windows_reactor::*;

use super::shell::Event;
use super::{Look, art, beside, card, page_head, parts_of, quiet, strong};

pub fn page(look: &Look) -> View {
    let files = look.state.files();
    let mut parts = vec![
        KeyedView::new("title", page_head(look)),
        KeyedView::new("tabs", parts_of(look)),
        KeyedView::new("place", place(look)),
    ];
    if let Some(problem) = files.problem() {
        let text =
            strong(look.t(problem)).automation_live_setting(AutomationLiveSetting::Assertive);
        parts.push(KeyedView::new("problem", card(text)));
    }
    if let Some(checked) = files.checked() {
        parts.push(KeyedView::new("answer", answer(look, checked)));
        parts.push(KeyedView::new("facts", facts(look, checked)));
        parts.push(KeyedView::new("buttons", buttons(look, checked)));
    }
    if look.state.offers_key() {
        parts.push(KeyedView::new("key", key(look)));
    }
    parts.push(KeyedView::new("link", link(look)));
    let source = look.t("Datos de antivirus: VirusTotal. No sustituye a tu antivirus.");
    parts.push(KeyedView::new("source", quiet(source)));
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn does(look: &Look, message: FileMessage) -> Callback<()> {
    look.does(Message::Files(message))
}

/// The whole page takes the files, not only the place that says so.
pub fn takes_files(look: &Look, page: Grid) -> View {
    let check = DragDropAction::new(DragDropOperation::Copy).caption(look.t("Comprobar"));
    Border::new()
        // without a colour, the empty parts would not feel the mouse
        .background(Color::argb(0, 0, 0, 0))
        .content(page)
        .drop_policy(DragDropPolicy::new().storage_items(check))
        .on_drag_enter(look.context.callback(|kind| Event::Over(kind == DragKind::StorageItems)))
        .on_drag_leave(look.context.message(Event::Over(false)))
        .on_drop(look.context.callback(|dropped| match dropped {
            DroppedData::StorageItems(items) => {
                let paths = items.into_iter().map(|item| PathBuf::from(item.path));
                // what has no path is inside a phone or a page, and cannot be read
                let paths = paths.filter(|path| path.is_absolute()).collect();
                Event::Dropped(paths)
            }
            _ => Event::Over(false),
        }))
        .into()
}

fn place(look: &Look) -> View {
    let files = look.state.files();
    let more = if files.has_key() == Some(true) {
        "Se envía su huella a VirusTotal, nunca el archivo."
    } else {
        "Se mira en este PC. No se envía nada."
    };
    let mut texts = vec![
        KeyedView::new("what", strong(look.t("Suelta aquí un archivo")).font_size(18.0)),
        KeyedView::new("more", quiet(look.t(more))),
    ];
    if files.only_first() {
        texts.push(KeyedView::new("one", quiet(look.t("Se mira solo uno cada vez: el primero."))));
    }
    let texts = StackPanel::new()
        .spacing(2.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
    let size = if files.checked().is_some() || look.narrow { 40.0 } else { 72.0 };
    let texts = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(18.0)
        .children((art("page", size), texts.grid_column(1)));
    let choose = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("choose-file")
        .on_click(does(look, FileMessage::Choose))
        .content(look.t("Elegir archivo"))
        .vertical_alignment(VerticalAlignment::Center);
    let room = Thickness::uniform(if files.checked().is_some() { 16.0 } else { 28.0 });
    let brush = if look.over { ThemeBrush::Accent } else { ThemeBrush::CardStroke };
    let row = Grid::new().row_spacing(12.0).column_spacing(16.0);
    let row = if look.narrow {
        row.rows([GridLength::Auto, GridLength::Auto])
            .children((texts, choose.grid_row(1).horizontal_alignment(HorizontalAlignment::Left)))
    } else {
        row.columns([GridLength::STAR, GridLength::Auto]).children((texts, choose.grid_column(1)))
    };
    card(row)
        .padding(room)
        .border_brush(brush)
        .border_thickness(if look.over { 2.0 } else { 1.0 })
        .into()
}

/// The colour of the card and the one of what is written on it.
fn colors(word: Option<Word>, dark: bool) -> [(u8, u8, u8); 2] {
    match (word, dark) {
        (Some(Word::Safe), false) => [(0x0b, 0x76, 0x6c), (255, 255, 255)],
        (Some(Word::Safe), true) => [(0x0e, 0x57, 0x50), (255, 255, 255)],
        (Some(Word::ProbablySafe), false) => [(0xcd, 0xeb, 0xe5), (0x06, 0x30, 0x2c)],
        (Some(Word::ProbablySafe), true) => [(0x1f, 0x45, 0x41), (0xe9, 0xff, 0xfb)],
        (Some(Word::Suspicious), false) => [(0xff, 0xcf, 0x5c), (0x2b, 0x1c, 0x00)],
        (Some(Word::Suspicious), true) => [(0x7a, 0x56, 0x00), (255, 255, 255)],
        (Some(Word::Dangerous), false) => [(0xb3, 0x26, 0x1e), (255, 255, 255)],
        (Some(Word::Dangerous), true) => [(0x8e, 0x1f, 0x19), (255, 255, 255)],
        (None, false) => [(0xe4, 0xec, 0xea), (0x1c, 0x24, 0x23)],
        (None, true) => [(0x33, 0x3b, 0x39), (0xf2, 0xf5, 0xf4)],
    }
}

fn answer(look: &Look, checked: &Checked) -> View {
    let found = checked.answer();
    let [(r, g, b), ink] = colors(found.map(|found| found.word), look.dark);
    let ink_color = Color::rgb(ink.0, ink.1, ink.2);
    let write = |text: String, size: f64| {
        TextBlock::new()
            .text(text)
            .font_size(size)
            .foreground(ink_color)
            .text_wrapping(TextWrapping::Wrap)
    };
    let engines = match checked.asked {
        Some(Asked::Known(known)) => Some((known.flagged, known.asked)),
        _ => None,
    };
    let side = if look.narrow { 170.0 } else { 220.0 };
    let dots = ring(engines, &format!("#{:02x}{:02x}{:02x}", ink.0, ink.1, ink.2));
    let dots = Image::new().source_svg(EncodedImage::new(dots.into_bytes()));
    let inside: View = match found {
        Some(found) => StackPanel::new()
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .children((
                write(found.points.to_string(), side / 4.0)
                    .font_family("Segoe UI Variable Display")
                    .font_weight(FontWeight::SEMI_BOLD)
                    .horizontal_alignment(HorizontalAlignment::Center),
                write(look.t("de 100"), 14.0).horizontal_alignment(HorizontalAlignment::Center),
            ))
            .into(),
        None => ProgressRing::new()
            .is_active(true)
            .width(48.0)
            .height(48.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
    };
    let circle = Grid::new().width(side).height(side).children((dots, inside));
    let (head, why) = match found {
        Some(found) => {
            let (text, inside) = checked.reason(found);
            let inside: Vec<&str> = inside.iter().map(String::as_str).collect();
            (look.t(word(found.word)), look.state.with(text, &inside))
        }
        None => (look.t("Mirando…"), String::new()),
    };
    let texts =
        StackPanel::new().spacing(6.0).vertical_alignment(VerticalAlignment::Center).children((
            write(checked.shown(), 14.0)
                .max_lines(2)
                .text_trimming(TextTrimming::CharacterEllipsis),
            write(head, if look.narrow { 26.0 } else { 34.0 })
                .font_family("Segoe UI Variable Display")
                .font_weight(FontWeight::SEMI_BOLD)
                .automation_live_setting(AutomationLiveSetting::Polite),
            write(why, 16.0),
        ));
    let both = Grid::new().column_spacing(30.0).row_spacing(14.0);
    let both = if look.narrow {
        both.rows([GridLength::Auto, GridLength::Auto]).children((circle, texts.grid_row(1)))
    } else {
        both.columns([GridLength::Auto, GridLength::STAR]).children((circle, texts.grid_column(1)))
    };
    Border::new()
        .background(Color::rgb(r, g, b))
        .corner_radius(8.0)
        .padding(if look.narrow { 18.0 } else { 24.0 })
        .content(both)
        .into()
}

/// What each part has said, with few words. The ones that are not in have three dots.
fn facts(look: &Look, checked: &Checked) -> View {
    let waiting = || "…".to_string();
    let engines = match &checked.asked {
        None => waiting(),
        Some(Asked::Known(known)) if known.flagged == 1 => {
            look.state.with("{0} de {1} lo marca", &["1", &known.asked.to_string()])
        }
        Some(Asked::Known(known)) => {
            let numbers = [known.flagged.to_string(), known.asked.to_string()];
            look.state.with("{0} de {1} lo marcan", &[&numbers[0], &numbers[1]])
        }
        Some(Asked::Unknown) => look.t("VirusTotal no lo conoce"),
        Some(Asked::NoKey) => look.t("Sin datos"),
        Some(Asked::Trouble(why)) => look.t(trouble(*why)),
    };
    let defender = match &checked.defender {
        None => waiting(),
        Some(Defender::Clean) => look.t("Sin amenazas"),
        Some(Defender::Threat(Some(name))) => name.clone(),
        Some(Defender::Threat(None)) => look.t("Ha encontrado una amenaza"),
        Some(Defender::Off) => look.t("No es el antivirus de este PC"),
        Some(Defender::Failed) => look.t("No ha podido mirarlo"),
    };
    let signature = match checked.signed.as_ref().map(|signed| &signed.signature) {
        None => waiting(),
        Some(Signature::Valid(who)) => who.clone(),
        Some(Signature::None) => look.t("No tiene"),
        Some(Signature::Changed) => look.t("Rota: el archivo ha cambiado"),
        Some(Signature::Withdrawn) => look.t("Retirada"),
        Some(Signature::Unknown) => look.t("Windows no conoce a quien lo firma"),
    };
    let from = match (&checked.signed, checked.origin()) {
        (None, _) => waiting(),
        (_, None) => look.t("No se sabe"),
        (_, Some(origin)) => match &origin.host {
            Some(host) => host.clone(),
            None if origin.is_internet() => look.t("Internet"),
            None => look.t("Tu red"),
        },
    };
    let all = [
        ("Antivirus", engines),
        ("Microsoft Defender", defender),
        ("Firma", signature),
        ("Viene de", from),
    ];
    let across = if look.room >= 700.0 { 4 } else { 2 };
    let cells = all.into_iter().enumerate().map(|(i, (name, value))| {
        let cell = StackPanel::new()
            .spacing(2.0)
            .children((quiet(look.t(name)), strong(value)))
            .grid_column(i as i32 % across)
            .grid_row(i as i32 / across);
        KeyedView::new(name, cell)
    });
    let cells: Vec<_> = cells.collect();
    card(
        Grid::new()
            .columns(vec![GridLength::STAR; across as usize])
            .rows(vec![GridLength::Auto; 4 / across as usize])
            .column_spacing(18.0)
            .row_spacing(12.0)
            .keyed_children(cells),
    )
    .padding(Thickness::new(18.0, 14.0, 18.0, 14.0))
    .into()
}

fn buttons(look: &Look, checked: &Checked) -> View {
    let button =
        |name: &str, message| Button::new().on_click(does(look, message)).content(look.t(name));
    let mut all =
        vec![KeyedView::new("folder", button("Ver en su carpeta", FileMessage::ShowInFolder))];
    if matches!(checked.asked, Some(Asked::Known(_))) {
        let see = button("Ver en VirusTotal", FileMessage::SeeInVirusTotal);
        all.push(KeyedView::new("page", see));
    }
    let failed = matches!(checked.asked, Some(Asked::Trouble(_) | Asked::NoKey));
    if failed && checked.seen.is_some() && look.state.files().has_key() == Some(true) {
        let again = button("Preguntar otra vez", FileMessage::AskAgain);
        all.push(KeyedView::new("again", again));
    }
    let across = if look.narrow { Orientation::Vertical } else { Orientation::Horizontal };
    StackPanel::new().orientation(across).spacing(8.0).keyed_children(all).into()
}

/// Until there is a server of ours, each person can add their own.
fn key(look: &Look) -> View {
    let files = look.state.files();
    let name = look.t("Clave de VirusTotal");
    let mut texts = vec![
        KeyedView::new("what", strong(look.t("Pregunta también a unos 70 antivirus"))),
        KeyedView::new(
            "more",
            quiet(look.t(
                "Con una clave gratuita de VirusTotal, solo para uso personal. Se guarda cifrada en este PC.",
            )),
        ),
    ];
    if let Some(problem) = files.key_problem() {
        let problem =
            strong(look.t(problem)).automation_live_setting(AutomationLiveSetting::Assertive);
        texts.push(KeyedView::new("problem", problem));
    }
    let write = PasswordBox::new()
        .placeholder_text(name.clone())
        .automation_name(name)
        .automation_id("virustotal-key")
        .on_password_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Files(FileMessage::Typed(text.to_string().into())))
        }))
        .width(look.room.min(460.0) - if look.narrow { 34.0 } else { 0.0 })
        .horizontal_alignment(HorizontalAlignment::Left);
    let save = Button::new()
        .style(ButtonStyle::Accent)
        .is_enabled(files.is_typing())
        .on_click(does(look, FileMessage::SaveKey))
        .content(look.t("Guardar"));
    let get = Button::new()
        .on_click(does(look, FileMessage::GetKey))
        .content(look.t("Conseguir mi clave"));
    let no = Button::new().on_click(does(look, FileMessage::NotNow)).content(look.t("Ahora no"));
    let across = if look.narrow { Orientation::Vertical } else { Orientation::Horizontal };
    let buttons = StackPanel::new().orientation(across).spacing(8.0).children((save, get, no));
    card(StackPanel::new().spacing(10.0).children((
        StackPanel::new().spacing(2.0).keyed_children(texts),
        write,
        buttons,
    )))
    .into()
}

fn link(look: &Look) -> View {
    let files = look.state.files();
    let name = look.t("Enlace, web o IP");
    let write = TextBox::new()
        .placeholder_text(name.clone())
        .automation_name(name)
        .automation_id("link")
        .text(files.link())
        .on_text_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Files(FileMessage::Link(text.to_string())))
        }));
    let search = Button::new()
        .is_enabled(!files.link().trim().is_empty())
        .on_click(does(look, FileMessage::SearchLink))
        .content(look.t("Buscar"))
        .grid_column(1);
    let texts = StackPanel::new().spacing(1.0).children((
        strong(look.t("¿Es un enlace?")),
        quiet(look.t("Se abre en tu navegador, en la web de VirusTotal.")),
    ));
    let mut parts = vec![
        KeyedView::new("what", beside("link", texts)),
        KeyedView::new(
            "row",
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(8.0)
                .margin(Thickness::new(0.0, 10.0, 0.0, 0.0))
                .children((write, search)),
        ),
    ];
    let warning = if files.link_problem() {
        Some("Eso no es un enlace.")
    } else if files.link_is_private() {
        Some(
            "Lo que va detrás de ? puede ser privado, y VirusTotal es público. Bórralo si no hace falta.",
        )
    } else {
        None
    };
    if let Some(warning) = warning {
        let warning = quiet(look.t(warning)).automation_live_setting(AutomationLiveSetting::Polite);
        parts.push(KeyedView::new("warning", warning));
    }
    card(StackPanel::new().spacing(2.0).keyed_children(parts)).into()
}
