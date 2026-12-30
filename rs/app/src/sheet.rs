//! The parts of the PC: what is shown of them, and the text that is copied.

use optieleven_core::sheet::Sheet;
use optieleven_core::size::size;
use optieleven_core::words::Words;

#[derive(Clone, Debug, PartialEq)]
pub enum SheetMessage {
    /// The parts, or what was found.
    Show(bool),
    Read(Box<Sheet>),
    Copy,
    Copied(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SheetWork {
    Read,
    Copy(String),
}

#[derive(Clone, Debug, Default)]
pub struct Parts {
    open: bool,
    asked: bool,
    sheet: Option<Sheet>,
    copied: Option<bool>,
}

/// A group, with the name and the value of each line, already in the language of the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: &'static str,
    pub lines: Vec<(String, String)>,
}

impl Parts {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref()
    }

    pub fn copied(&self) -> Option<bool> {
        self.copied
    }

    pub fn update(&mut self, message: SheetMessage, words: &Words) -> Option<SheetWork> {
        match message {
            SheetMessage::Show(open) => {
                (self.open, self.copied) = (open, None);
                if open && !self.asked {
                    self.asked = true;
                    return Some(SheetWork::Read);
                }
            }
            SheetMessage::Read(sheet) => self.sheet = Some(*sheet),
            SheetMessage::Copy => {
                return self.sheet.as_ref().map(|sheet| SheetWork::Copy(text(sheet, words)));
            }
            SheetMessage::Copied(done) => self.copied = Some(done),
        }
        None
    }
}

/// What Windows did not say is not there.
pub fn groups(sheet: &Sheet, words: &Words) -> Vec<Group> {
    let bytes = |bytes| size(bytes, words.language());
    // modules are always whole
    let memory_of = |amount: u64| {
        let whole = amount.is_multiple_of(1 << 30);
        if whole { bytes(amount).replace(",0", "").replace(".0", "") } else { bytes(amount) }
    };
    let line = |name: &str, value: String| (words.t(name), value);
    let state = |on: Option<bool>| {
        on.map_or_else(String::new, |on| words.t(if on { "Activado" } else { "Desactivado" }))
    };
    let join = |all: &[&str]| {
        let all: Vec<&str> = all.iter().filter(|part| !part.is_empty()).copied().collect();
        all.join(" · ")
    };
    let cores = sheet.cores.map_or_else(String::new, |(cores, threads)| {
        words.with("{0} núcleos y {1} hilos", &[&cores.to_string(), &threads.to_string()])
    });
    let memory: u64 = sheet.memory.iter().map(|one| one.bytes).sum();
    let kind = sheet.memory.first().map_or("", |one| one.kind);
    let mut speeds: Vec<u64> = sheet.memory.iter().map(|one| one.speed).collect();
    speeds.retain(|speed| *speed > 0);
    speeds.dedup();
    let speeds: Vec<_> = speeds.iter().map(|speed| format!("{speed} MT/s")).collect();
    let modules: Vec<_> = sheet.memory.iter().map(|one| memory_of(one.bytes)).collect();
    let total = if memory > 0 { join(&[&memory_of(memory), kind]) } else { String::new() };
    let cards = sheet.cards.iter().map(|card| {
        let driver = match (card.driver.is_empty(), card.date.is_empty()) {
            (true, _) => String::new(),
            (false, true) => words.with("Driver {0}", &[&card.driver]),
            (false, false) => words.with("Driver {0}, del {1}", &[&card.driver, &card.date]),
        };
        // a name with nothing beside it is still a card
        (card.name.clone(), if driver.is_empty() { "–".into() } else { driver })
    });
    let disks = sheet
        .disks
        .iter()
        .map(|disk| (disk.name.clone(), join(&[&bytes(disk.bytes), disk.kind, disk.bus])));
    let all = [
        (
            "Sistema",
            vec![
                line("Windows", sheet.windows.clone()),
                line("Equipo", sheet.pc.clone()),
                line("Placa base", sheet.board.clone()),
                line("BIOS / UEFI", sheet.bios.clone()),
            ],
        ),
        ("Procesador", vec![line("Modelo", sheet.processor.clone()), line("Núcleos", cores)]),
        ("Gráficos", cards.collect()),
        (
            "Memoria",
            vec![
                line("Total", total),
                line("Módulos", modules.join(" + ")),
                line("Velocidad", speeds.join(" / ")),
            ],
        ),
        ("Almacenamiento", disks.collect()),
        (
            "Seguridad y juego",
            vec![
                line("Arranque seguro", state(sheet.secure_boot)),
                line("TPM", sheet.tpm.clone()),
                line(
                    "Juegos con antitrampas",
                    anticheat(sheet).map(|what| words.t(what).to_string()).unwrap_or_default(),
                ),
                line("Aislamiento del núcleo", state(sheet.isolation)),
                line("GPU por hardware (HAGS)", state(sheet.card_orders)),
                line("Plan de energía", sheet.plan.clone()),
            ],
        ),
    ];
    let groups = all.into_iter().map(|(name, mut lines)| {
        lines.retain(|(_, value)| !value.is_empty());
        Group { name, lines }
    });
    groups.filter(|group| !group.lines.is_empty()).collect()
}

/// What some games ask for to play online: Call of Duty and Battlefield, with their anti-cheat. It does not say that they will
/// open. Nothing if Windows did not tell one of the two.
fn anticheat(sheet: &Sheet) -> Option<&'static str> {
    Some(match (sheet.secure_boot?, sheet.tpm.as_str()) {
        (_, "") => return None,
        (true, "2.0") => "Tienes lo que suelen pedir",
        (false, "2.0") => "Algunos piden el arranque seguro",
        (true, _) => "Algunos piden un TPM 2.0",
        (false, _) => "Algunos piden arranque seguro y TPM 2.0",
    })
}

/// To paste it in a forum or in a chat of support.
fn text(sheet: &Sheet, words: &Words) -> String {
    let groups = groups(sheet, words).into_iter().map(|group| {
        let lines = group.lines.iter().map(|(name, value)| format!("{name}: {value}\r\n"));
        format!("{}\r\n{}", words.t(group.name), lines.collect::<String>())
    });
    groups.collect::<Vec<_>>().join("\r\n")
}
