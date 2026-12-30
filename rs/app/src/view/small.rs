//! The small window of the icon next to the clock: everything that is done in a moment. What needs more room opens in the whole one.

use optieleven_app::art;
use optieleven_app::boost::{BoostMessage, BoostTab, Running, Scan, scan_words};
use optieleven_app::play::{Doing, PlayMessage};
use optieleven_app::programs::ProgramTab;
use optieleven_app::repair::RepairTab;
use optieleven_app::space::CleanTab;
use optieleven_app::spots::Spot;
use optieleven_app::state::{Message, Page, Tab};
use optieleven_app::tools::{ToolMessage, ToolTab};
use optieleven_app::tray::TrayMessage;
use optieleven_core::check::rules::Place;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows_reactor::*;

use super::clean::{amount, written};
use super::home::{measures, ring};
use super::play::{freed, going, measure, result, start};
use super::programs::{bad, beside_ring, waiting};
use super::settings::switch;
use super::shell::Event;
use super::{Look, art as drawing, card, picture, quiet, strong, tools};

/// Its content, in points. The rest of the pages use what fits.
pub const WIDTH: f64 = 500.0;
pub const HEIGHT: f64 = 720.0;
/// Its parts, one under the other.
pub const MENU: f64 = 88.0;

/// The corner of the screen where the icon is, over the taskbar.
pub fn beside_the_clock() -> Option<WindowPlacement> {
    const EDGE: f64 = 12.0;
    let mut free = RECT::default();
    let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    // SAFETY: the place has the size that Windows writes, and lives through the call.
    let scale = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut free).cast()), flags).ok()?;
        f64::from(GetDpiForSystem()) / 96.0
    };
    let points = |points: f64| (points * scale).round() as i32;
    let edge = points(EDGE);
    let width = points(WIDTH).min(free.right - free.left - 2 * edge);
    let height = points(HEIGHT).min(free.bottom - free.top - 2 * edge);
    let (x, y) = (free.right - edge - width, free.bottom - edge - height);
    (width > 0 && height > 0).then_some(WindowPlacement { x, y, width, height, maximized: false })
}

// ---------- the parts

fn drawing_of(tab: BoostTab) -> &'static str {
    art::of_page(match tab {
        BoostTab::Home => Page::Home,
        BoostTab::Protect => Page::Files,
        BoostTab::Space => Page::Clean,
        BoostTab::Apps => Page::Programs,
        BoostTab::Tools => Page::Tools,
        BoostTab::Play => Page::Games,
    })
}

pub fn menu(look: &Look) -> View {
    let one = |tab: BoostTab| {
        let name = look.t(tab.name());
        let text = TextBlock::new()
            .text(name.clone())
            .font_size(12.0)
            .horizontal_alignment(HorizontalAlignment::Center);
        let inside = StackPanel::new()
            .spacing(4.0)
            .margin(Thickness::new(0.0, 8.0, 0.0, 8.0))
            .children((drawing(drawing_of(tab), 26.0), text));
        DataItem::new(tab.word(), name).content(inside)
    };
    let list = ListView::new()
        .automation_id("parts")
        .automation_name(look.t("Apartados"))
        .selection_mode(ListViewSelectionMode::Single)
        .selected_index(BoostTab::ALL.iter().position(|tab| *tab == look.state.boost().tab()))
        .items(BoostTab::ALL.map(one))
        .on_selection_changed(look.context.callback(|index: Option<usize>| {
            let tab = index.and_then(|index| BoostTab::ALL.get(index));
            tab.map_or(Event::Nothing, |tab| Event::State(says(BoostMessage::Tab(*tab))))
        }));
    let settings = Button::new()
        .style(ButtonStyle::Subtle)
        .automation_id("settings")
        .automation_name(look.t("Configuración"))
        .horizontal_alignment(HorizontalAlignment::Center)
        .grid_row(1)
        .margin(Thickness::new(4.0, 0.0, 0.0, 14.0))
        .on_click(look.does(at(Spot::In(Page::Settings))))
        .content(drawing(art::of_page(Page::Settings), 24.0))
        .tooltip(look.t("Configuración"));
    Grid::new().rows([GridLength::STAR, GridLength::Auto]).children((list, settings)).into()
}

fn says(message: BoostMessage) -> Message {
    Message::Boost(message)
}

fn at(spot: Spot) -> Message {
    Message::Tray(TrayMessage::At(spot))
}

pub fn page(look: &Look) -> View {
    let tab = look.state.boost().tab();
    let title = TextBlock::new()
        .text(look.t(tab.name()))
        .font_family("Segoe UI Variable Display")
        .font_size(22.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .automation_heading_level(AutomationHeadingLevel::Level1);
    let mut parts = Vec::new();
    // the first one begins with its memory, that says what it is
    if tab != BoostTab::Home {
        parts.push(KeyedView::new("title", title));
    }
    match tab {
        BoostTab::Home => home(look, &mut parts),
        BoostTab::Protect => protect(look, &mut parts),
        BoostTab::Space => space(look, &mut parts),
        BoostTab::Apps => apps(look, &mut parts),
        BoostTab::Tools => {
            parts.push(KeyedView::new("bar", tools::bar(look)));
            tools::shortcuts(look, look.state.tools(), &mut parts);
        }
        BoostTab::Play => play(look, &mut parts),
    }
    StackPanel::new().spacing(10.0).keyed_children(parts).into()
}

/// Rows that go together, in one card with a line between them.
fn group(name: &str, rows: impl IntoIterator<Item = KeyedView>) -> KeyedView {
    let mut all = Vec::new();
    for row in rows {
        if !all.is_empty() {
            let line = Border::new()
                .height(1.0)
                .margin(Thickness::new(56.0, 0.0, 12.0, 0.0))
                .background(ThemeBrush::CardStroke);
            all.push(KeyedView::new(format!("line-{}", all.len()), line));
        }
        all.push(row);
    }
    let card = card(StackPanel::new().spacing(1.0).keyed_children(all));
    KeyedView::new(name, card.corner_radius(8.0).padding(Thickness::uniform(3.0)))
}

/// A row that takes the person somewhere: all of it can be pressed.
fn way(look: &Look, id: &str, [icon, name, more]: [&str; 3], does: Message) -> KeyedView {
    let (name, more) = (look.t(name), look.t(more));
    let texts = StackPanel::new()
        .spacing(1.0)
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(name.clone()), quiet(more.clone()).font_size(12.0)));
    let right = look.state.words().right_to_left();
    let arrow = FontIcon::new()
        .glyph(if right { "\u{E76B}" } else { "\u{E76C}" })
        .font_size(11.0)
        .opacity(0.5)
        .grid_column(2);
    let inside = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .column_spacing(14.0)
        .children((drawing(icon, 30.0), texts, arrow));
    let button = Button::new()
        .style(ButtonStyle::Subtle)
        .automation_id(id)
        .automation_name(format!("{name}. {more}"))
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .min_height(52.0)
        .padding(Thickness::new(10.0, 6.0, 12.0, 6.0))
        .on_click(look.does(does))
        .content(inside);
    KeyedView::new(id, button)
}

/// A row with something at its end.
fn line(icon: impl Into<View>, name: String, more: TextBlock, end: impl Into<View>) -> View {
    let texts = StackPanel::new()
        .spacing(1.0)
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .children((strong(name), more.font_size(12.0)));
    let end =
        Border::new().grid_column(2).vertical_alignment(VerticalAlignment::Center).content(end);
    let inside = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .column_spacing(14.0)
        .min_height(40.0)
        .children((icon.into(), texts, end));
    Border::new().padding(Thickness::new(11.0, 6.0, 12.0, 6.0)).content(inside).into()
}

fn turns(
    look: &Look,
    id: &str,
    [icon, name, more]: [&str; 3],
    on: bool,
    says: fn(bool) -> Message,
) -> KeyedView {
    let end = switch(look, name, id, on, says);
    KeyedView::new(id, line(drawing(icon, 30.0), look.t(name), quiet(look.t(more)), end))
}

/// The memory: the one thing that is done from here, and it is seen at once.
fn hero(look: &Look) -> View {
    let session = look.state.play().session();
    let [_, _, (name, percent, left), _] = measures(look);
    let is_freeing = session.freed() == Some(None);
    let title = TextBlock::new()
        .automation_name(format!("{}: {left}", look.t(name)))
        .text(if left.is_empty() { look.t(name) } else { left })
        .font_family("Segoe UI Variable Display")
        .font_size(24.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
        .automation_heading_level(AutomationHeadingLevel::Level1);
    let says = quiet(freed(look, session))
        .font_size(12.0)
        .automation_live_setting(AutomationLiveSetting::Polite);
    let button = Button::new()
        .automation_id("free-memory")
        .style(ButtonStyle::Accent)
        .is_enabled(!is_freeing)
        .min_height(36.0)
        .margin(Thickness::new(0.0, 10.0, 0.0, 0.0))
        .padding(Thickness::new(18.0, 6.0, 18.0, 6.0))
        .on_click(look.does(Message::Play(PlayMessage::Free)))
        .content(look.t("Liberar memoria"));
    let texts = StackPanel::new()
        .spacing(2.0)
        .grid_column(1)
        .vertical_alignment(VerticalAlignment::Center)
        .children((quiet(look.t(name)).font_size(12.0), title, says, button));
    let inside = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(20.0)
        .margin(Thickness::new(18.0, 18.0, 16.0, 18.0))
        .children((ring(look, name, percent, 124.0), texts));
    let back: &'static [u8] = if look.dark {
        include_bytes!("../../assets/hero/dark.svg")
    } else {
        include_bytes!("../../assets/hero/light.svg")
    };
    let back = Image::new()
        .source_svg(EncodedImage::from_static(back))
        .stretch(Stretch::UniformToFill)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .vertical_alignment(VerticalAlignment::Stretch);
    Border::new()
        .corner_radius(10.0)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .content(Grid::new().children((back, inside)))
        .into()
}

/// The rest of the PC in a line: its name, how much it works, and its heat or what is left.
fn strip(look: &Look) -> View {
    let [processor, card_of_graphics, _, disk] = measures(look);
    let one = |(name, percent, more): (&'static str, Option<f64>, String)| {
        let shown = percent.map_or_else(|| "–".into(), |percent| format!("{percent:.0} %"));
        let number = TextBlock::new()
            .text(shown.clone())
            .font_family("Segoe UI Variable Display")
            .font_size(18.0)
            .font_weight(FontWeight::SEMI_BOLD);
        let more = quiet(more)
            .font_size(12.0)
            .vertical_alignment(VerticalAlignment::Bottom)
            .horizontal_alignment(HorizontalAlignment::Right)
            .margin(Thickness::new(0.0, 0.0, 0.0, 2.0))
            .grid_column(1);
        let name = look.t(name);
        let head =
            Grid::new().columns([GridLength::Auto, GridLength::STAR]).children((number, more));
        let bar = ProgressBar::new()
            .maximum(100.0)
            .value(percent.unwrap_or(0.0).round())
            .automation_name(format!("{name}: {shown}"));
        StackPanel::new().spacing(4.0).children((quiet(name).font_size(12.0), head, bar))
    };
    let all = [processor, card_of_graphics, disk].map(one).into_iter().enumerate();
    let all = all.map(|(at, one)| KeyedView::new(at.to_string(), one.grid_column(at as i32)));
    let grid = Grid::new()
        // what is left of the disk is the longest text
        .columns([GridLength::Star(1.0), GridLength::Star(1.0), GridLength::Star(1.35)])
        .column_spacing(18.0)
        .keyed_children(all);
    card(grid).corner_radius(8.0).padding(Thickness::new(14.0, 10.0, 14.0, 14.0)).into()
}

fn home(look: &Look, parts: &mut Vec<KeyedView>) {
    parts.push(KeyedView::new("memory", hero(look)));
    parts.push(KeyedView::new("now", strip(look)));
    let settings = look.state.settings();
    parts.push(group(
        "alone",
        [
            turns(
                look,
                "low-memory",
                ["bolt", "Liberar la memoria sola", "Cuando quede poca."],
                settings.low_memory,
                |on| Message::Tray(TrayMessage::LowMemory(on)),
            ),
            turns(
                look,
                "meter",
                ["speed", "Medidor sobre el juego", "FPS, gráfica, procesador y memoria."],
                settings.meter,
                |on| Message::Tools(ToolMessage::Meter(on)),
            ),
            turns(
                look,
                "bar",
                ["sidebar", "Barra flotante", "Siempre a la vista, en el borde."],
                settings.bar,
                |on| Message::Tools(ToolMessage::Bar(on)),
            ),
        ],
    ));
    let open = look.state.boost().programs().map_or(0, <[Running]>::len);
    let count = look.state.with("Abiertos ahora: {0}", &[&open.to_string()]);
    parts.push(group(
        "ways",
        [
            way(
                look,
                "check",
                [
                    art::of_page(Page::Check),
                    "Revisar mi PC",
                    "Busca problemas y te dice cómo arreglarlos.",
                ],
                at(Spot::In(Page::Check)),
            ),
            way(
                look,
                "open-programs",
                ["window", "Programas abiertos", &count],
                says(BoostMessage::Tab(BoostTab::Apps)),
            ),
        ],
    ));
    let whole = Button::new()
        .automation_id("whole")
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .min_height(36.0)
        .on_click(look.does(Message::Tray(TrayMessage::Whole)))
        .content(look.t("Abrir OptiEleven"));
    parts.push(KeyedView::new("whole", whole));
}

fn protect(look: &Look, parts: &mut Vec<KeyedView>) {
    let scan = look.state.boost().scan();
    let is_going = *scan == Scan::Going;
    let (word, does) =
        if is_going { ("Parar", BoostMessage::StopScan) } else { ("Analizar", BoostMessage::Scan) };
    let button =
        Button::new().automation_id("scan").on_click(look.does(says(does))).content(look.t(word));
    let end = beside_ring(button, is_going.then(|| look.t("Analizando…")));
    let more =
        quiet(look.t(scan_words(scan))).automation_live_setting(AutomationLiveSetting::Polite);
    let row = line(drawing("shield", 30.0), look.t("Buscar virus"), more, end);
    parts.push(group("scan", [KeyedView::new("scan", row)]));
    let ways = [
        (
            "file",
            ["document", "Revisar un archivo", "Antes de abrir algo que has descargado."],
            at(Spot::In(Page::Files)),
        ),
        (
            "security",
            ["lock", "Seguridad de Windows", "Antivirus, firewall y cuenta."],
            Message::Open(Place::Security),
        ),
        (
            "updates",
            ["sync", "Windows Update", "Busca actualizaciones de Windows."],
            Message::Open(Place::Updates),
        ),
        (
            "popups",
            ["bell_off", "Ventanas molestas", "Cierra las que salen solas."],
            at(Spot::Tools(ToolTab::Popups)),
        ),
        (
            "defaults",
            ["pushpin", "Apps predeterminadas", "Te avisa si algo las cambia."],
            at(Spot::Tools(ToolTab::Defaults)),
        ),
        (
            "net",
            ["globe", "Internet", "Velocidad, cortes y DNS."],
            at(Spot::Repair(RepairTab::Net)),
        ),
        (
            "fix",
            ["hammer", "Reparar Windows", "Archivos dañados, iconos, barra de tareas y más."],
            at(Spot::Repair(RepairTab::Fix)),
        ),
    ];
    parts.push(group("ways", ways.map(|(id, texts, does)| way(look, id, texts, does))));
}

fn space(look: &Look, parts: &mut Vec<KeyedView>) {
    if let Some(disk) = look.state.home().pulse().disk.filter(|disk| disk.size > 0) {
        let percent = (100.0 * (disk.size - disk.free) as f64 / disk.size as f64).round();
        let left = look.state.with("{0} libres", &[&written(look, disk.free)]);
        let name = look.t("Disco");
        let bar = ProgressBar::new()
            .maximum(100.0)
            .value(percent)
            .automation_name(format!("{name}: {percent} %"));
        let head = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((strong(name), quiet(left).grid_column(1)));
        let disk = card(StackPanel::new().spacing(8.0).children((head, bar)));
        parts.push(KeyedView::new("disk", disk));
    }
    parts.push(KeyedView::new("clean", amount(look, look.state.clean())));
    let ways = [
        (
            "large",
            [
                "folder_search",
                "Archivos grandes y descargas",
                "Los que más ocupan y los olvidados.",
            ],
            at(Spot::Clean(CleanTab::Large)),
        ),
        (
            "same",
            ["folder_files", "Archivos repetidos", "Las copias que sobran."],
            at(Spot::Clean(CleanTab::Same)),
        ),
        (
            "map",
            ["drive", "Qué ocupa el disco", "Carpeta por carpeta."],
            at(Spot::Clean(CleanTab::Disk)),
        ),
        (
            "sense",
            ["magic_wand", "Limpieza automática", "La de Windows, en Configuración."],
            Message::Open(Place::Storage),
        ),
    ];
    parts.push(group("ways", ways.map(|(id, texts, does)| way(look, id, texts, does))));
}

fn apps(look: &Look, parts: &mut Vec<KeyedView>) {
    let ways = [
        (
            "remove",
            ["wastebasket", "Desinstalar programas", "También lo que dejan atrás."],
            at(Spot::Programs(ProgramTab::Remove)),
        ),
        (
            "update",
            ["sync", "Actualizar programas", "Todos a la vez."],
            at(Spot::Programs(ProgramTab::Update)),
        ),
        (
            "install",
            ["store", "Instalar programas", "Los más usados, sin buscar en webs."],
            at(Spot::Programs(ProgramTab::Install)),
        ),
        (
            "startup",
            ["power", "Programas al iniciar", "Los que se abren con Windows."],
            at(Spot::Optimize(Tab::Startup)),
        ),
    ];
    parts.push(group("ways", ways.map(|(id, texts, does)| way(look, id, texts, does))));
    let head = strong(look.t("Programas abiertos"))
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .margin(Thickness::new(0.0, 8.0, 0.0, 0.0));
    parts.push(KeyedView::new("open", head));
    match look.state.boost().programs() {
        None => parts.push(KeyedView::new("wait", waiting(look, "Buscando…"))),
        Some([]) => {
            parts.push(KeyedView::new("none", quiet(look.t("No hay ninguno abierto."))));
        }
        Some(all) => parts.push(group("running", all.iter().map(|one| running(look, one)))),
    }
}

fn running(look: &Look, one: &Running) -> KeyedView {
    let boost = look.state.boost();
    let program = one.open.program.clone();
    let (closes, stays) = (boost.is_closing(&one.open), boost.stays(&one.open));
    let more = if stays {
        look.t("Sigue abierto: quizá pregunta si guardas algo. Si lo fuerzas, se pierde lo que no guardaste.")
    } else {
        written(look, one.open.bytes)
    };
    let (word, does) = if stays {
        ("Forzar", BoostMessage::End(program.clone()))
    } else {
        ("Cerrar", BoostMessage::Close(program.clone()))
    };
    let word = look.t(word);
    let button = Button::new()
        .automation_name(format!("{word}: {}", one.open.name))
        .is_enabled(!closes)
        .on_click(look.does(says(does)))
        .content(word);
    let end = beside_ring(button, closes.then(|| look.t("Cerrando…")));
    let icon = picture(one.icon.as_ref(), 30.0);
    let row = line(icon, one.open.name.clone(), quiet(more), end);
    KeyedView::new(program.to_string_lossy().into_owned(), row)
}

fn play(look: &Look, parts: &mut Vec<KeyedView>) {
    let (session, fps) = (look.state.play().session(), look.state.play().fps());
    parts.push(match session.on() {
        Some(on) => KeyedView::new("on", going(look, session, on)),
        None => KeyedView::new("off", start(look, session)),
    });
    for (index, why) in session.problems().iter().enumerate() {
        parts.push(KeyedView::new(format!("problem-{index}"), bad(why.clone())));
    }
    let closes = session.to_close();
    if session.on().is_none() && session.doing() == Doing::Nothing && !closes.is_empty() {
        let names: Vec<_> = closes.into_iter().map(|name| look.t(name)).collect();
        let text = look.state.with("Se cerrarán: {0}", &[&names.join(", ")]);
        parts.push(KeyedView::new("closes", quiet(text)));
    }
    parts.push(KeyedView::new("measure", measure(look, fps)));
    if let Some(newest) = fps.all().and_then(|all| all.first()) {
        parts.push(KeyedView::new("newest", result(look, fps, newest)));
    }
    let games = [art::of_page(Page::Games), "Mis juegos", "Cómo irá cada uno en tu PC."];
    parts.push(group("ways", [way(look, "games", games, at(Spot::In(Page::Games)))]));
}
