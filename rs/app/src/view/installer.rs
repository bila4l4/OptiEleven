//! The window that installs OptiEleven, and the one that takes it out.

use std::path::{Path, PathBuf};
use std::time::Duration;

use optieleven_app::setup::{Act, Job, Press, Setup, Step};
use optieleven_app::this_pc;
use optieleven_core::install::Ended;
use optieleven_core::words::{Words, windows_language};
use windows_reactor::*;

use super::shell::logo;

const WIDTH: f64 = 460.0;
const HEIGHT: f64 = 340.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Wants {
    pub job: Job,
    /// The installer, that has the release inside.
    pub setup: PathBuf,
    /// It changes nothing.
    pub demo: bool,
    pub language: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Event {
    Press(Press),
    Ended(Ended),
    Scheme(ColorScheme),
}

pub struct Installer {
    model: Setup,
    words: Words,
    wants: Wants,
    dark: bool,
}

fn made_up(act: Act) -> Ended {
    if matches!(act, Act::Open | Act::Close) {
        std::process::exit(0);
    }
    std::thread::sleep(Duration::from_secs(3));
    if act == (Act::Install { for_me: false }) { Ended::Refused } else { Ended::Open }
}

fn real(act: Act, setup: &Path) -> Ended {
    match act {
        Act::Install { for_me } => this_pc::install(setup, for_me),
        Act::Remove => this_pc::step_out(false),
        Act::Open => {
            this_pc::open_installed();
            std::process::exit(0)
        }
        Act::Close => std::process::exit(0),
    }
}

impl Installer {
    /// The window does not wait for a program: it stays alive.
    fn act(&self, act: Act, context: &ComponentContext<Self>) {
        let (to, wants) = (context.completion(), self.wants.clone());
        std::thread::spawn(move || {
            let ended = if wants.demo { made_up(act) } else { real(act, &wants.setup) };
            let _ = to.complete(Event::Ended(ended));
        });
    }

    /// The title, and what there is to know.
    fn texts(&self) -> (String, String) {
        const NOT_OUT: &str = "No se pudo quitar OptiEleven. Reinicia el PC y prueba otra vez.";
        let (title, more) = match (&self.model.step, self.model.job) {
            (Step::Working, Job::Install) => {
                ("Instalando OptiEleven…", "Se abre sola al terminar.")
            }
            (Step::Working, Job::Remove) => ("Quitando OptiEleven…", ""),
            (Step::Asks, _) => (
                "¿Quitar OptiEleven de este PC?",
                "Los cambios que hiciste en Windows se quedan. Si no los quieres, deshazlos antes en Deshacer cambios.",
            ),
            (Step::Stopped(ended), Job::Install) => ("OptiEleven no se ha instalado", ended.why()),
            (Step::Stopped(Ended::Open), Job::Remove) => {
                ("OptiEleven sigue en el PC", Ended::Open.why())
            }
            (Step::Stopped(_), Job::Remove) => ("OptiEleven sigue en el PC", NOT_OUT),
        };
        (self.words.t(title), if more.is_empty() { String::new() } else { self.words.t(more) })
    }

    fn buttons(&self, context: &ViewContext<Self>) -> View {
        let button = |text: &str, id: &'static str, press, main: bool| {
            let style = if main { ButtonStyle::Accent } else { ButtonStyle::Default };
            let button = Button::new()
                .style(style)
                .automation_id(id)
                .on_click(context.message(Event::Press(press)))
                .content(self.words.t(text));
            KeyedView::new(id, button)
        };
        let mut buttons = Vec::new();
        match self.model.step {
            Step::Working => return Border::new().into(),
            Step::Asks => {
                buttons.push(button("Quitar", "go", Press::Go, true));
                buttons.push(button("Abrir OptiEleven", "open", Press::Open, false));
                buttons.push(button("Cancelar", "close", Press::Close, false));
            }
            Step::Stopped(_) => {
                buttons.push(button("Reintentar", "go", Press::Go, true));
                if self.model.offers_mine() {
                    buttons.push(button("Instalar solo para mí", "mine", Press::ForMe, false));
                }
                buttons.push(button("Cerrar", "close", Press::Close, false));
            }
        }
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .horizontal_alignment(HorizontalAlignment::Right)
            .spacing(8.0)
            .keyed_children(buttons)
            .into()
    }
}

impl Component for Installer {
    type Input = Wants;
    type Message = Event;

    fn create(wants: &Wants, context: &ComponentContext<Self>) -> Self {
        let (model, first) = Setup::new(wants.job, wants.demo || !this_pc::is_there_a_copy());
        let language = wants.language.clone().unwrap_or_else(windows_language);
        let own = Self { model, words: Words::new(&language), wants: wants.clone(), dark: false };
        if let Some(act) = first {
            own.act(act, context);
        }
        own
    }

    fn update(&mut self, event: Event, context: &ComponentContext<Self>) {
        let act = match event {
            Event::Press(press) => self.model.press(press),
            Event::Ended(ended) => self.model.ended(ended),
            Event::Scheme(scheme) => {
                self.dark = scheme == ColorScheme::Dark;
                None
            }
        };
        if let Some(act) = act {
            self.act(act, context);
        }
    }

    fn view(&self, _: &Wants, context: &mut ViewContext<Self>) -> View {
        context.on_color_scheme(context.callback(Event::Scheme));
        context.window_title("OptiEleven");
        context.window_visuals(
            WindowVisuals::new()
                .backdrop(SystemBackdrop::Mica)
                .right_to_left(self.words.right_to_left())
                .client_size(WIDTH, HEIGHT)
                .maximizable(false)
                .constraints(WindowConstraints {
                    min_width: Some(WIDTH),
                    min_height: Some(HEIGHT),
                    ..WindowConstraints::default()
                }),
        );
        let (title, more) = self.texts();
        let title = TextBlock::new()
            .text(title)
            .font_size(24.0)
            .font_weight(FontWeight::SEMI_BOLD)
            .text_wrapping(TextWrapping::Wrap)
            .automation_heading_level(AutomationHeadingLevel::Level1)
            .automation_live_setting(AutomationLiveSetting::Polite);
        let mut parts = vec![KeyedView::new("title", title)];
        if !more.is_empty() {
            parts.push(KeyedView::new("more", super::quiet(more)));
        }
        if self.model.step == Step::Working {
            let bar = ProgressBar::new()
                .is_indeterminate(true)
                .automation_name(self.words.t("Trabajando…"))
                .margin(Thickness::new(0.0, 10.0, 0.0, 0.0));
            parts.push(KeyedView::new("bar", bar));
        }
        let texts = StackPanel::new()
            .spacing(8.0)
            .vertical_alignment(VerticalAlignment::Center)
            .keyed_children(parts);
        let page = Grid::new()
            .grid_row(1)
            .margin(Thickness::new(32.0, 8.0, 32.0, 28.0))
            .rows([GridLength::STAR, GridLength::Auto])
            .children((texts, Border::new().grid_row(1).content(self.buttons(context))));
        let bar = TitleBar::new().title("OptiEleven").icon(logo(self.dark));
        Grid::new().rows([GridLength::Auto, GridLength::STAR]).children((bar, page)).into()
    }
}
