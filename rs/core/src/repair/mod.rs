//! What Windows can repair by itself. A closed list: each one runs programs of Windows with fixed arguments.

use serde::{Deserialize, Serialize};

use crate::clean::Side;

pub mod battery;
pub mod crashes;
pub mod person;
pub mod run;

const PREFIX: &str = "repair|";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Repair {
    /// The files of Windows, with DISM and SFC.
    Files,
    /// The network, as when Windows was new.
    Network,
    /// What Windows Update keeps.
    Updates,
    /// The errors of the disk of Windows.
    Disk,
    /// The old versions that the updates leave.
    Components,
    /// The cache of the names of the Internet.
    Names,
    /// The cache of the Store.
    Store,
    /// The pictures of the desktop and the taskbar.
    Icons,
}

impl Repair {
    pub const ALL: [Self; 8] = [
        Self::Files,
        Self::Network,
        Self::Updates,
        Self::Disk,
        Self::Components,
        Self::Names,
        Self::Store,
        Self::Icons,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Network => "network",
            Self::Updates => "updates",
            Self::Disk => "disk",
            Self::Components => "components",
            Self::Names => "names",
            Self::Store => "store",
            Self::Icons => "icons",
        }
    }

    pub fn id(self) -> String {
        format!("{PREFIX}{}", self.name())
    }

    pub fn of(id: &str) -> Option<Self> {
        let name = id.strip_prefix(PREFIX)?;
        Self::ALL.into_iter().find(|repair| repair.name() == name)
    }

    /// The name, as the window and the history have it.
    pub fn text(self) -> &'static str {
        match self {
            Self::Files => "Reparar los archivos de Windows",
            Self::Network => "Restablecer la red",
            Self::Updates => "Restablecer Windows Update",
            Self::Disk => "Comprobar el disco",
            Self::Components => "Quitar componentes antiguos",
            Self::Names => "Vaciar la caché de DNS",
            Self::Store => "Vaciar la caché de Microsoft Store",
            Self::Icons => "Rehacer los iconos",
        }
    }

    /// Who does it. The Store and the pictures are of each account: with another one, it would repair the wrong ones.
    pub fn side(self) -> Side {
        if matches!(self, Self::Store | Self::Icons) { Side::Person } else { Side::Windows }
    }
}

/// How a repair ended, when it could be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ending {
    /// It was all right.
    Nothing,
    Fixed,
    /// Something could not be fixed.
    Stays,
    /// Windows ends it when the PC starts again.
    Restart,
    /// It is done, and there was nothing to look for.
    Done,
}

/// How far it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Going {
    /// The first is the 1.
    pub step: u8,
    pub steps: u8,
    /// Of this step.
    pub percent: u8,
}
