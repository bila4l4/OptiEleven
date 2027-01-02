//! Settings: how the window looks and its language.

use optieleven_app::check::{Brain, CheckMessage};
use optieleven_app::edition::STORE;
use optieleven_app::files::FileMessage;
use optieleven_app::games::GameMessage;
use optieleven_app::profile::{ProfileMessage, Restore};
use optieleven_app::state::{Accent, Message, OurPage, Row, Theme};
use optieleven_app::tray::TrayMessage;
use optieleven_app::updates::{Around, News, UpdateMessage};
use optieleven_core::check::ai::Model;
use optieleven_core::words::{LANGUAGE_NAMES, LANGUAGES};
use windows_reactor::*;

use super::optimize::end;
use super::shell::Event;
use super::{DRAWING, Look, beside, page_head, quiet, slot, strong, together};

const THEMES: [(Theme, &str); 3] =
    [(Theme::System, "Como Windows"), (Theme::Light, "Claro"), (Theme::Dark, "Oscuro")];
const ACCENTS: [(Accent, &str); 2] =
    [(Accent::Ours, "Verde de OptiEleven"), (Accent::Windows, "El de Windows")];

pub fn page(look: &Look) -> View {
    let settings = look.state.settings();
    let themes = THEMES.map(|(_, name)| look.t(name)).to_vec();
    let theme = THEMES.iter().position(|(theme, _)| *theme == settings.theme);
    let accents = ACCENTS.map(|(_, name)| look.t(name)).to_vec();
    let accent = ACCENTS.iter().position(|(accent, _)| *accent == settings.accent);
    let languages = LANGUAGE_NAMES.map(str::to_string).to_vec();
    let language = LANGUAGES.iter().position(|code| *code == look.state.words().language());
    let looks = rows([
        choice(look, "palette", ["Tema", "Claro u oscuro."], themes, theme, |i| {
            Message::Theme(THEMES[i].0)
        }),
        choice(
            look,
            "swatches",
            ["Color", "Se ve la próxima vez que abras OptiEleven."],
            accents,
            accent,
            |i| Message::Accent(ACCENTS[i].0),
        ),
        choice(look, "globe", ["Idioma", "Cambia al momento."], languages, language, |i| {
            Message::Language(LANGUAGES[i].into())
        }),
    ]);
    let internet =
        part(look, "Internet", rows([steam(look), virustotal(look), claude(look), ai(look)]));
    let copies = part(look, "Copias", rows([point(look), profile(look), folder(look)]));
    let mut icon =
        vec![KeyedView::new("small", small(look)), KeyedView::new("bar", super::tools::bar(look))];
    icon.extend(super::tools::meter(look));
    icon.extend([
        KeyedView::new("keys", keys(look)),
        KeyedView::new("low-memory", low_memory(look)),
        KeyedView::new("starts", starts(look)),
    ]);
    let icon = part(look, "Siempre a mano", together(icon));
    let mut parts = vec![KeyedView::new("version", version(look))];
    if let Some(around) = look.state.updates().around() {
        parts.push(KeyedView::new("updates", updates(look, around)));
        if around.installed {
            parts.push(KeyedView::new("asks", asks(look, around)));
        }
    }
    parts.push(KeyedView::new("opinion", ours(look, OurPage::Opinions)));
    let page = if STORE { OurPage::Privacy } else { OurPage::Project };
    parts.push(KeyedView::new("project", ours(look, page)));
    let own = part(look, "OptiEleven", together(parts));
    if STORE {
        let all = (page_head(look), looks, icon, internet, own);
        return StackPanel::new().spacing(16.0).children(all).into();
    }
    let advanced = part(look, "Avanzado", rows([details(look)]));
    StackPanel::new()
        .spacing(16.0)
        .children((page_head(look), looks, icon, internet, copies, own, advanced))
        .into()
}

/// The ones that are always there.
fn rows(all: impl IntoIterator<Item = View>) -> Border {
    together(all.into_iter().enumerate().map(|(i, row)| KeyedView::new(i.to_string(), row)))
}

/// Rows with a name over them.
fn part(look: &Look, name: &str, rows: Border) -> StackPanel {
    StackPanel::new().spacing(6.0).children((heading(look, name), rows))
}

fn heading(look: &Look, name: &str) -> TextBlock {
    strong(look.t(name))
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .margin(Thickness::new(0.0, 6.0, 0.0, 2.0))
}

/// A name, what it is, and what there is to press.
fn line(look: &Look, drawing: &str, name: &str, more: String, end: impl Into<View>) -> View {
    line_named(drawing, look.t(name), more, end)
}

/// The same, with the name already in its language.
pub fn line_named(drawing: &str, name: String, more: String, end: impl Into<View>) -> View {
    let mut texts = vec![KeyedView::new("name", strong(name))];
    if !more.is_empty() {
        texts.push(KeyedView::new("more", quiet(more)));
    }
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .keyed_children(texts);
    let texts = beside(drawing, DRAWING, texts);
    let end =
        Border::new().vertical_alignment(VerticalAlignment::Center).grid_column(1).content(end);
    slot(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, end)),
    )
    .into()
}

fn point(look: &Look) -> View {
    let (more, word) = match look.state.point() {
        Restore::None => (look.t("Una copia del sistema a la que volver si algo sale mal."), ""),
        Restore::Making => (look.t("Puede tardar un minuto."), "Creando…"),
        Restore::Made => (look.t("Creado. Está en Restaurar sistema, de Windows."), ""),
        Restore::Failed(why) => (look.state.with("No se pudo: {0}", &[why]), ""),
    };
    let is_making = *look.state.point() == Restore::Making;
    let row = Row { busy: is_making, ..Row::default() };
    let button = (!is_making).then(|| {
        let button = Button::new()
            .automation_id("point")
            .on_click(look.does(Message::Point))
            .content(look.t("Crear punto"));
        KeyedView::new("button", button)
    });
    let word = if word.is_empty() { String::new() } else { look.t(word) };
    line(look, "alarm_clock", "Punto de restauración", more, end(&row, word, button))
}

fn profile(look: &Look) -> View {
    let button = |id: &'static str, word: &str, message: ProfileMessage| {
        let does = look.does(Message::Profile(message));
        KeyedView::new(id, Button::new().automation_id(id).on_click(does).content(look.t(word)))
    };
    let across = if look.narrow { Orientation::Vertical } else { Orientation::Horizontal };
    let buttons = StackPanel::new().orientation(across).spacing(8.0).keyed_children([
        button("profile-save", "Guardar", ProfileMessage::Save),
        button("profile-load", "Cargar", ProfileMessage::Load),
    ]);
    let more = look.t("Tus ajustes activados, en un archivo para otro PC o un Windows nuevo.");
    line(look, "page", "Perfil", more, buttons)
}

fn folder(look: &Look) -> View {
    let button = Button::new()
        .automation_id("folder")
        .on_click(look.does(Message::Profile(ProfileMessage::Folder)))
        .content(look.t("Abrir carpeta"));
    line(look, "folder", "Carpeta de OptiEleven", look.t("Tus preferencias y tus medidas."), button)
}

/// A page of the project, that opens in the browser.
fn ours(look: &Look, page: OurPage) -> View {
    let (drawing, id, name, more) = match page {
        OurPage::Opinions => ("chat", "opinion", "Dar tu opinión", "Qué te gusta y qué falta."),
        OurPage::Project => {
            ("code", "project", "Ver el proyecto en GitHub", "El código y las versiones.")
        }
        OurPage::Privacy | OurPage::BadAnswer => {
            ("lock", "privacy", "Privacidad", "Qué sale de tu PC y qué no.")
        }
    };
    let button = Button::new()
        .automation_id(id)
        .automation_name(look.t(name))
        .on_click(look.does(Message::Browse(page)))
        .content(look.t("Abrir"))
        .tooltip(look.t("Se abre en el navegador."));
    line(look, drawing, name, look.t(more), button)
}

fn version(look: &Look) -> View {
    if STORE {
        let name = look.state.with("Versión {0}", &[env!("CARGO_PKG_VERSION")]);
        return line_named("gift", name, look.t("La actualiza Microsoft Store."), Border::new());
    }
    let updates = look.state.updates();
    let around = updates.around();
    let version = around.map_or(env!("CARGO_PKG_VERSION"), |around| around.version.as_str());
    let name = look.state.with("Versión {0}", &[version]);
    let more = match updates.news() {
        _ if !updates.is_seen() => String::new(),
        News::Quiet | News::Looking => look.t("Buscando…"),
        News::Newest => look.t("Tienes la más nueva."),
        News::There(new) => look.state.with("Hay una versión nueva: OptiEleven {0}", &[new]),
        News::Bringing(new, percent) => {
            look.state.with("Descargando OptiEleven {0}: {1} %", &[new, &percent.to_string()])
        }
        News::Waits(new) => look.state.with("OptiEleven {0} entra al cerrar la ventana.", &[new]),
        News::Failed(why) => look.t(why),
    };
    let press = |word: &str, message| {
        let does = look.does(Message::Updates(message));
        let button = Button::new().automation_id("version").on_click(does).content(look.t(word));
        KeyedView::new("button", button)
    };
    let button = match updates.news() {
        News::Looking => None,
        News::Bringing(..) if updates.is_seen() => None,
        News::There(_) => Some(press("Actualizar", UpdateMessage::Bring)),
        News::Waits(_) => Some(press("Reiniciar", UpdateMessage::Restart)),
        _ => Some(press("Buscar", UpdateMessage::Look)),
    };
    let is_busy = button.is_none();
    let row = Row { busy: is_busy, ..Row::default() };
    line_named("gift", name, more, end(&row, String::new(), button))
}

fn updates(look: &Look, around: &Around) -> View {
    let name = "Actualizarse sola";
    let more = look.t("Busca una vez al día y entra al cerrar la ventana.");
    let says = |on| Message::Updates(UpdateMessage::Enabled(on));
    line(look, "sync", name, more, switch(look, name, "updates", around.enabled, says))
}

fn asks(look: &Look, around: &Around) -> View {
    let name = "Pedir permiso cada vez";
    if around.windows_asks {
        let more = look.t("Tu Windows está puesto para preguntar siempre.");
        return line(look, "lock", name, more, Border::new());
    }
    let more = look.t("Windows pregunta en cada cambio. Apagado, solo preguntó al instalar.");
    let says = |on| Message::Updates(UpdateMessage::Ask(on));
    line(look, "lock", name, more, switch(look, name, "asks", around.asks, says))
}

fn small(look: &Look) -> View {
    let button = Button::new()
        .automation_id("small")
        .on_click(look.does(Message::Tray(TrayMessage::Small)))
        .content(look.t("Abrir"));
    let more = look.t(if STORE {
        "Se abre con un clic en el icono: memoria, programas abiertos y limpieza."
    } else {
        "Se abre con un clic en el icono: memoria, sesión de juego, FPS y limpieza."
    });
    line(look, "desktop", "Ventana pequeña", more, button)
}

fn keys(look: &Look) -> View {
    let more = look.t("La abren desde cualquier sitio, también desde un juego.");
    let on = look.state.settings().keys;
    let says = |on| Message::Tray(TrayMessage::Keys(on));
    let name = "Teclas Ctrl + Alt + B";
    line(look, "keyboard", name, more, switch(look, name, "keys", on, says))
}

fn low_memory(look: &Look) -> View {
    let more = look.t("Si pasa del 85 %, y nunca con un juego o un vídeo a pantalla completa.");
    let on = look.state.settings().low_memory;
    let says = |on| Message::Tray(TrayMessage::LowMemory(on));
    let name = "Liberar memoria sin preguntar";
    line(look, "memory", name, more, switch(look, name, "low-memory", on, says))
}

fn starts(look: &Look) -> View {
    let name = "Abrir el icono con Windows";
    let more = look.t("Solo el icono: ocupa muy poco y no abre ninguna ventana.");
    let says = |on| Message::Tray(TrayMessage::Start(on));
    match look.state.tray().starts() {
        Some(on) => line(look, "laptop", name, more, switch(look, name, "starts", on, says)),
        None => line(look, "laptop", name, more, Border::new()),
    }
}

fn details(look: &Look) -> View {
    let name = "Mostrar detalles técnicos";
    let more = look.t("Las claves, los servicios y las tareas que cambia cada ajuste.");
    let on = look.state.settings().details;
    line(look, "code", name, more, switch(look, name, "details", on, Message::Details))
}

pub fn switch(look: &Look, name: &str, id: &str, on: bool, says: fn(bool) -> Message) -> View {
    ToggleSwitch::new()
        .is_on(on)
        .on_content("")
        .off_content("")
        .automation_name(look.t(name))
        .automation_id(id)
        .min_width(0.0)
        .margin(Thickness::new(0.0, 0.0, -8.0, 0.0))
        .on_toggled(look.context.callback(move |on| Event::State(says(on))))
        .into()
}

pub fn choice(
    look: &Look,
    drawing: &str,
    [name, more]: [&str; 2],
    names: Vec<String>,
    now: Option<usize>,
    pick: fn(usize) -> Message,
) -> View {
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(look.t(name)), quiet(look.t(more))));
    let texts = beside(drawing, DRAWING, texts);
    let picked = look.context.callback(move |i: Option<usize>| match i {
        Some(i) if Some(i) != now => Event::State(pick(i)),
        _ => Event::Nothing,
    });
    let list = ComboBox::new()
        .items_source(names)
        .selected_index(now)
        .on_selection_changed(picked)
        .automation_name(look.t(name))
        .min_width(190.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1);
    slot(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, list)),
    )
    .into()
}

/// The key for the questions of the check, and which Claude answers.
fn claude(look: &Look) -> View {
    let has = look.state.check().brain() == Some(Brain::Own);
    let more = if has { "Guardada y cifrada en este PC." } else { "No hay ninguna." };
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(look.t("Clave de Claude")), quiet(look.t(more))));
    let texts = beside("magic_wand", DRAWING, texts);
    let mut parts = Vec::new();
    if has {
        let now = Model::ALL.iter().position(|model| *model == look.state.settings().model);
        let picked = look.context.callback(move |i: Option<usize>| match i {
            Some(i) if Some(i) != now => {
                Event::State(Message::Check(CheckMessage::Model(Model::ALL[i])))
            }
            _ => Event::Nothing,
        });
        let list = ComboBox::new()
            .items_source(Model::ALL.map(|model| model.name().to_string()).to_vec())
            .selected_index(now)
            .on_selection_changed(picked)
            .automation_name(look.t("Quién responde"));
        parts.push(KeyedView::new("model", list));
    }
    let (word, does) =
        if has { ("Quitar", CheckMessage::ForgetKey) } else { ("Añadir", CheckMessage::WantKey) };
    let button = Button::new()
        .automation_id("claude-change")
        .automation_name(format!("{}: {}", look.t(word), look.t("Clave de Claude")))
        .on_click(look.does(Message::Check(does)))
        .content(look.t(word));
    parts.push(KeyedView::new("change", button));
    let across = if look.narrow { Orientation::Vertical } else { Orientation::Horizontal };
    let parts = StackPanel::new()
        .orientation(across)
        .spacing(8.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .keyed_children(parts);
    slot(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, parts)),
    )
    .into()
}

/// Taking back the yes to sending the report. It is asked again with the next question.
fn ai(look: &Look) -> View {
    let yes = look.state.settings().ai == Some(true);
    let more = if yes {
        "Cuando lo pides, se envía el informe, sin tu nombre."
    } else {
        "La próxima vez te preguntará antes."
    };
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(look.t("Enviar el informe a la IA")), quiet(look.t(more))));
    let texts = beside("chat", DRAWING, texts);
    let mut parts = vec![KeyedView::new("texts", texts)];
    if yes {
        let button = Button::new()
            .on_click(look.does(Message::Check(CheckMessage::Forbid)))
            .content(look.t("Volver a preguntarme"))
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(1);
        parts.push(KeyedView::new("ask", button));
    }
    slot(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .keyed_children(parts),
    )
    .into()
}

/// The permission of the page of the games, to give it or take it away later.
fn steam(look: &Look) -> View {
    let name = look.t("Preguntar a Steam y a GOG");
    let more =
        "Portadas y requisitos de los juegos. Solo se envía el nombre o el número del juego.";
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(name.clone()), quiet(look.t(more))));
    let texts = beside("video_game", DRAWING, texts);
    let switch = ToggleSwitch::new()
        .is_on(look.state.games().allowed())
        .on_content("")
        .off_content("")
        .automation_name(name)
        .automation_id("steam")
        .min_width(0.0)
        .margin(Thickness::new(0.0, 0.0, -8.0, 0.0))
        .on_toggled(
            look.context.callback(|on| Event::State(Message::Games(GameMessage::Allow(on)))),
        )
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1);
    slot(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, switch)),
    )
    .into()
}

/// The key for the page of the files, to add it or take it away later.
fn virustotal(look: &Look) -> View {
    let has = look.state.files().has_key() == Some(true);
    let more = if has { "Guardada y cifrada en este PC." } else { "No hay ninguna." };
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(look.t("Clave de VirusTotal")), quiet(look.t(more))));
    let texts = beside("shield", DRAWING, texts);
    let (word, does) =
        if has { ("Quitar", FileMessage::ForgetKey) } else { ("Añadir", FileMessage::WantKey) };
    let button = Button::new()
        .automation_id("virustotal-change")
        .automation_name(format!("{}: {}", look.t(word), look.t("Clave de VirusTotal")))
        .on_click(look.does(Message::Files(does)))
        .content(look.t(word))
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1);
    slot(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, button)),
    )
    .into()
}
