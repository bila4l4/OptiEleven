//! Settings: how the window looks and its language.

use optieleven_app::files::FileMessage;
use optieleven_app::games::GameMessage;
use optieleven_app::state::{Accent, Message, Page, Theme};
use optieleven_core::words::{LANGUAGE_NAMES, LANGUAGES};
use windows_reactor::*;

use super::shell::Event;
use super::{Look, card, quiet, strong, title};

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
    let version = look.state.with("Versión {0}", &[env!("CARGO_PKG_VERSION")]);
    let rows = StackPanel::new().spacing(5.0).children((
        choice(look, ["Tema", "Claro u oscuro."], themes, theme, |i| Message::Theme(THEMES[i].0)),
        choice(
            look,
            ["Color", "Se ve la próxima vez que abras OptiEleven."],
            accents,
            accent,
            |i| Message::Accent(ACCENTS[i].0),
        ),
        choice(look, ["Idioma", "Cambia al momento."], languages, language, |i| {
            Message::Language(LANGUAGES[i].into())
        }),
        steam(look),
        virustotal(look),
    ));
    StackPanel::new()
        .spacing(16.0)
        .children((title(look.t(Page::Settings.name())), rows, quiet(version)))
        .into()
}

fn choice(
    look: &Look,
    [name, more]: [&str; 2],
    names: Vec<String>,
    now: Option<usize>,
    pick: fn(usize) -> Message,
) -> View {
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(look.t(name)), quiet(look.t(more))));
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
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, list)),
    )
    .min_height(64.0)
    .into()
}

/// The permission of the page of the games, to give it or take it away later.
fn steam(look: &Look) -> View {
    let name = look.t("Preguntar a Steam");
    let more =
        "Portadas y requisitos de los juegos. Solo se envía el nombre o el número del juego.";
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(name.clone()), quiet(look.t(more))));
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
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, switch)),
    )
    .min_height(64.0)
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
    let (word, does) =
        if has { ("Quitar", FileMessage::ForgetKey) } else { ("Añadir", FileMessage::WantKey) };
    let button = Button::new()
        .automation_id("virustotal-change")
        .on_click(look.does(Message::Files(does)))
        .content(look.t(word))
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1);
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, button)),
    )
    .min_height(64.0)
    .into()
}
