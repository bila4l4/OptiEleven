//! The state of the page that deletes what is not needed.

use std::collections::BTreeMap;

use optieleven_core::clean::{Junk, Side};

use crate::edition::STORE;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CleanMessage {
    /// How much there is. `None`: Windows does not let the window look.
    Measured(Junk, Option<u64>),
    Pick(Junk, bool),
    Start,
    /// How many bytes are gone, since that one began.
    Freed(Junk, Side, u64),
    Ended(Junk, Option<String>),
    /// All of that side.
    SideEnded(Side, Option<String>),
}

/// What it asks: the state of the window sends it to who does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CleanOrder {
    Measure,
    Person(Vec<Junk>),
    /// For the administrator program.
    Windows(Vec<Junk>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    Measuring,
    /// Only the administrator program can look.
    Hidden,
    Bytes(u64),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub junk: Junk,
    pub amount: Amount,
    pub picked: bool,
    /// It is being deleted, or waits for its turn.
    pub busy: bool,
    pub problem: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Clean {
    items: Vec<Item>,
    freed: BTreeMap<(Junk, bool), u64>,
    person: bool,
    windows: bool,
    /// The person has cleaned since the page was opened.
    ended: bool,
}

/// What is of Windows is only deleted by an administrator.
fn is_here(junk: Junk) -> bool {
    !STORE || junk.is_of(Side::Person)
}

impl Default for Clean {
    fn default() -> Self {
        let item = |junk: Junk| Item {
            junk,
            amount: Amount::Measuring,
            picked: junk.is_usual(),
            busy: false,
            problem: None,
        };
        Self {
            items: Junk::ALL.into_iter().filter(|junk| is_here(*junk)).map(item).collect(),
            freed: BTreeMap::new(),
            person: false,
            windows: false,
            ended: false,
        }
    }
}

impl Clean {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn is_working(&self) -> bool {
        self.person || self.windows
    }

    pub fn is_measuring(&self) -> bool {
        self.items.iter().any(|item| item.amount == Amount::Measuring)
    }

    /// Of the ones that are chosen, what is known.
    pub fn total(&self) -> u64 {
        let picked = self.items.iter().filter(|item| item.picked);
        picked.map(|item| if let Amount::Bytes(bytes) = item.amount { bytes } else { 0 }).sum()
    }

    /// There is more in the ones that are chosen than what is known.
    pub fn is_more(&self) -> bool {
        self.items.iter().any(|item| item.picked && item.amount == Amount::Hidden)
    }

    pub fn can_start(&self) -> bool {
        !self.is_working() && self.items.iter().any(|item| item.picked)
    }

    pub fn empties_bin(&self) -> bool {
        self.items
            .iter()
            .any(|item| item.junk == Junk::Bin && item.picked && item.amount != Amount::Bytes(0))
    }

    /// Since the last time that the person pressed the button.
    pub fn freed(&self) -> u64 {
        self.freed.values().sum()
    }

    pub fn has_ended(&self) -> bool {
        self.ended && !self.is_working()
    }

    pub fn has_problems(&self) -> bool {
        self.items.iter().any(|item| item.problem.is_some())
    }

    /// Each time that the person goes to the page.
    pub fn enter(&mut self) -> Vec<CleanOrder> {
        if self.is_working() {
            return Vec::new();
        }
        self.ended = false;
        self.measure()
    }

    fn measure(&mut self) -> Vec<CleanOrder> {
        vec![CleanOrder::Measure]
    }

    pub fn update(&mut self, message: CleanMessage) -> Vec<CleanOrder> {
        match message {
            CleanMessage::Measured(junk, _) if !is_here(junk) => {}
            CleanMessage::Measured(junk, bytes) => {
                self.item(junk).amount = bytes.map_or(Amount::Hidden, Amount::Bytes);
            }
            CleanMessage::Pick(junk, picked) => {
                if !self.is_working() {
                    self.item(junk).picked = picked;
                    self.ended = false;
                }
            }
            CleanMessage::Start if self.can_start() => return self.start(),
            CleanMessage::Start => {}
            CleanMessage::Freed(junk, side, bytes) => {
                self.freed.insert((junk, side == Side::Windows), bytes);
            }
            CleanMessage::Ended(junk, problem) => {
                let item = self.item(junk);
                item.busy = false;
                item.problem = problem.or(item.problem.take());
            }
            CleanMessage::SideEnded(side, why) => {
                match side {
                    Side::Person => self.person = false,
                    Side::Windows => self.windows = false,
                }
                for item in &mut self.items {
                    if item.busy && item.junk.is_of(side) {
                        item.busy = false;
                        item.problem = why.clone().or(item.problem.take());
                    }
                }
                if !self.is_working() {
                    self.ended = true;
                    return self.measure();
                }
            }
        }
        Vec::new()
    }

    fn start(&mut self) -> Vec<CleanOrder> {
        self.freed.clear();
        self.ended = false;
        for item in &mut self.items {
            item.problem = None;
            item.busy = item.picked;
        }
        let of = |side: Side| {
            let items = self.items.iter().filter(|item| item.picked && item.junk.is_of(side));
            items.map(|item| item.junk).collect::<Vec<_>>()
        };
        let (person, mut windows) = (of(Side::Person), of(Side::Windows));
        if STORE {
            windows.clear();
        }
        (self.person, self.windows) = (!person.is_empty(), !windows.is_empty());
        let mut orders = Vec::new();
        if self.person {
            orders.push(CleanOrder::Person(person));
        }
        if self.windows {
            orders.push(CleanOrder::Windows(windows));
        }
        orders
    }

    fn item(&mut self, junk: Junk) -> &mut Item {
        self.items.iter_mut().find(|item| item.junk == junk).expect("all of them are there")
    }
}

/// The name and what it is, in Spanish.
pub fn words(junk: Junk) -> [&'static str; 2] {
    match junk {
        Junk::Temp => {
            ["Temporales de tus programas", "Lo que dejan sin borrar. Lo de hoy no se toca."]
        }
        Junk::WindowsTemp => ["Temporales de Windows", "Lo de las últimas 24 horas no se toca."],
        Junk::Updates => [
            "Descargas de Windows Update",
            "Instaladores que Windows ya ha usado o puede volver a bajar.",
        ],
        Junk::Delivery => {
            ["Copias de actualizaciones para otros PC", "Windows las guarda para compartirlas."]
        }
        Junk::Dumps => [
            "Informes de errores",
            "Sirven para saber por qué falló algo. Bórralos si todo va bien.",
        ],
        Junk::Shaders => [
            "Sombreadores de los juegos",
            "Se rehacen solos, pero la primera partida irá a tirones. Útil si cambias de gráfica.",
        ],
        Junk::Browsers => [
            "Caché de los navegadores",
            "No toca contraseñas, historial ni sesiones. El que esté abierto se deja como está.",
        ],
        Junk::Apps => [
            "Caché de Discord y Steam",
            "Se baja otra vez al usarlos. Si están abiertos, no se toca.",
        ],
        Junk::Logs => ["Registros de Windows", "Notas de instalaciones y reparaciones antiguas."],
        Junk::Thumbnails => {
            ["Miniaturas del Explorador", "Se vuelven a crear al abrir las carpetas."]
        }
        Junk::Bin => ["Papelera de reciclaje", "Se vacía entera y no se puede recuperar."],
    }
}
