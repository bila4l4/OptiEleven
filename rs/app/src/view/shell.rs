//! The frame: title bar with the search, menu, page, the notice of the corner and the dialogs.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use optieleven_app::areas::Area;
use optieleven_app::art;
use optieleven_app::boost::{BoostMessage, BoostTab};
use optieleven_app::check::{Brain, CheckOrder};
use optieleven_app::edition::STORE;
use optieleven_app::files::{FileMessage, FileOrder};
use optieleven_app::games::GameOrder;
use optieleven_app::hands::HandOrder;
use optieleven_app::real_hands::RealHands;
use optieleven_app::space::Thing;
use optieleven_app::spots::Spot;
use optieleven_app::state::{
    Dialog, Message, Notice, Order, Page, Progress, Settings, State, Steps, Theme,
};
use optieleven_app::updates::UpdateWork;
use optieleven_app::worker::Orders;
use optieleven_app::{this_pc, worker};
use optieleven_core::catalog::built_in;
use optieleven_core::ours;
use optieleven_core::repair::Repair;
use optieleven_core::size::size;
use optieleven_core::words::windows_language;
use windows_reactor::*;

use super::{
    Look, check, clean, files, games, history, home, optimize, programs, quiet, repair, settings,
    slow, small, strong, tools,
};

/// What the command line said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub demo: bool,
    /// `--demo ar`: in that language, because the made-up Windows keeps no preferences.
    pub language: Option<String>,
    /// `--light`: also of the made-up one.
    pub theme: Theme,
    /// `--small`: the one of the icon next to the clock.
    pub small: bool,
    /// `--page games`: where it opens.
    pub page: Option<Page>,
    /// `--page clean.large`: a part of it.
    pub part: Option<Spot>,
    /// `--small --page apps`: a part of the small one.
    pub tab: Option<BoostTab>,
    /// `--check`: it only has to be drawn.
    pub check: bool,
}

#[derive(Clone, Debug)]
pub enum Event {
    State(Message),
    /// One after the other.
    Both(Message, Option<Message>),
    Scheme(ColorScheme),
    Size(WindowSize),
    /// To write in the search.
    Find,
    /// The button of the menu.
    Menu,
    /// The menu opened or closed by itself, like when the person presses outside it.
    MenuIs(bool),
    /// The time of this notice is over.
    NoticeOver(u64),
    /// Files over the page that checks them.
    Over(bool),
    /// A place of the menu.
    Area(Area),
    Dropped(Vec<PathBuf>),
    /// It was drawn, and it did not fall.
    Works,
    Nothing,
}

/// How wide the menu is when it is open, and the page at most.
/// The Store has one longer name in it, "Herramientas de Windows".
const MENU: f64 = if STORE { 248.0 } else { 232.0 };
/// The narrow menu: each name goes under its drawing.
const RAIL: f64 = 100.0;
const PAGE: f64 = 1040.0;

pub struct Shell {
    state: State,
    orders: Orders,
    dark: bool,
    width: f64,
    /// The menu beside the page is open, or only its icons are there.
    menu: bool,
    /// When there is no room beside the page, the menu is over it for a moment.
    menu_over: bool,
    notices: u64,
    timer: Option<ComponentTimer>,
    over: bool,
    check: bool,
    search: ElementRef<AutoSuggestBox>,
}

impl Shell {
    /// There is room for the menu beside the page.
    fn wide(&self) -> bool {
        self.width >= 1000.0
    }

    /// The names go under the drawings, because there is no room beside them or because the person wants it so.
    fn has_rail(&self) -> bool {
        self.width >= 640.0 && !(self.wide() && self.menu)
    }

    fn with(state: State, orders: Orders, width: f64) -> Self {
        Self {
            state,
            orders,
            dark: false,
            width,
            menu: true,
            menu_over: false,
            notices: 0,
            timer: None,
            over: false,
            check: false,
            search: ElementRef::new(),
        }
    }

    fn small(&self, visuals: WindowVisuals, context: &mut ViewContext<Self>) -> View {
        context.window_title(ours::SMALL);
        let mut visuals = visuals
            .client_size(small::WIDTH, small::HEIGHT)
            .minimizable(false)
            .maximizable(false)
            .constraints(WindowConstraints {
                min_width: Some(440.0),
                min_height: Some(400.0),
                ..WindowConstraints::default()
            });
        if let Some(place) = small::beside_the_clock() {
            visuals = visuals.initial_placement(place);
        }
        context.window_visuals(visuals);
        let room = self.width - small::MENU - 24.0;
        let state = &self.state;
        let look = Look { state, dark: self.dark, narrow: true, over: false, room, context };
        let page = Border::new().padding(Thickness::new(4.0, 4.0, 20.0, 16.0));
        let page = ScrollViewer::new().content(page.content(small::page(&look)));
        // a new part starts at its top
        let page = Grid::new().grid_column(1).keyed_children([
            KeyedView::new(state.boost().tab().word(), page),
            KeyedView::new("corner", corner(&look)),
        ]);
        let page = Grid::new()
            .grid_row(1)
            .columns([GridLength::Pixel(small::MENU), GridLength::STAR])
            .children((small::menu(&look), page));
        // the bar gives its text to the window too, and the icon looks for that one
        let bar = TitleBar::new().title(ours::SMALL).icon(logo(look.dark));
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((bar, page))
            .content_dialog(dialog(&look))
    }

    fn act(&mut self, message: Message) {
        for order in self.state.update(message) {
            self.orders.send(order);
        }
    }
}

impl Component for Shell {
    type Input = Options;
    type Message = Event;

    fn create(options: &Options, context: &ComponentContext<Self>) -> Self {
        let to = context.completion();
        let say = move |message| {
            // when the window is closed nobody hears it
            let _ = to.clone().complete(Event::State(message));
        };
        #[cfg(feature = "demo")]
        let demo = options
            .demo
            .then(|| optieleven_app::demo::start(Duration::from_millis(700), say.clone()));
        #[cfg(not(feature = "demo"))]
        let demo = { options.demo.then(|| unreachable!("main looks at it")) };
        let made_up = demo.is_some();
        let orders = demo.unwrap_or_else(|| {
            worker::start(
                this_pc::ThisPc::open,
                this_pc::shelf,
                this_pc::asker,
                this_pc::RealTools::open,
                this_pc::RealDoctor::open,
                RealHands::open,
                say,
            )
        });
        let settings = if made_up {
            Settings {
                language: options.language.clone(),
                theme: options.theme,
                steam: Some(true),
                popups: true,
                defaults: true,
                ..Settings::default()
            }
        } else {
            this_pc::settings()
        };
        let mut state = State::new(built_in().tweaks, settings, &windows_language());
        if options.small {
            let tab = options.tab.map(|tab| Message::Boost(BoostMessage::Tab(tab)));
            for message in std::iter::once(Message::Small).chain(tab) {
                for order in state.update(message) {
                    orders.send(order);
                }
            }
            return Self::with(state, orders, small::WIDTH);
        }
        let ids = state.tweaks().iter().map(|t| t.id.clone()).collect();
        orders.send(Order::Read(ids));
        orders.send(Order::ReadHistory);
        if options.check {
            return Self { check: true, ..Self::with(state, orders, 1180.0) };
        }
        // the search of the title bar finds them too
        orders.send(Order::Games(GameOrder::Find));
        orders.send(Order::Files(FileOrder::LookForKey));
        orders.send(Order::Check(CheckOrder::LookAround));
        if !STORE {
            orders.send(Order::Hand(HandOrder::Update(UpdateWork::LookAround)));
        }
        let first = Message::Go(options.page.unwrap_or(Page::Home));
        for order in state.update(options.part.map_or(first, Message::Place)) {
            orders.send(order);
        }
        if !made_up {
            let to = context.completion();
            ours::hear_places(move |place| {
                if let Some(spot) = Spot::numbered(place) {
                    let _ = to.clone().complete(Event::State(Message::Place(spot)));
                }
            });
        }
        Self::with(state, orders, 1180.0)
    }

    fn update(&mut self, event: Event, context: &ComponentContext<Self>) {
        /// Long enough to read it and to reach the button with the keyboard.
        const NOTICE: Duration = Duration::from_secs(10);
        match event {
            Event::State(message) => {
                let before = self.state.notice().cloned();
                self.act(message);
                let now = self.state.notice();
                if now.is_some_and(|n| n.undo.is_some()) && now != before.as_ref() {
                    self.notices += 1;
                    let over = Event::NoticeOver(self.notices);
                    self.timer = Some(context.set_timeout(NOTICE, over));
                }
            }
            Event::Both(first, then) => {
                self.act(first);
                then.into_iter().for_each(|message| self.act(message));
            }
            Event::Scheme(scheme) => self.dark = scheme == ColorScheme::Dark,
            Event::Size(size) => {
                self.width = size.width;
                if self.check && self.timer.is_none() {
                    // what is wrong with a library or with the first page is seen by then
                    let soon = Duration::from_millis(1500);
                    self.timer = Some(context.set_timeout(soon, Event::Works));
                }
            }
            Event::Works => std::process::exit(0),
            // without it nothing is lost: the search is there to click on it
            Event::Find => _ = self.search.request_focus(),
            Event::Menu if self.width >= 640.0 => self.menu = !self.menu,
            Event::Menu => self.menu_over = !self.menu_over,
            // beside the page only the button closes it: the changes of size close it too, and say so late
            Event::MenuIs(open) => self.menu_over = open && !self.wide(),
            Event::NoticeOver(which) if which == self.notices => self.act(Message::CloseNotice),
            // the menu says it too when the person got there in another way
            Event::Area(area) if self.state.area() == Some(area) => {}
            Event::Area(area) => self.act(Message::Place(area.first())),
            Event::Over(over) => self.over = over,
            Event::Dropped(paths) => {
                self.over = false;
                self.act(Message::Files(FileMessage::Dropped(paths)));
            }
            Event::NoticeOver(_) | Event::Nothing => {}
        }
    }

    fn view(&self, options: &Options, context: &mut ViewContext<Self>) -> View {
        let state = &self.state;
        context.on_color_scheme(context.callback(Event::Scheme));
        context.on_window_size(context.callback(Event::Size));
        let visuals = WindowVisuals::new()
            .backdrop(SystemBackdrop::Mica)
            .right_to_left(state.words().right_to_left())
            .theme(match state.settings().theme {
                Theme::System => WindowTheme::System,
                Theme::Light => WindowTheme::Light,
                Theme::Dark => WindowTheme::Dark,
            });
        if options.small {
            return self.small(visuals, context);
        }
        context.window_title(ours::WINDOW);
        context.window_visuals(visuals.client_size(1180.0, 760.0).constraints(WindowConstraints {
            min_width: Some(500.0),
            min_height: Some(400.0),
            ..WindowConstraints::default()
        }));
        let narrow = self.width < 720.0;
        let edge = if narrow { 16.0 } else { 36.0 };
        let menu = match self.width {
            _ if self.wide() && self.menu => MENU,
            _ if self.has_rail() => RAIL,
            _ => 0.0,
        };
        let room = (self.width - menu).min(PAGE) - 2.0 * edge;
        let look = Look { state, dark: self.dark, narrow, over: self.over, room, context };
        let page = match state.page() {
            Page::Home => home::page(&look),
            Page::Check => check::page(&look),
            Page::Optimize => optimize::page(&look),
            Page::Games => games::page(&look),
            Page::Files => files::page(&look),
            Page::Clean => clean::page(&look),
            Page::Programs => programs::page(&look),
            Page::Repair => repair::page(&look),
            Page::Tools => tools::page(&look),
            Page::History => history::page(&look),
            Page::Settings => settings::page(&look),
            Page::Slow => slow::page(&look),
        };
        // at the end there is room for the notice of the corner
        let page = Border::new()
            .padding(Thickness::new(edge, 20.0, edge, 96.0))
            .max_width(PAGE)
            .content(page);
        // The grid keeps the page in the middle: straight inside the ScrollViewer, a page that
        // reaches its largest width is put 150 points too far to the right.
        let page = Grid::new().children((page,));
        // a new page starts at its top
        let game = state.games().opened().map_or("", |card| &card.id);
        let removal = state.programs().removal().is_some();
        let place = format!("{:?}{}{removal}{game}", state.spot(), state.is_one_result());
        let page = Grid::new().keyed_children([
            KeyedView::new(place, ScrollViewer::new().content(page)),
            KeyedView::new("corner", corner(&look)),
        ]);
        let page =
            if state.page() == Page::Files { files::takes_files(&look, page) } else { page.into() };
        let items = |last: bool| {
            let all = Area::shown().iter().copied().filter(move |area| area.is_last() == last);
            all.map(|area| item(&look, area, self.has_rail())).collect::<Vec<_>>()
        };
        let menu_open = if self.wide() { self.menu } else { self.menu_over };
        let menu = NavigationView::new()
            .grid_row(1)
            .is_settings_visible(false)
            // its button is in the title bar, where it does not cover the page when there is little room
            .is_pane_toggle_button_visible(false)
            .is_pane_open(menu_open || self.has_rail())
            .pane_display_mode(match self.width {
                _ if self.wide() || self.has_rail() => NavigationViewPaneDisplayMode::Left,
                _ => NavigationViewPaneDisplayMode::LeftMinimal,
            })
            .on_is_pane_open_changed(context.callback(Event::MenuIs))
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .always_show_header(false)
            .open_pane_length(if self.has_rail() { RAIL } else { MENU })
            .keyed_menu_items(items(false))
            .keyed_footer_menu_items(items(true))
            .on_selected_tag_changed(context.callback(|tag: Option<Rc<str>>| {
                let area = Area::shown().iter().copied().find(|a| tag.as_deref() == Some(a.name()));
                area.map_or(Event::Nothing, Event::Area)
            }))
            .content(page);
        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .children((bar(&look, &self.search), menu))
            .key_accelerators(KeyAccelerators::new([KeyAccelerator::new(
                AcceleratorKey::K,
                AcceleratorModifiers::Control,
                context.callback(|()| Event::Find),
            )]))
            .content_dialog(dialog(&look))
    }
}

pub(super) fn logo(dark: bool) -> Icon {
    Icon::image_svg(EncodedImage::from_static(if dark {
        include_bytes!("logo-dark.svg")
    } else {
        include_bytes!("../../../../OptiEleven/assets/logo.svg")
    }))
}

fn bar(look: &Look, search: &ElementRef<AutoSuggestBox>) -> View {
    let found = look.state.suggestions().into_iter().map(|found| found.shown());
    let search = AutoSuggestBox::new()
        .element_ref(search)
        .placeholder_text(look.t(if look.narrow {
            "Buscar"
        } else if STORE {
            "Busca lo que necesitas: espacio, Internet, juegos…"
        } else {
            "Busca lo que necesitas: espacio, Internet, anuncios…"
        }))
        .automation_name(look.t("Buscar"))
        .query_icon(Symbol::Find)
        .items_source(found)
        .text(look.state.search())
        .on_text_changed(
            look.context.callback(|text: Rc<str>| Event::State(Message::Search(text.to_string()))),
        )
        // a click on one of them, Enter or the magnifying glass
        .on_query_submitted(
            look.context.callback(|text: Rc<str>| Event::State(Message::Chosen(text.to_string()))),
        )
        .min_width(if look.narrow { 140.0 } else { 380.0 })
        .vertical_alignment(VerticalAlignment::Center);
    TitleBar::new()
        .title("OptiEleven")
        .preferred_height(WindowTitleBarHeight::Tall)
        .is_pane_toggle_button_visible(true)
        .on_pane_toggle_requested(look.context.message(Event::Menu))
        .icon(logo(look.dark))
        .content(search)
        .into()
}

fn item(look: &Look, area: Area, rail: bool) -> KeyedView {
    let item = NavigationViewItem::new()
        .tag(area.name())
        .is_selected(look.state.area() == Some(area))
        .automation_name(look.t(area.name()));
    if rail {
        let name = TextBlock::new()
            .text(look.t(area.short()))
            .font_size(12.0)
            .horizontal_alignment(HorizontalAlignment::Center);
        let under = StackPanel::new()
            .width(RAIL - 8.0)
            .spacing(2.0)
            .margin(Thickness::new(-16.0, 5.0, -8.0, 5.0))
            .children((super::art(area.drawing(), 24.0), name));
        return KeyedView::new(format!("{} rail", area.name()), item.content(under));
    }
    let file = art::file(area.drawing()).unwrap_or_default();
    let icon = Icon::image_svg(EncodedImage::from_static(file));
    KeyedView::new(area.name(), item.icon(icon).content(look.t(area.name())))
}

/// Over the page: what is being done, or what was done.
fn corner(look: &Look) -> View {
    let mut parts = Vec::new();
    if look.state.restart_pending() {
        parts.push(KeyedView::new("restart", restart(look)));
    }
    if let Some(steps) = look.state.steps() {
        parts.push(KeyedView::new("steps", steps_panel(look, steps)));
    } else if let Some(notice) = look.state.notice() {
        parts.push(KeyedView::new("notice", notice_panel(look, notice)));
    }
    StackPanel::new()
        .spacing(8.0)
        .children_transitions([ThemeTransition::Entrance])
        .margin(20.0)
        .horizontal_alignment(HorizontalAlignment::Right)
        .vertical_alignment(VerticalAlignment::Bottom)
        .keyed_children(parts)
        .into()
}

fn panel(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::SolidBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(8.0)
        .padding(16.0)
        .content(content)
}

fn restart(look: &Look) -> View {
    let text = look.t("Reinicia el PC cuando quieras para terminar un cambio.");
    let icon = SymbolIcon::new().symbol(Symbol::Refresh);
    panel(StackPanel::new().orientation(Orientation::Horizontal).spacing(12.0).children((
        icon,
        strong(text).max_width(300.0).automation_live_setting(AutomationLiveSetting::Polite),
    )))
    .into()
}

fn notice_panel(look: &Look, notice: &Notice) -> View {
    let text = strong(notice.text.clone())
        .max_width(340.0)
        .vertical_alignment(VerticalAlignment::Center)
        .automation_live_setting(AutomationLiveSetting::Polite);
    let mut parts = vec![KeyedView::new("text", text)];
    if notice.undo.is_some() {
        let undo = Button::new().on_click(look.does(Message::UndoNotice));
        parts.push(KeyedView::new("undo", undo.content(look.t("Deshacer"))));
    }
    let close = Button::new()
        .style(ButtonStyle::Subtle)
        .on_click(look.does(Message::CloseNotice))
        .automation_name(look.t("Cerrar"))
        .content(SymbolIcon::new().symbol(Symbol::Cancel));
    parts.push(KeyedView::new("close", close));
    panel(
        StackPanel::new().orientation(Orientation::Horizontal).spacing(12.0).keyed_children(parts),
    )
    .into()
}

fn steps_panel(look: &Look, steps: &Steps) -> View {
    /// The ones that fit without covering the page.
    const SHOWN: usize = 5;
    let ended = |p: Progress| matches!(p, Progress::Done | Progress::Failed);
    let done = steps.items.iter().filter(|step| ended(step.progress)).count();
    let all = steps.items.len();
    let mut lines = Vec::new();
    if let Some(point) = steps.point {
        let name = look.t("Punto de restauración de Windows");
        lines.push(KeyedView::new("point", step(look, &name, point)));
    }
    let first = done.saturating_sub(1).min(all.saturating_sub(SHOWN));
    for item in steps.items.iter().skip(first).take(SHOWN) {
        lines.push(KeyedView::new(item.id.clone(), step(look, &item.name, item.progress)));
    }
    let heading = look.state.with("{0} de {1} hechos", &[&done.to_string(), &all.to_string()]);
    let making_point = steps.point == Some(Progress::Doing);
    panel(
        StackPanel::new().width(320.0).spacing(10.0).children((
            strong(if making_point { look.t("Preparando el camino de vuelta") } else { heading }),
            ProgressBar::new()
                .maximum(all as f64)
                .value(done as f64)
                .is_indeterminate(making_point)
                .automation_name(look.t("Aplicando los cambios")),
            StackPanel::new().spacing(6.0).keyed_children(lines),
        )),
    )
    .into()
}

fn step(look: &Look, name: &str, progress: Progress) -> View {
    let sign: View = match progress {
        Progress::Doing => ProgressRing::new().is_active(true).width(16.0).height(16.0).into(),
        Progress::Done => SymbolIcon::new().symbol(Symbol::Accept).into(),
        Progress::Failed => SymbolIcon::new().symbol(Symbol::Important).into(),
        Progress::Waiting => Border::new().into(),
    };
    let word = match progress {
        Progress::Failed => look.state.with("{0}: no se pudo", &[name]),
        Progress::Waiting | Progress::Doing | Progress::Done => name.to_string(),
    };
    let text = TextBlock::new()
        .text(word)
        .font_size(13.0)
        .opacity(if progress == Progress::Waiting { 0.6 } else { 1.0 })
        .text_wrapping(TextWrapping::Wrap)
        .grid_column(1);
    Grid::new()
        .columns([GridLength::Pixel(20.0), GridLength::STAR])
        .column_spacing(10.0)
        .children((sign, text))
        .into()
}

fn dialog(look: &Look) -> ContentDialog {
    let state = look.state;
    let closed = look.context.callback(|result| {
        let yes = result == ContentDialogResult::Primary;
        Event::State(if yes { Message::Yes } else { Message::No })
    });
    let base = ContentDialog::new().on_closed(closed).close_button_text(look.t("Cancelar"));
    let Some(dialog) = state.dialog() else {
        return base.is_open(false);
    };
    let base = base.is_open(true).default_button(ContentDialogButton::Close);
    match dialog {
        Dialog::NoWayBack { name } => base
            .title(name)
            .primary_button_text(look.t("Quitar"))
            .content(quiet(look.t("Esto no se puede deshacer desde OptiEleven."))),
        Dialog::Restart { name } => base
            .title(name)
            .primary_button_text(look.t("Aplicar"))
            .default_button(ContentDialogButton::Primary)
            .content(quiet(
                look.t("Se nota después de reiniciar el PC. Puedes reiniciar cuando quieras."),
            )),
        Dialog::EmptyBin => base
            .title(look.t("¿Vaciar también la Papelera?"))
            .primary_button_text(look.t("Vaciar y limpiar"))
            .content(quiet(look.t("Lo que hay en ella no se podrá recuperar."))),
        Dialog::Recycle(things) => {
            let bytes: u64 = things.iter().map(Thing::bytes).sum();
            let bytes = size(bytes, look.state.words().language());
            let names = things.iter().filter_map(|thing| thing.path().file_name());
            let mut names: Vec<_> =
                names.map(|name| name.to_string_lossy().into_owned()).take(8).collect();
            if things.len() > names.len() {
                let more = (things.len() - names.len()).to_string();
                names.push(look.state.with("y {0} más", &[&more]));
            }
            let more = look.t("Puedes recuperarlo desde la Papelera mientras no la vacíes.");
            base.title(look.state.with("¿Mover {0} a la Papelera?", &[&bytes]))
                .primary_button_text(look.t("Mover a la Papelera"))
                .content(
                    StackPanel::new()
                        .spacing(10.0)
                        .children((strong(names.join("\n")), quiet(more))),
                )
        }
        Dialog::Uninstall { name, is_a_part, is_app, .. } => {
            let more = if *is_a_part {
                "Otros programas pueden necesitarlo para funcionar."
            } else if *is_app {
                "Se quita solo de tu cuenta. Puedes volver a instalarlo desde Microsoft Store."
            } else {
                "Después verás lo que haya dejado, para borrarlo también."
            };
            base.title(state.with("¿Desinstalar {0}?", &[name]))
                .primary_button_text(look.t("Desinstalar"))
                .content(quiet(look.t(more)))
        }
        Dialog::ForgetMeasures => base
            .title(look.t("¿Borrar todas las medidas?"))
            .primary_button_text(look.t("Borrar"))
            .default_button(ContentDialogButton::Close)
            .content(quiet(look.t("No se pueden recuperar."))),
        Dialog::Repair(one) => {
            let more = match one {
                Repair::Network => {
                    "Hará falta reiniciar el PC, y puede que tengas que conectarte otra vez al Wi-Fi. Si escribiste una IP a mano, se borra."
                }
                Repair::Icons => {
                    "Las carpetas que tengas abiertas se cierran y el escritorio desaparece un momento."
                }
                _ => "Las descargas de Windows Update que estén a medias empiezan de cero.",
            };
            base.title(look.t(one.text()))
                .primary_button_text(look.t("Arreglar"))
                .default_button(ContentDialogButton::Primary)
                .content(quiet(look.t(more)))
        }
        Dialog::Forget { name, .. } => base
            .title(state.with("¿Borrar para siempre la copia de {0}?", &[name]))
            .primary_button_text(look.t("Borrar"))
            .content(quiet(look.t("Lo que hay en ella no se podrá recuperar."))),
        Dialog::NoPoint { why } => base
            .title(look.t("Windows no pudo crear un punto de restauración"))
            .primary_button_text(look.t("Seguir sin él"))
            .content(quiet(format!(
                "{why}\n\n{}",
                look.t("Cada ajuste guarda su propia copia para deshacer, así que puedes seguir.")
            ))),
        Dialog::AskAi { .. } => {
            let what = "Solo se envían la información técnica de tu PC y lo que preguntes. Tu nombre y tus datos personales, no.";
            let mut parts = vec![KeyedView::new("what", strong(look.t(what)))];
            if state.check().brain() == Some(Brain::Ours) {
                let who = "Lo lee una IA de Cloudflare.";
                parts.push(KeyedView::new("who", quiet(look.t(who))));
            }
            let after = if STORE {
                "Después podrás ver en esta página lo que se envió."
            } else {
                "Podrás ver cada envío en Deshacer cambios."
            };
            parts.push(KeyedView::new("after", quiet(look.t(after))));
            base.title(look.t("Enviar el informe a la IA"))
                .content(StackPanel::new().spacing(8.0).keyed_children(parts))
                .primary_button_text(look.t("Enviar"))
                .default_button(ContentDialogButton::Primary)
        }
        Dialog::Sent(text) => {
            let text = TextBlock::new()
                .text(text)
                .font_family("Consolas")
                .font_size(12.0)
                .is_text_selection_enabled(true)
                .text_wrapping(TextWrapping::Wrap);
            base.title(look.t("Lo que se envió"))
                .content(ScrollViewer::new().max_height(300.0).content(text))
                .close_button_text(look.t("Cerrar"))
        }
        Dialog::Several { names, restart } => {
            let count = names.len().to_string();
            let more = if *restart {
                look.t("Se pueden deshacer uno a uno. Alguno se nota después de reiniciar.")
            } else {
                look.t("Se pueden deshacer uno a uno.")
            };
            let names = names.iter().map(|name| KeyedView::new(name.clone(), quiet(name.clone())));
            let names = ScrollViewer::new()
                .max_height(260.0)
                .content(StackPanel::new().spacing(4.0).keyed_children(names));
            base.title(state.with("¿Aplicar {0} ajustes?", &[&count]))
                .primary_button_text(look.t("Aplicar"))
                .default_button(ContentDialogButton::Primary)
                .content(StackPanel::new().spacing(12.0).children((strong(more), names)))
        }
    }
}
