//! The state of the small window of the icon next to the clock: its parts, the programs that are open and the quick scan. The rest
//! that it shows is of the pages of the whole window.

use std::collections::BTreeSet;
use std::path::PathBuf;

use optieleven_core::files::answer::Defender;
use optieleven_core::tools::running::Open;

use crate::edition::STORE;
use crate::icon::Icon;

/// A program that is open, with its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub open: Open,
    pub icon: Option<Icon>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoostTab {
    #[default]
    Home,
    Protect,
    Space,
    Apps,
    Tools,
    Play,
}

impl BoostTab {
    pub const ALL: [Self; 6] =
        [Self::Home, Self::Protect, Self::Space, Self::Apps, Self::Tools, Self::Play];

    /// The ones of this edition: a session of game needs the administrator program.
    pub fn here() -> &'static [Self] {
        const IN_STORE: &[BoostTab] =
            &[BoostTab::Home, BoostTab::Protect, BoostTab::Space, BoostTab::Apps, BoostTab::Tools];
        if STORE { IN_STORE } else { &Self::ALL }
    }

    /// In Spanish, like all the texts in the code.
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Inicio",
            Self::Protect => "Proteger",
            Self::Space => "Espacio",
            Self::Apps => "Apps",
            Self::Tools => "Accesos",
            Self::Play => "Jugar",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Protect => "protect",
            Self::Space => "space",
            Self::Apps => "apps",
            Self::Tools => "tools",
            Self::Play => "play",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::here().iter().copied().find(|tab| tab.word().eq_ignore_ascii_case(word))
    }

    /// Where the programs that are open are seen.
    fn shows_programs(self) -> bool {
        matches!(self, Self::Home | Self::Apps)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoostMessage {
    // ---------- of the threads
    Programs(Vec<Running>),
    /// Whether its windows are gone.
    Closed(PathBuf, bool),
    Scanned(Defender),
    // ---------- of the person
    Tab(BoostTab),
    Close(PathBuf),
    /// Without waiting for it: what was not saved is lost.
    End(PathBuf),
    Scan,
    StopScan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoostWork {
    /// Says which ones are open, again and again until it is told to rest.
    Programs,
    Rest,
    Close(PathBuf),
    End(PathBuf),
    Scan,
    StopScan,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scan {
    #[default]
    Idle,
    Going,
    Ended(Defender),
}

#[derive(Debug, Default)]
pub struct Boost {
    tab: BoostTab,
    programs: Option<Vec<Running>>,
    closing: BTreeSet<PathBuf>,
    /// They were asked to close, and did not.
    stay: BTreeSet<PathBuf>,
    scan: Scan,
}

impl Boost {
    pub fn tab(&self) -> BoostTab {
        self.tab
    }

    /// `None`: not looked at yet.
    pub fn programs(&self) -> Option<&[Running]> {
        self.programs.as_deref()
    }

    pub fn is_closing(&self, one: &Open) -> bool {
        self.closing.contains(&one.program)
    }

    pub fn stays(&self, one: &Open) -> bool {
        self.stay.contains(&one.program)
    }

    pub fn scan(&self) -> &Scan {
        &self.scan
    }

    pub(crate) fn enter(&self) -> Vec<BoostWork> {
        vec![if self.tab.shows_programs() { BoostWork::Programs } else { BoostWork::Rest }]
    }

    pub(crate) fn update(&mut self, message: BoostMessage) -> Vec<BoostWork> {
        match message {
            BoostMessage::Programs(mut all) => {
                // one that is opened again later is another one
                self.stay.retain(|program| all.iter().any(|one| one.open.program == *program));
                // each one stays in its row: with what they use, they would change places under the mouse
                let before = self.programs.take().unwrap_or_default();
                all.sort_by_key(|one| {
                    let row = before.iter().position(|old| old.open.program == one.open.program);
                    row.unwrap_or(usize::MAX)
                });
                self.programs = Some(all);
            }
            BoostMessage::Closed(program, gone) => {
                self.closing.remove(&program);
                if gone {
                    self.stay.remove(&program);
                    if let Some(all) = &mut self.programs {
                        all.retain(|one| one.open.program != program);
                    }
                } else {
                    self.stay.insert(program);
                }
            }
            BoostMessage::Scanned(answer) if self.scan == Scan::Going => {
                self.scan = Scan::Ended(answer);
            }
            BoostMessage::Scanned(_) => {}
            BoostMessage::Tab(tab) => {
                let before = std::mem::replace(&mut self.tab, tab);
                if before.shows_programs() != tab.shows_programs() {
                    return self.enter();
                }
            }
            BoostMessage::Close(program) => {
                if self.closing.insert(program.clone()) {
                    return vec![BoostWork::Close(program)];
                }
            }
            BoostMessage::End(program) => {
                // only one that was asked first
                if self.stay.contains(&program) && self.closing.insert(program.clone()) {
                    return vec![BoostWork::End(program)];
                }
            }
            BoostMessage::Scan if self.scan != Scan::Going => {
                self.scan = Scan::Going;
                return vec![BoostWork::Scan];
            }
            BoostMessage::Scan => {}
            BoostMessage::StopScan => {
                self.scan = Scan::Idle;
                return vec![BoostWork::StopScan];
            }
        }
        Vec::new()
    }
}

/// What the row of the scan says. In Spanish.
pub fn scan_words(scan: &Scan) -> &'static str {
    match scan {
        Scan::Idle => "Análisis rápido con Microsoft Defender",
        Scan::Going => "Analizando… Puede tardar unos minutos.",
        Scan::Ended(Defender::Clean) => "Sin amenazas.",
        Scan::Ended(Defender::Threat(_)) => {
            "Defender ha encontrado una amenaza. Mira en Seguridad de Windows qué ha hecho con ella."
        }
        Scan::Ended(Defender::Off) => "Tu antivirus no es Defender: analiza desde el suyo.",
        Scan::Ended(Defender::Failed) => "No se pudo analizar. Prueba en Seguridad de Windows.",
    }
}
