//! The menu: few places, each one for something that a person wants to do, with the parts of the pages that are for it.
//! A page keeps its state and its work wherever its parts are shown.

use crate::edition::STORE;
use crate::play::GameTab;
use crate::programs::ProgramTab;
use crate::repair::RepairTab;
use crate::space::CleanTab;
use crate::spots::Spot;
use crate::state::{Page, Tab};
use crate::tools::ToolTab;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Home,
    Fix,
    Space,
    Optimize,
    Games,
    Programs,
    Protect,
    Undo,
    Settings,
}

impl Area {
    pub const ALL: [Self; 9] = [
        Self::Home,
        Self::Fix,
        Self::Space,
        Self::Optimize,
        Self::Games,
        Self::Programs,
        Self::Protect,
        Self::Undo,
        Self::Settings,
    ];

    /// The ones of this edition.
    pub fn shown() -> &'static [Self] {
        const WHOLE: &[Area] = &Area::ALL;
        const IN_STORE: &[Area] = &[
            Area::Home,
            Area::Fix,
            Area::Space,
            Area::Games,
            Area::Programs,
            Area::Protect,
            Area::Settings,
        ];
        if STORE { IN_STORE } else { WHOLE }
    }

    /// The ones at the bottom of the menu: they are not for doing something with the PC.
    pub fn is_last(self) -> bool {
        matches!(self, Self::Undo | Self::Settings)
    }

    /// In Spanish, like all the texts in the code.
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Inicio",
            Self::Fix if STORE => "Revisar el PC",
            Self::Fix => "Revisar y reparar",
            Self::Space => "Liberar espacio",
            Self::Optimize => "Optimizar",
            Self::Games => "Juegos",
            Self::Programs if STORE => "Herramientas de Windows",
            Self::Programs => "Programas",
            Self::Protect => "Protección",
            Self::Undo => "Deshacer cambios",
            Self::Settings => "Configuración",
        }
    }

    /// One word, for a menu with little room.
    pub fn short(self) -> &'static str {
        match self {
            Self::Fix if STORE => "Revisar",
            Self::Fix => "Reparar",
            Self::Programs if STORE => "Windows",
            Self::Space => "Espacio",
            Self::Undo => "Deshacer",
            Self::Settings => "Opciones",
            other => other.name(),
        }
    }

    /// What it is for.
    pub fn about(self) -> &'static str {
        match self {
            Self::Home | Self::Settings => "",
            Self::Fix if STORE => "Mira qué le pasa a tu PC y qué puedes hacer.",
            Self::Games if STORE => "Mira cómo irán tus juegos en este PC.",
            Self::Programs if STORE => "Las que Windows trae y cuesta encontrar.",
            Self::Protect if STORE => "Comprueba un archivo antes de abrirlo.",
            Self::Fix => "Mira qué le pasa a tu PC y arréglalo.",
            Self::Space => "Borra lo que sobra y mira qué ocupa más.",
            Self::Optimize => "Ajustes de Windows. Los que cambies se pueden deshacer.",
            Self::Games => "Mira cómo irán tus juegos y prepara el PC para jugar.",
            Self::Programs => "Instala, actualiza y quita programas.",
            Self::Protect => "Comprueba archivos y evita que otros programas molesten.",
            Self::Undo => "Lo que ha cambiado OptiEleven. Cada ajuste vuelve a como estaba.",
        }
    }

    pub fn drawing(self) -> &'static str {
        match self {
            Self::Home => "house",
            Self::Fix => "heart_pulse",
            Self::Space => "broom",
            Self::Optimize => "rocket",
            Self::Games => "video_game",
            Self::Programs => "package",
            Self::Protect => "shield",
            Self::Undo => "history",
            Self::Settings => "gear",
        }
    }

    /// Its parts, the first one first, with their names. One that is alone needs no name.
    pub fn parts(self) -> &'static [(Spot, &'static str)] {
        if STORE { self.parts_in_store() } else { self.all_parts() }
    }

    fn parts_in_store(self) -> &'static [(Spot, &'static str)] {
        match self {
            Self::Fix => &[
                (Spot::In(Page::Check), "Revisión"),
                (Spot::Repair(RepairTab::Net), "Internet"),
                (Spot::Repair(RepairTab::Crashes), "Fallos y reinicios"),
                (Spot::Parts, "Qué lleva mi PC"),
            ],
            Self::Games => &[(Spot::Games(GameTab::Mine), "")],
            Self::Programs => &[(Spot::Tools(ToolTab::Shortcuts), "")],
            Self::Protect => &[(Spot::In(Page::Files), "")],
            Self::Optimize | Self::Undo => &[],
            Self::Home | Self::Space | Self::Settings => self.all_parts(),
        }
    }

    fn all_parts(self) -> &'static [(Spot, &'static str)] {
        match self {
            Self::Home => &[(Spot::In(Page::Home), "")],
            Self::Fix => &[
                (Spot::In(Page::Check), "Revisión"),
                (Spot::Repair(RepairTab::Fix), "Arreglar"),
                (Spot::Repair(RepairTab::Net), "Internet"),
                (Spot::Repair(RepairTab::Crashes), "Fallos y reinicios"),
                (Spot::Parts, "Qué lleva mi PC"),
            ],
            Self::Space => &[
                (Spot::Clean(CleanTab::Junk), "Basura"),
                (Spot::Clean(CleanTab::Large), "Archivos grandes"),
                (Spot::Clean(CleanTab::Same), "Repetidos"),
                (Spot::Clean(CleanTab::Disk), "Qué ocupa el disco"),
            ],
            Self::Optimize => &[
                (Spot::Optimize(Tab::Recommended), "Recomendados"),
                (Spot::Optimize(Tab::Performance), "Rapidez"),
                (Spot::Optimize(Tab::Looks), "Aspecto de Windows"),
                (Spot::Optimize(Tab::Privacy), "Privacidad y apps"),
            ],
            Self::Games => &[
                (Spot::Games(GameTab::Mine), "Mis juegos"),
                (Spot::Games(GameTab::Session), "Antes de jugar"),
                (Spot::Games(GameTab::Fps), "Medir FPS"),
                (Spot::Optimize(Tab::Games), "Ajustes para jugar"),
            ],
            Self::Programs => &[
                (Spot::Programs(ProgramTab::Install), "Instalar"),
                (Spot::Programs(ProgramTab::Update), "Actualizar"),
                (Spot::Programs(ProgramTab::Remove), "Desinstalar"),
                (Spot::Optimize(Tab::Startup), "Al encender el PC"),
                (Spot::Tools(ToolTab::Shortcuts), "De Windows"),
            ],
            Self::Protect => &[
                (Spot::In(Page::Files), "Comprobar un archivo"),
                (Spot::Tools(ToolTab::Popups), "Ventanas molestas"),
                (Spot::Tools(ToolTab::Defaults), "Programas de siempre"),
            ],
            Self::Undo => &[(Spot::In(Page::History), "")],
            Self::Settings => &[(Spot::In(Page::Settings), "")],
        }
    }

    pub fn first(self) -> Spot {
        self.parts()[0].0
    }

    /// Where a part is shown. The guides are in none: from them, the whole menu takes to another place.
    pub fn of(spot: Spot) -> Option<Self> {
        Self::ALL.into_iter().find(|area| area.parts().iter().any(|(part, _)| *part == spot))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn each_part_of_each_page_is_in_one_place() {
        let mut all = vec![Spot::Parts];
        let alone = [Page::Home, Page::Check, Page::Files, Page::History, Page::Settings];
        all.extend(alone.map(Spot::In));
        all.extend(GameTab::ALL.map(Spot::Games));
        all.extend(RepairTab::ALL.map(Spot::Repair));
        all.extend(CleanTab::ALL.map(Spot::Clean));
        all.extend(ProgramTab::ALL.map(Spot::Programs));
        all.extend(ToolTab::ALL.map(Spot::Tools));
        all.extend(Tab::ALL.map(Spot::Optimize));
        for spot in &all {
            let places = Area::ALL.iter().flat_map(|area| area.all_parts());
            assert_eq!(places.filter(|(part, _)| part == spot).count(), 1, "{spot:?}");
        }
        assert_eq!(Area::ALL.iter().map(|area| area.all_parts().len()).sum::<usize>(), all.len());
    }

    #[test]
    fn the_store_has_nothing_that_needs_permission() {
        let hidden = [Area::Optimize, Area::Undo];
        for area in Area::ALL {
            let parts = area.parts_in_store();
            assert_eq!(parts.is_empty(), hidden.contains(&area), "{area:?}");
            for (spot, _) in parts {
                assert!(area.all_parts().iter().any(|(own, _)| own == spot), "{spot:?}");
                let needs = matches!(
                    spot,
                    Spot::Optimize(_)
                        | Spot::Programs(_)
                        | Spot::Repair(RepairTab::Fix)
                        | Spot::Games(GameTab::Session | GameTab::Fps)
                        | Spot::Tools(ToolTab::Popups | ToolTab::Defaults)
                        | Spot::In(Page::History)
                );
                assert!(!needs, "{spot:?}");
            }
        }
        assert!(Area::shown().iter().all(|area| !area.parts().is_empty()));
    }

    #[test]
    fn each_place_has_its_own_name_and_its_own_drawing() {
        let names: BTreeSet<_> = Area::ALL.map(Area::name).into();
        let shorts: BTreeSet<_> = Area::ALL.map(Area::short).into();
        let drawings: BTreeSet<_> = Area::ALL.map(Area::drawing).into();
        assert_eq!([names.len(), shorts.len(), drawings.len()], [Area::ALL.len(); 3]);
        assert!(drawings.iter().all(|name| crate::art::file(name).is_some()));
    }
}
