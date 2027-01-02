//! What a person wants to do, in their words, and the guide for a slow PC: what helps most goes first.

use std::collections::HashSet;

use crate::edition::STORE;
use crate::play::GameTab;
use crate::programs::ProgramTab;
use crate::repair::RepairTab;
use crate::space::CleanTab;
use crate::spots::Spot;
use crate::state::{Page, Tab};

/// The first page asks which one it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Slow,
    Full,
    Broken,
    Play,
    Programs,
    File,
    /// Only in the Store, in the place of the programs.
    Parts,
}

impl Goal {
    pub const ALL: [Self; 6] =
        [Self::Slow, Self::Full, Self::Broken, Self::Play, Self::Programs, Self::File];

    /// The ones of this edition.
    pub fn shown() -> &'static [Self] {
        const WHOLE: &[Goal] = &Goal::ALL;
        const IN_STORE: &[Goal] =
            &[Goal::Slow, Goal::Full, Goal::Broken, Goal::Play, Goal::Parts, Goal::File];
        if STORE { IN_STORE } else { WHOLE }
    }

    /// In Spanish, like all the texts in the code.
    pub fn name(self) -> &'static str {
        match self {
            Self::Slow => "Mi PC va lento",
            Self::Full => "No me queda espacio",
            Self::Broken => "Algo no funciona",
            Self::Play => "Quiero jugar mejor",
            Self::Programs => "Instalar o quitar programas",
            Self::File => "¿Es seguro este archivo?",
            Self::Parts => "Ver qué lleva mi PC",
        }
    }

    pub fn drawing(self) -> &'static str {
        match self {
            Self::Slow => "speed",
            Self::Full => "broom",
            Self::Broken => "hammer",
            Self::Play => "video_game",
            Self::Programs => "package",
            Self::File => "shield",
            Self::Parts => "chip",
        }
    }

    pub fn spot(self) -> Spot {
        match self {
            Self::Slow if STORE => Spot::In(Page::Check),
            Self::Slow => Spot::In(Page::Slow),
            Self::Full => Spot::Clean(CleanTab::Junk),
            Self::Broken if STORE => Spot::Repair(RepairTab::Net),
            Self::Broken => Spot::Repair(RepairTab::Fix),
            Self::Play => Spot::Games(GameTab::Mine),
            Self::Programs => Spot::Programs(ProgramTab::Install),
            Self::File => Spot::In(Page::Files),
            Self::Parts => Spot::Parts,
        }
    }

    /// How else a person says it, for the search. In the languages of the window.
    pub fn words(self) -> &'static str {
        match self {
            Self::Slow => {
                "lento lenta despacio tarda atascado rapido acelerar cuelga slow faster speed up lent ralenti rapide بطيء تسريع"
            }
            Self::Full => {
                "espacio lleno disco borrar limpiar basura full disk clean free up space plein nettoyer liberer مساحة ممتلئ تنظيف"
            }
            Self::Broken => {
                "arreglar reparar problema error fallo sonido wifi broken fix repair problem panne reparer probleme إصلاح مشكلة"
            }
            Self::Parts => {
                "componentes piezas procesador grafica ram memoria specs hardware cpu gpu composants materiel قطع مواصفات"
            }
            Self::Play => "juegos jugar partida fps games play gaming jeux jouer ألعاب لعب",
            Self::Programs => {
                "programas aplicaciones apps instalar quitar desinstalar install uninstall programs logiciels installer برامج تثبيت"
            }
            Self::File => {
                "virus antivirus seguro malware peligroso descargado virustotal safe file scan fichier sur فيروس آمن ملف"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Advice {
    Startup,
    Settings,
    Clean,
    Check,
}

impl Advice {
    pub const ALL: [Self; 4] = [Self::Startup, Self::Settings, Self::Clean, Self::Check];

    pub fn name(self) -> &'static str {
        match self {
            Self::Startup => "Que se abran menos programas al encender",
            Self::Settings => "Poner los ajustes recomendados",
            Self::Clean => "Borrar lo que sobra",
            Self::Check => "¿Sigue lento? Revisar el PC",
        }
    }

    pub fn drawing(self) -> &'static str {
        match self {
            Self::Startup => "power",
            Self::Settings => "light_bulb",
            Self::Clean => "broom",
            Self::Check => "heart_pulse",
        }
    }

    pub fn button(self) -> &'static str {
        match self {
            Self::Startup => "Elegir",
            Self::Settings => "Ponerlos",
            Self::Clean => "Limpiar",
            Self::Check => "Revisar",
        }
    }

    /// Where it is done. `None`: in the guide itself, that asks before.
    pub fn spot(self) -> Option<Spot> {
        match self {
            Self::Startup => Some(Spot::Optimize(Tab::Startup)),
            Self::Settings => None,
            Self::Clean => Some(Spot::Clean(CleanTab::Junk)),
            Self::Check => Some(Spot::In(Page::Check)),
        }
    }
}

#[derive(Debug, Default)]
pub struct Guide {
    /// The steps that the person went to. Only they know when they have chosen enough.
    seen: HashSet<Advice>,
    /// They are in one of the steps, and will want to come back.
    is_away: bool,
}

impl Guide {
    pub fn is_away(&self) -> bool {
        self.is_away
    }

    pub fn is_seen(&self, step: Advice) -> bool {
        self.seen.contains(&step)
    }

    pub fn go(&mut self, step: Advice) {
        self.seen.insert(step);
        self.is_away = true;
    }

    pub fn leave(&mut self) {
        self.is_away = false;
    }
}
