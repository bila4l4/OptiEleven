//! The state of the page of tools: the ones of Windows, the windows that open by themselves and the app that opens each thing.
//! The icon next to the clock does the work; the page shows what it noted and keeps what the person chooses.

use optieleven_core::icon::Corner;
use optieleven_core::tools::defaults::{App, Apps, Kind};
use optieleven_core::tools::popups::{Blocked, Key, Notes};
use optieleven_core::tools::toolbox::Tool;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolTab {
    #[default]
    Shortcuts,
    Popups,
    Defaults,
}

impl ToolTab {
    pub const ALL: [Self; 3] = [Self::Shortcuts, Self::Popups, Self::Defaults];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolMessage {
    // ---------- of the threads
    /// The tools that this Windows has.
    There(Vec<Tool>),
    /// Windows did not open it.
    Failed(Tool),
    Popups(Notes, Blocked),
    /// The apps of now, and the ones of before of what changed.
    Defaults(Apps, Apps),
    // ---------- of the person
    Tab(ToolTab),
    Open(Tool),
    /// The floating bar.
    Bar(bool),
    /// The one over the games.
    Meter(bool),
    MeterFps(bool),
    MeterCorner(Corner),
    WatchPopups(bool),
    WatchDefaults(bool),
    Block(Key, bool),
    /// To the page of Windows where the app of before is chosen again.
    Choose(Kind),
    /// The one of now is fine.
    Accept(Kind),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolWork {
    There,
    Open(Tool),
    /// Says what the icon noted, again and again until it is told to rest.
    Popups,
    /// The same with the apps. `keeps`: the person wants to know when one changes.
    Defaults {
        keeps: bool,
    },
    Rest,
    Block(Key, bool),
    Choose(Kind, Option<App>),
    Accept(Kind),
    ForgetPopups,
    ForgetDefaults,
    /// The icon has to be there: it is the one that does all this.
    Wake,
}

/// What the preferences say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct On {
    pub popups: bool,
    pub defaults: bool,
}

#[derive(Debug, Default)]
pub struct Tools {
    tab: ToolTab,
    there: Option<Vec<Tool>>,
    popups: Option<(Notes, Blocked)>,
    defaults: Option<(Apps, Apps)>,
    is_watching: bool,
}

impl Tools {
    pub fn tab(&self) -> ToolTab {
        self.tab
    }

    /// `None`: not looked at yet, like the other two.
    pub fn there(&self) -> Option<&[Tool]> {
        self.there.as_deref()
    }

    pub fn popups(&self) -> Option<&(Notes, Blocked)> {
        self.popups.as_ref()
    }

    /// The ones of now, and the ones of before of what changed.
    pub fn defaults(&self) -> Option<&(Apps, Apps)> {
        self.defaults.as_ref()
    }

    pub fn enter(&mut self, on: On) -> Vec<ToolWork> {
        self.show(self.tab, on)
    }

    /// The person goes to another page: nobody looks.
    pub fn leave(&mut self) -> Vec<ToolWork> {
        match std::mem::take(&mut self.is_watching) {
            true => vec![ToolWork::Rest],
            false => Vec::new(),
        }
    }

    fn show(&mut self, tab: ToolTab, on: On) -> Vec<ToolWork> {
        let mut works = self.leave();
        self.tab = tab;
        match tab {
            ToolTab::Shortcuts if self.there.is_none() => works.push(ToolWork::There),
            ToolTab::Shortcuts => {}
            ToolTab::Popups => {
                if on.popups {
                    works.push(ToolWork::Popups);
                    self.is_watching = true;
                }
            }
            ToolTab::Defaults => {
                works.push(ToolWork::Defaults { keeps: on.defaults });
                self.is_watching = true;
            }
        }
        works
    }

    /// `on`: with what this message changes in the preferences.
    pub fn update(&mut self, message: ToolMessage, on: On) -> Vec<ToolWork> {
        match message {
            ToolMessage::There(all) => self.there = Some(all),
            // the state of the window says it
            ToolMessage::Failed(_) => {}
            // one that was on its way when it was turned off
            ToolMessage::Popups(..) if !on.popups => {}
            ToolMessage::Popups(notes, blocked) => self.popups = Some((notes, blocked)),
            ToolMessage::Defaults(now, before) => {
                let before = if on.defaults { before } else { Apps::new() };
                self.defaults = Some((now, before));
            }
            ToolMessage::Tab(tab) => return self.show(tab, on),
            ToolMessage::Open(tool) => return vec![ToolWork::Open(tool)],
            ToolMessage::Bar(true) | ToolMessage::Meter(true) => return vec![ToolWork::Wake],
            ToolMessage::Bar(false)
            | ToolMessage::Meter(false)
            | ToolMessage::MeterFps(_)
            | ToolMessage::MeterCorner(_) => {}
            ToolMessage::WatchPopups(true) => {
                let mut works = vec![ToolWork::Wake];
                works.extend(self.show(self.tab, on));
                return works;
            }
            ToolMessage::WatchPopups(false) => {
                self.popups = None;
                let mut works = self.leave();
                works.push(ToolWork::ForgetPopups);
                return works;
            }
            ToolMessage::WatchDefaults(true) => {
                let mut works = vec![ToolWork::Wake];
                works.extend(self.show(self.tab, on));
                return works;
            }
            ToolMessage::WatchDefaults(false) => {
                if let Some((_, before)) = &mut self.defaults {
                    before.clear();
                }
                // first the one that writes there ends
                let mut works = self.leave();
                works.push(ToolWork::ForgetDefaults);
                works.extend(self.show(self.tab, on));
                return works;
            }
            ToolMessage::Block(key, block) => {
                if let Some((_, blocked)) = &mut self.popups {
                    blocked.set(&key, block);
                }
                return vec![ToolWork::Block(key, block)];
            }
            ToolMessage::Choose(kind) => {
                let before = self.defaults.as_ref().and_then(|(_, before)| before.get(&kind));
                return vec![ToolWork::Choose(kind, before.cloned())];
            }
            ToolMessage::Accept(kind) => {
                if let Some((_, before)) = &mut self.defaults {
                    before.remove(&kind);
                }
                return vec![ToolWork::Accept(kind)];
            }
        }
        Vec::new()
    }
}

/// How Windows calls each one, and other words to find it. In Spanish.
pub fn words(tool: Tool) -> [&'static str; 2] {
    match tool {
        Tool::Cut => ["Recortar la pantalla", "captura pantallazo recortes snipping screenshot"],
        Tool::Pictures => ["Carpeta de capturas", "pantallazos imagenes screenshots folder"],
        Tool::Recorder => ["Grabadora de sonido", "voz microfono audio sound recorder"],
        Tool::Translator => ["Traductor", "traducir idioma bing translate"],
        Tool::Store => ["Microsoft Store", "tienda apps descargar store"],
        Tool::Calculator => ["Calculadora", "cuentas sumar calculator"],
        Tool::Tasks => ["Administrador de tareas", "procesos colgado cerrar taskmgr task manager"],
        Tool::Volume => ["Volumen de cada app", "sonido mezclador audio volume mixer"],
        Tool::NightLight => ["Luz nocturna", "luz azul ojos night light"],
        Tool::Notes => ["Bloc de notas", "texto apuntar notepad"],
        Tool::Magnifier => ["Lupa", "ampliar grande magnifier zoom"],
        Tool::Captions => ["Subtítulos en directo", "sordo audio live captions"],
        Tool::Keyboard => ["Teclado en pantalla", "tactil escribir on screen keyboard"],
        Tool::Info => ["Información del sistema", "msinfo32 system information"],
        Tool::Monitor => ["Monitor de recursos", "disco cpu red resmon resource monitor"],
        Tool::Devices => ["Administrador de dispositivos", "drivers controladores device manager"],
    }
}

/// `2026-12-29T18:05:00` in its day and its hour.
pub fn day_and_hour(when: &str) -> Option<(&str, &str)> {
    Some((when.get(..10)?, when.get(11..16)?))
}
