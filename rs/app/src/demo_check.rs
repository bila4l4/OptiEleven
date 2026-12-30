//! A made-up PC with some things wrong. Nothing of this PC is read, and nothing goes out.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use optieleven_core::check::ai::{Left, Model, Trouble};
use optieleven_core::check::facts::*;
use optieleven_core::check::rules::{Part, Place};

use crate::check::Brain;
use crate::doctor::Doctor;
use crate::key::Key;

pub struct DemoDoctor {
    pace: Duration,
    brain: Mutex<Brain>,
    checks: AtomicUsize,
}

impl DemoDoctor {
    pub fn new(pace: Duration) -> Self {
        Self { pace, brain: Mutex::new(Brain::Ours), checks: AtomicUsize::new(0) }
    }
}

const CPU: &str = "AMD Ryzen 7 7800X3D";

fn disk(number: u32, letter: char, name: &str, health: Health) -> Disk {
    let size = 1000 * GB;
    let volumes = vec![Volume { letter, free: 212 * GB, size }];
    Disk {
        number,
        name: name.into(),
        health,
        hard: number > 0,
        size,
        volumes,
        windows: number == 0,
    }
}

pub fn facts() -> Facts {
    let card = "NVIDIA GeForce RTX 4070".to_string();
    let stick = |part: &str| Stick {
        bytes: 16 * GB,
        speed: 4800,
        part: part.into(),
        kind: StickKind::Desktop,
    };
    Facts {
        shape: Some(Shape::Tower),
        windows: Some(Version { build: 26200, name: "25H2".into(), of_people: true, today: 20816 }),
        cpu: Some(CPU.into()),
        cards: Some(vec![Card {
            name: card.clone(),
            maker: Some(Maker::Nvidia),
            own: true,
            driver_months: Some(14),
            heat: Some(47),
        }]),
        ram: Some(Ram { bytes: 32 * GB, sticks: vec![stick("CMK32GX5M2B6000C36"); 2] }),
        disks: Some(vec![
            disk(0, 'C', "Example SSD", Health::Good),
            disk(1, 'D', "Example HDD", Health::Failing),
        ]),
        screens: Some(vec![Screen {
            main: true,
            width: 2560,
            height: 1440,
            hz: 60,
            best: 165,
            card,
            own_card: true,
        }]),
        battery: None,
        plugged: Some(true),
        crashes: Some(Crashes { reads: vec![(1, 14)], ..Crashes::default() }),
        antivirus: Some(Antivirus {
            defender: true,
            defender_days: 9,
            threats: Vec::new(),
            other: None,
        }),
        firewall: Some(true),
        updates: Some(Updates {
            days: 9,
            restart: false,
            failed: Some(Failed { name: "KB5135566".into(), code: "0x800f081f".into() }),
        }),
        days_on: Some(2),
        startup: Some(vec![Startup { from: From::User, name: "Example".into(), gone: true }]),
        odd: Some(Vec::new()),
        devices: Some(Vec::new()),
        cable: Some(1000),
        tweaks: 0,
    }
}

/// A laptop with nothing wrong.
pub fn laptop() -> Facts {
    let mut facts = facts();
    facts.shape = Some(Shape::Laptop);
    facts.disks = Some(vec![disk(0, 'C', "Example SSD", Health::Good)]);
    facts.crashes = Some(Crashes::default());
    facts.startup = Some(Vec::new());
    if let Some(ram) = &mut facts.ram {
        ram.sticks.iter_mut().for_each(|stick| stick.speed = 6000);
    }
    for card in facts.cards.iter_mut().flatten() {
        card.driver_months = Some(1);
    }
    for screen in facts.screens.iter_mut().flatten() {
        screen.best = screen.hz;
    }
    if let Some(antivirus) = &mut facts.antivirus {
        antivirus.defender_days = 0;
    }
    facts
}

impl Doctor for DemoDoctor {
    fn shape(&self) -> Option<Shape> {
        Some(Shape::Tower)
    }

    fn look(&self, looked: &dyn Fn(Part)) -> Facts {
        let parts = [Part::Cpu, Part::Ram, Part::Gpu, Part::Disk(0), Part::Screen, Part::Windows];
        for part in parts {
            std::thread::sleep(self.pace / 2);
            looked(part);
        }
        // the second time it is another PC, to see it too
        if self.checks.fetch_add(1, Ordering::Relaxed).is_multiple_of(2) {
            facts()
        } else {
            laptop()
        }
    }

    fn private(&self) -> Vec<String> {
        Vec::new()
    }

    fn brain(&self) -> Brain {
        self.brain.lock().map_or(Brain::None, |brain| *brain)
    }

    fn ask(&self, text: &str, _: Model) -> Result<(String, Option<Left>), Trouble> {
        std::thread::sleep(self.pace * 4);
        let is_question = !text.contains(r#""question": """#);
        let said = serde_json::json!({
            "summary": "Example. Example example, example example.",
            "answer": if is_question { "Example. Example example, example example." } else { "" },
            "points": [
                {"key": "disk-1", "why": "Example example."},
                {"key": "screen-1", "why": "Example example example."},
            ],
        });
        Ok((said.to_string(), Some(Left { reports: 0, questions: 3 })))
    }

    fn open(&self, _: Place) {}

    fn site(&self, _: Maker) {}

    fn browse(&self, _: &str) {}

    fn copy(&self, _: &str) -> bool {
        true
    }

    fn save_key(&self, key: Option<&Key>) -> std::io::Result<()> {
        if let Ok(mut brain) = self.brain.lock() {
            // without one, to see the card that asks for it
            *brain = if key.is_some() { Brain::Own } else { Brain::None };
        }
        Ok(())
    }
}
