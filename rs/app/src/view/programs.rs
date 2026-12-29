//! The page of the programs: the ones that can be installed, the ones with a newer version, and the ones that are here.

use std::rc::Rc;

use optieleven_app::palette::deep;
use optieleven_app::programs::{
    Going, Installed, Item, ProgramMessage, ProgramTab, Programs, Progress, Removal, Sort, Step,
    logo,
};
use optieleven_app::state::{Message, Page};
use optieleven_core::clean::Side;
use optieleven_core::programs::copies::Copy;
use optieleven_core::programs::left::{Kind, Sure, What};
use optieleven_core::programs::list::{App, GROUPS};
use optieleven_core::programs::run::How;
use optieleven_core::programs::winget::Update;
use windows_reactor::*;

use super::clean::written;
use super::shell::Event;
use super::{Look, big, card, picture, quiet, strong, tabs, title};

pub fn page(look: &Look) -> View {
    let programs = look.state.programs();
    let pick = |tab| Message::Programs(ProgramMessage::Tab(tab));
    let mut parts = vec![
        KeyedView::new("title", title(look.t(Page::Programs.name()))),
        KeyedView::new(
            "tabs",
            tabs(look, &ProgramTab::ALL, ProgramTab::name, programs.tab(), pick),
        ),
    ];
    match programs.tab() {
        ProgramTab::Install => install(look, programs, &mut parts),
        ProgramTab::Update => update(look, programs, &mut parts),
        ProgramTab::Remove => match programs.removal() {
            Some(removal) => parts.push(KeyedView::new("removal", removing(look, removal))),
            None => remove(look, programs, &mut parts),
        },
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn does(look: &Look, message: ProgramMessage) -> Callback<()> {
    look.does(Message::Programs(message))
}

/// The search of a tab, and a list of choices beside it.
fn tools(
    look: &Look,
    name: &str,
    choices: Vec<String>,
    chosen: usize,
    choose: fn(usize) -> ProgramMessage,
    what: &str,
) -> View {
    let name = look.t(name);
    let search = AutoSuggestBox::new()
        .placeholder_text(name.clone())
        .automation_name(name)
        .automation_id("program-search")
        .query_icon(Symbol::Find)
        .text(look.state.programs().search())
        .on_text_changed(look.context.callback(|text: Rc<str>| {
            Event::State(Message::Programs(ProgramMessage::Search(text.to_string())))
        }))
        .width(if look.narrow { 220.0 } else { 320.0 })
        .horizontal_alignment(HorizontalAlignment::Left);
    let list = ComboBox::new()
        .items_source(choices)
        .selected_index(Some(chosen))
        .on_selection_changed(look.context.callback(move |i: Option<usize>| match i {
            Some(i) if i != chosen => Event::State(Message::Programs(choose(i))),
            _ => Event::Nothing,
        }))
        .automation_name(look.t(what))
        .min_width(180.0);
    let across = if look.narrow { Orientation::Vertical } else { Orientation::Horizontal };
    StackPanel::new().orientation(across).spacing(8.0).children((search, list)).into()
}

/// What a tab is for, in one line, with what can be done at its end.
pub fn head(look: &Look, first: impl Into<View>, text: String, end: impl Into<View>) -> View {
    let live = quiet(text).automation_live_setting(AutomationLiveSetting::Polite);
    let texts = StackPanel::new().children((first.into(), live));
    let end = Border::new().vertical_alignment(VerticalAlignment::Center).content(end);
    let inside: View = if look.narrow {
        let end = end.horizontal_alignment(HorizontalAlignment::Left);
        StackPanel::new().spacing(12.0).children((texts, end)).into()
    } else {
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((texts, end.grid_column(1)))
            .into()
    };
    card(inside).padding(Thickness::new(20.0, 14.0, 20.0, 18.0)).into()
}

/// A button and the ring of what it started. It stays in its place and turns off: if it were gone, the keyboard would go to
/// the menu.
pub fn beside_ring(button: impl Into<View>, works: Option<String>) -> View {
    let mut parts = Vec::new();
    if let Some(name) = works {
        parts.push(KeyedView::new("ring", ring(24.0).automation_name(name)));
    }
    parts.push(KeyedView::new("button", button));
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(12.0)
        .keyed_children(parts)
        .into()
}

pub fn ring(size: f64) -> ProgressRing {
    ProgressRing::new()
        .is_active(true)
        .width(size)
        .height(size)
        .vertical_alignment(VerticalAlignment::Center)
}

pub fn waiting(look: &Look, text: &str) -> View {
    let text = quiet(look.t(text))
        .vertical_alignment(VerticalAlignment::Center)
        .automation_live_setting(AutomationLiveSetting::Polite);
    let row = StackPanel::new().orientation(Orientation::Horizontal).spacing(12.0);
    row.children((ring(20.0), text)).into()
}

pub fn bad(text: String) -> TextBlock {
    TextBlock::new()
        .text(text)
        .font_size(13.0)
        .foreground(ThemeBrush::SystemCritical)
        .text_wrapping(TextWrapping::Wrap)
        .automation_live_setting(AutomationLiveSetting::Polite)
}

/// How it goes with one of them. `None`: nothing is being done.
fn progress(look: &Look, going: Option<&Going>) -> Option<View> {
    Some(match &going?.progress {
        Progress::Waiting => quiet(look.t("En espera")).into(),
        Progress::Doing => TextBlock::new()
            .text(look.t("Instalando…"))
            .font_size(13.0)
            .foreground(ThemeBrush::AccentText)
            .into(),
        Progress::Done => quiet(look.t("Listo")).into(),
        Progress::Reboot => quiet(look.t("Listo. Falta reiniciar.")).into(),
        Progress::Failed(why) => bad(why.clone()).into(),
    })
}

// ---------- to install

fn install(look: &Look, programs: &Programs, parts: &mut Vec<KeyedView>) {
    let left = programs.left();
    let picked = programs.picked();
    let (first, text) = if left > 0 {
        (left, look.t("en marcha. Puedes seguir usando la ventana."))
    } else if picked > 0 {
        let text = if programs.to_install() > 0 {
            "marcados. Instálalos aquí, o crea un instalador para otro PC."
        } else {
            "marcados. Ya los tienes: crea un instalador para otro PC."
        };
        (picked, look.t(text))
    } else {
        (GROUPS.iter().map(|g| g.apps.len()).sum(), look.t("programas. Marca los que quieras."))
    };
    let button = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("install")
        .is_enabled(programs.to_install() > 0)
        .on_click(does(look, ProgramMessage::InstallPicked))
        .content(look.t("Instalar"));
    let carry = Button::new()
        .automation_id("carry")
        .is_enabled(picked > 0 && !programs.is_carrying())
        .on_click(does(look, ProgramMessage::Carry))
        .content(look.t("Crear instalador"))
        .tooltip(look.t("Un archivo que instala los marcados en otro PC."));
    let buttons = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((carry, button));
    parts.push(KeyedView::new("head", head(look, big(first.to_string()), text, buttons)));
    if let Some(problem) = programs.problem() {
        parts.push(KeyedView::new("problem", bad(problem.to_string())));
    }
    let mut groups = vec![look.t("Todos")];
    groups.extend(GROUPS.iter().map(|group| look.t(group.name)));
    let chosen = programs.group().map_or(0, |group| group + 1);
    let choose = |i: usize| ProgramMessage::Group(i.checked_sub(1));
    parts.push(KeyedView::new(
        "tools",
        tools(look, "Buscar un programa", groups, chosen, choose, "Qué programas se ven"),
    ));
    let (words, message) = if picked > 0 {
        ("Quitar las marcas", ProgramMessage::PickNone)
    } else {
        ("Marcar los que ya tengo", ProgramMessage::PickMine)
    };
    let marks = HyperlinkButton::new()
        // its words begin where the other ones do
        .margin(Thickness::new(-12.0, -6.0, 0.0, -6.0))
        .automation_id("marks")
        .is_enabled(picked > 0 || programs.mine().next().is_some())
        .on_click(does(look, message))
        .content(look.t(words));
    parts.push(KeyedView::new("marks", marks));
    let found = programs.apps();
    if found.is_empty() {
        parts.push(KeyedView::new("none", quiet(look.t("No hay ninguno con ese nombre."))));
    }
    let across = (look.room / 290.0).floor().clamp(1.0, 3.0) as usize;
    for (name, apps) in found {
        let tiles = apps.iter().enumerate().map(|(index, app)| {
            let tile = Border::new()
                .grid_column((index % across) as i32)
                .grid_row((index / across) as i32)
                .content(tile(look, programs, app));
            KeyedView::new(app.id, tile)
        });
        let grid = Grid::new()
            .columns(vec![GridLength::STAR; across])
            .rows(vec![GridLength::Auto; apps.len().div_ceil(across)])
            .column_spacing(6.0)
            .row_spacing(6.0)
            .keyed_children(tiles);
        let group = StackPanel::new().spacing(8.0).children((heading(look.t(name)), grid));
        parts.push(KeyedView::new(name, group));
    }
}

/// Its logo, or its first letter when we have none.
fn face(id: &str, name: &str) -> View {
    const SIZE: f64 = 28.0;
    if let Some(logo) = logo(id) {
        return picture(Some(&logo), SIZE);
    }
    let letter = name.chars().next().unwrap_or(' ').to_uppercase().to_string();
    let (r, g, b) = deep(name.len());
    let letter = TextBlock::new()
        .text(letter)
        .font_size(15.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .foreground(Color::rgb(255, 255, 255))
        .horizontal_alignment(HorizontalAlignment::Center)
        .vertical_alignment(VerticalAlignment::Center);
    Border::new()
        .width(SIZE)
        .height(SIZE)
        .corner_radius(6.0)
        .background(Color::rgb(r, g, b))
        .vertical_alignment(VerticalAlignment::Center)
        .content(letter)
        .into()
}

fn heading(text: String) -> TextBlock {
    strong(text).automation_heading_level(AutomationHeadingLevel::Level2)
}

fn tile(look: &Look, programs: &Programs, app: &'static App) -> View {
    let has = programs.has(app.id) == Some(true);
    let going = programs.going(app.id);
    let is_going =
        going.is_some_and(|one| matches!(one.progress, Progress::Waiting | Progress::Doing));
    let mut texts = vec![KeyedView::new("name", strong(app.name.into()))];
    if let Some(progress) = progress(look, going) {
        texts.push(KeyedView::new("progress", progress));
    } else if has {
        texts.push(KeyedView::new("has", quiet(look.t("Ya lo tienes"))));
    }
    let texts = StackPanel::new()
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .keyed_children(texts);
    let inside = Grid::new()
        .columns([GridLength::Pixel(28.0), GridLength::STAR])
        .column_spacing(10.0)
        .children((face(app.id, app.name), texts));
    let id = app.id.to_string();
    let check = CheckBox::new()
        .is_checked(programs.is_picked(app.id))
        .is_enabled(!is_going)
        .automation_name(app.name)
        .automation_id(app.id)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .on_is_checked_changed(look.context.callback(move |on: Option<bool>| {
            let message = ProgramMessage::Pick(id.clone(), on == Some(true));
            Event::State(Message::Programs(message))
        }))
        .content(inside);
    card(check)
        .min_height(58.0)
        .vertical_alignment(VerticalAlignment::Stretch)
        .padding(Thickness::new(14.0, 6.0, 12.0, 6.0))
        .into()
}

// ---------- to bring up to date

fn update(look: &Look, programs: &Programs, parts: &mut Vec<KeyedView>) {
    if let Some(problem) = programs.problem() {
        parts.push(KeyedView::new("problem", bad(problem.to_string())));
        return;
    }
    let Some(updates) = programs.updates() else {
        parts.push(KeyedView::new("wait", waiting(look, "Buscando versiones nuevas…")));
        return;
    };
    let text = match updates.len() {
        0 => look.t("Todo está al día."),
        1 => look.t("programa con una versión nueva"),
        _ => look.t("programas con una versión nueva"),
    };
    let button = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("upgrade")
        .is_enabled(!updates.is_empty() && programs.left() == 0)
        .on_click(does(look, ProgramMessage::UpgradeAll))
        .content(look.t("Actualizar todo"));
    let first = big(updates.len().to_string());
    parts.push(KeyedView::new("head", head(look, first, text, button)));
    let rows = updates.iter().map(|one| KeyedView::new(one.id.clone(), newer(look, programs, one)));
    parts.push(KeyedView::new("list", list(rows)));
}

fn list(rows: impl IntoIterator<Item = KeyedView>) -> StackPanel {
    StackPanel::new()
        .spacing(5.0)
        .children_transitions([ThemeTransition::Entrance])
        .keyed_children(rows)
}

/// The picture, the texts and what is at the end.
fn row(icon: View, texts: Vec<KeyedView>, end: impl Into<View>) -> View {
    let texts = StackPanel::new()
        .spacing(1.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1)
        .keyed_children(texts);
    let end =
        Border::new().vertical_alignment(VerticalAlignment::Center).grid_column(2).content(end);
    card(
        Grid::new()
            .columns([GridLength::Pixel(28.0), GridLength::STAR, GridLength::Auto])
            .column_spacing(14.0)
            .children((icon, texts, end)),
    )
    .min_height(60.0)
    .into()
}

fn newer(look: &Look, programs: &Programs, one: &Update) -> View {
    let versions = look.state.with("De la {0} a la {1}", &[&one.from, &one.to]);
    let mut texts = vec![
        KeyedView::new("name", strong(one.name.clone())),
        KeyedView::new("from", quiet(versions)),
    ];
    let going = programs.going(&one.id).map(|going| &going.progress);
    let end: View = match going {
        Some(Progress::Waiting) => quiet(look.t("En espera")).into(),
        Some(Progress::Doing) => ring(20.0).automation_name(look.t("Instalando…")).into(),
        other => {
            if let Some(Progress::Failed(why)) = other {
                texts.push(KeyedView::new("problem", bad(why.clone())));
            }
            let name = look.t("Actualizar");
            Button::new()
                .automation_name(format!("{name}: {}", one.name))
                .on_click(does(look, ProgramMessage::Upgrade(one.id.clone())))
                .content(name)
                .into()
        }
    };
    row(face(&one.id, &one.name), texts, end)
}

// ---------- to take away

fn remove(look: &Look, programs: &Programs, parts: &mut Vec<KeyedView>) {
    let sorts = Sort::ALL.map(|sort| look.t(sort.name())).to_vec();
    let sort = Sort::ALL.iter().position(|sort| *sort == programs.sort()).unwrap_or(0);
    let choose = |i: usize| ProgramMessage::Sort(Sort::ALL[i]);
    let tools = tools(look, "Buscar un programa", sorts, sort, choose, "Orden");
    parts.push(KeyedView::new("tools", tools));
    match programs.installed() {
        None => parts.push(KeyedView::new("wait", waiting(look, "Mirando qué hay instalado…"))),
        Some(all) if all.is_empty() => {
            parts.push(KeyedView::new("none", quiet(look.t("No hay ninguno con ese nombre."))));
        }
        Some(all) => {
            let rows = all.iter().map(|one| KeyedView::new(one.id.clone(), here(look, one)));
            parts.push(KeyedView::new("list", list(rows)));
        }
    }
    if !programs.copies().is_empty() {
        let copies = programs.copies().iter();
        let rows = copies.map(|(side, one)| {
            KeyedView::new(format!("{side:?} {}", one.id), copy(look, *side, one))
        });
        let more = "Lo que borraste al desinstalar. Ocupa sitio hasta que lo borres para siempre.";
        let texts = StackPanel::new()
            .margin(Thickness::new(0.0, 12.0, 0.0, 0.0))
            .children((heading(look.t("Copias de lo borrado")), quiet(look.t(more))));
        parts.push(KeyedView::new("copies head", texts));
        parts.push(KeyedView::new("copies", list(rows)));
    }
}

fn here(look: &Look, one: &Installed) -> View {
    let about = [&one.maker, &one.version].map(String::as_str);
    let about: Vec<_> = about.into_iter().filter(|text| !text.is_empty()).collect();
    let mut texts = vec![KeyedView::new("name", strong(one.name.clone()))];
    if !about.is_empty() {
        let about = quiet(about.join("  ·  ")).text_wrapping(TextWrapping::NoWrap);
        let about = about.text_trimming(TextTrimming::CharacterEllipsis);
        texts.push(KeyedView::new("about", about));
    }
    let size = if one.bytes > 0 { written(look, one.bytes) } else { String::new() };
    let name = look.t("Desinstalar");
    let button = Button::new()
        .automation_name(format!("{name}: {}", one.name))
        .on_click(does(look, ProgramMessage::Uninstall(one.id.clone())))
        .content(name);
    let size = TextBlock::new().text(size).font_size(14.0);
    let end = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(16.0)
        .children((size.vertical_alignment(VerticalAlignment::Center), button));
    row(picture(one.icon.as_ref(), 28.0), texts, end)
}

fn copy(look: &Look, side: Side, one: &Copy) -> View {
    let day = one.time.get(..10).unwrap_or(&one.time);
    let about = look.state.with(
        "Cosas: {0}. Ocupan {1}. Del {2}.",
        &[&one.things.to_string(), &written(look, one.bytes), day],
    );
    let mut texts = vec![
        KeyedView::new("name", strong(one.program.clone())),
        KeyedView::new("about", quiet(about)),
    ];
    let state = look.state.programs().copying(&one.id);
    if let Some(Some(why)) = state {
        let why = look.state.with("No se pudo: {0}", &[why]);
        texts.push(KeyedView::new("problem", bad(why)));
    }
    let end: View = if state == Some(&None) {
        ring(20.0).automation_name(look.t("Un momento…")).into()
    } else {
        let button = |word: &str, message| {
            let word = look.t(word);
            Button::new()
                .automation_name(format!("{word}: {}", one.program))
                .on_click(does(look, message))
                .content(word)
        };
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children((
                button("Recuperar", ProgramMessage::PutBack(one.id.clone())),
                button("Borrar", ProgramMessage::Forget(one.id.clone())),
            ))
            .into()
    };
    // the shield of Windows: that one asks for permission
    let sign = if side == Side::Windows { "\u{EA18}" } else { "\u{E7B8}" };
    let sign = FontIcon::new()
        .glyph(sign)
        .font_size(20.0)
        .opacity(0.7)
        .vertical_alignment(VerticalAlignment::Center);
    row(sign.into(), texts, end)
}

/// Only it is on the page, until it is closed.
fn removing(look: &Look, removal: &Removal) -> View {
    let gone = removal.items.iter().filter(|item| item.gone).count();
    let text = match removal.step {
        Step::Removing if removal.how == Some(How::ItsWindow) => {
            look.t("Sigue los pasos en su ventana. Esto espera a que termine.")
        }
        Step::Removing => look.t("Desinstalando…"),
        Step::Looking => look.t("Buscando lo que ha dejado…"),
        Step::Taking => look.t("Borrando lo elegido…"),
        Step::Stays => look.t("Sigue instalado."),
        Step::Choosing if removal.how.is_none() => {
            look.t("No tiene desinstalador. Esto es lo que hay de él en el PC.")
        }
        Step::Choosing => look.t("Desinstalado. Ha dejado esto en el PC."),
        Step::Ended if removal.items.is_empty() => {
            look.t("Desinstalado. No ha dejado nada en el PC.")
        }
        Step::Ended => {
            let freed = written(look, removal.freed());
            let numbers = [gone.to_string(), removal.items.len().to_string()];
            look.state.with("Borradas {0} de {1} cosas: {2}.", &[&numbers[0], &numbers[1], &freed])
        }
    };
    let end: View = if removal.is_working() {
        ring(28.0).automation_name(text.clone()).into()
    } else {
        Button::new()
            .automation_id("removal-close")
            .on_click(does(look, ProgramMessage::Close))
            .content(look.t("Volver a la lista"))
            .into()
    };
    let name = TextBlock::new()
        .text(removal.name.clone())
        .font_family("Segoe UI Variable Display")
        .font_size(24.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap);
    let mut parts = vec![KeyedView::new("head", head(look, name, text, end))];
    if let Some(problem) = &removal.problem {
        parts.push(KeyedView::new("problem", bad(problem.clone())));
    }
    if removal.step == Step::Stays {
        parts.push(KeyedView::new("again", again(look, removal)));
    }
    if matches!(removal.step, Step::Choosing | Step::Taking | Step::Ended) {
        parts.push(KeyedView::new("things", things(look, removal)));
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

/// It could not be taken away: what else can be tried.
fn again(look: &Look, removal: &Removal) -> View {
    let choice = |name: &str, more: &str, message| {
        let texts = StackPanel::new()
            .spacing(1.0)
            .vertical_alignment(VerticalAlignment::Center)
            .children((strong(look.t(name)), quiet(look.t(more))));
        let button = Button::new()
            .automation_name(look.t(name))
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(1)
            .on_click(does(look, message))
            .content(look.t("Probar"));
        card(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(16.0)
                .children((texts, button)),
        )
    };
    if removal.is_app() {
        return Border::new().into();
    }
    let its_window = choice(
        "Abrir su desinstalador",
        "Con su ventana, por si hay que elegir algo.",
        ProgramMessage::ItsWindow,
    );
    let by_force = choice(
        "Quitarlo a la fuerza",
        "Busca todo lo suyo para que elijas qué borrar. Con copia.",
        ProgramMessage::ByForce,
    );
    StackPanel::new().spacing(5.0).children((its_window, by_force)).into()
}

fn things(look: &Look, removal: &Removal) -> View {
    let mut parts = Vec::new();
    let bytes: u64 = removal.picked().map(|item| item.left.bytes).sum();
    let picked = removal.picked().count();
    let button = Button::new()
        .style(ButtonStyle::Accent)
        .automation_id("take")
        .is_enabled(picked > 0 && !removal.is_working())
        .on_click(does(look, ProgramMessage::Take))
        .vertical_alignment(VerticalAlignment::Center)
        .content(look.t("Borrar lo elegido"));
    let about = look.state.with(
        "{0} elegidas, {1}. Se guarda una copia.",
        &[&picked.to_string(), &written(look, bytes)],
    );
    if removal.items.iter().any(|item| !item.gone) {
        let line = StackPanel::new().orientation(Orientation::Horizontal).spacing(14.0);
        let about = quiet(about).vertical_alignment(VerticalAlignment::Center);
        parts.push(KeyedView::new("take", line.children((button, about))));
    }
    for sure in Sure::ALL {
        let rows: Vec<_> = removal
            .of(sure)
            .map(|(at, item)| KeyedView::new(at, thing(look, removal, at, item)))
            .collect();
        if rows.is_empty() {
            continue;
        }
        let name = match sure {
            Sure::Its => "Suyo seguro",
            Sure::Maybe => "Probablemente suyo",
            Sure::Other => "Puede ser de otro programa",
        };
        let group = StackPanel::new().spacing(8.0).children((heading(look.t(name)), list(rows)));
        parts.push(KeyedView::new(name, group));
    }
    StackPanel::new().spacing(14.0).keyed_children(parts).into()
}

fn thing(look: &Look, removal: &Removal, at: usize, item: &Item) -> View {
    let left = &item.left;
    let what = match (left.kind, left.what) {
        (_, What::Entry) => "Su línea en la lista de Windows",
        (_, What::Shortcut) => "Acceso directo",
        (_, What::Firewall) => "Permiso del firewall",
        (_, What::Startup) => "Se abre con Windows",
        (Kind::Folder, _) => "Carpeta",
        (Kind::File, _) => "Archivo",
        (Kind::Key | Kind::Value, _) => "Registro",
        (Kind::Service, _) => "Servicio",
        (Kind::Task, _) => "Tarea programada",
    };
    let path = match &left.name {
        Some(name) if left.what != What::Firewall => format!("{} · {name}", left.path),
        _ => left.path.clone(),
    };
    let mut texts = vec![
        KeyedView::new("path", strong(path.clone())),
        KeyedView::new("what", quiet(look.t(what))),
    ];
    if let Some(why) = &item.problem {
        texts.push(KeyedView::new("problem", bad(look.state.with("No se pudo: {0}", &[why]))));
    }
    let texts = StackPanel::new()
        .spacing(1.0)
        .margin(Thickness::new(6.0, 0.0, 0.0, 0.0))
        .keyed_children(texts);
    let check = CheckBox::new()
        .is_checked(item.picked)
        .is_enabled(!item.gone && !removal.is_working())
        .automation_name(path)
        .on_is_checked_changed(look.context.callback(move |on: Option<bool>| {
            let message = ProgramMessage::Tick(at, on == Some(true));
            Event::State(Message::Programs(message))
        }))
        .content(texts);
    let end = match left.bytes {
        _ if item.gone => look.t("Borrado"),
        0 => String::new(),
        bytes => written(look, bytes),
    };
    let end = TextBlock::new()
        .text(end)
        .font_size(14.0)
        .vertical_alignment(VerticalAlignment::Center)
        .grid_column(1);
    card(
        Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .column_spacing(16.0)
            .children((check, end)),
    )
    .into()
}
