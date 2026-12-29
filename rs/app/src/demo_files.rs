//! Made-up files, one for each word. Nothing of this PC is read.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use optieleven_core::files::answer::{Defender, Signature};
use optieleven_core::files::read::{Origin, ReadError, Seen};
use optieleven_core::files::virustotal::{Known, Trouble};

use crate::files::Signed;
use crate::guard::Tools;
use crate::key::{Key, Whose};

struct Example {
    name: &'static str,
    signer: Option<&'static str>,
    host: Option<&'static str>,
    /// How many flag it and how many looked. `None`: VirusTotal does not know it.
    engines: Option<(u32, u32)>,
}

/// In the order in which they are "chosen".
const EXAMPLES: [Example; 6] = [
    Example {
        name: "instalador.exe",
        signer: Some("Example"),
        host: Some("example.com"),
        engines: Some((0, 71)),
    },
    Example { name: "utilidad-rara.exe", signer: Some("Persona"), host: None, engines: None },
    Example {
        name: "mod-gratis.zip",
        signer: None,
        host: Some("mods.example.net"),
        engines: Some((3, 66)),
    },
    Example {
        name: "factura.pdf.exe",
        signer: None,
        host: Some("correo.example.org"),
        engines: Some((41, 70)),
    },
    Example { name: OPEN, signer: None, host: None, engines: None },
    Example {
        name: "un-nombre-muy-largo-que-no-cabe-en-la-tarjeta-de-la-respuesta-final-v2.zip",
        signer: None,
        host: Some("downloads.example.com"),
        engines: Some((0, 68)),
    },
];

/// Another program is using it.
const OPEN: &str = "abierto.docx";

pub struct DemoTools {
    pace: Duration,
    next: AtomicUsize,
    key: Mutex<Option<Key>>,
}

impl DemoTools {
    pub fn new(pace: Duration) -> Self {
        let key = Mutex::new(Key::new(Whose::VirusTotal, &"0".repeat(64)));
        Self { pace, next: AtomicUsize::new(0), key }
    }
}

fn example(path: &Path) -> &'static Example {
    let name = path.file_name().unwrap_or_default();
    EXAMPLES.iter().find(|example| name == example.name).unwrap_or(&EXAMPLES[1])
}

impl Tools for DemoTools {
    fn choose(&self) -> Option<PathBuf> {
        let next = self.next.fetch_add(1, Ordering::Relaxed);
        Some(Path::new(r"C:\Demo").join(EXAMPLES[next % EXAMPLES.len()].name))
    }

    fn target(&self, _: &Path) -> Option<PathBuf> {
        None
    }

    fn read(&self, path: &Path, _: &dyn Fn() -> bool) -> Result<Seen, ReadError> {
        std::thread::sleep(self.pace);
        let example = example(path);
        if example.name == OPEN {
            return Err(ReadError::Busy);
        }
        let place = EXAMPLES.iter().position(|e| e.name == example.name).unwrap_or(0);
        Ok(Seen { sha256: format!("{place:064}"), size: 1 << 20, head: Vec::new() })
    }

    fn signed(&self, path: &Path) -> Signed {
        std::thread::sleep(self.pace / 2);
        let example = example(path);
        let signature =
            example.signer.map_or(Signature::None, |who| Signature::Valid(who.to_string()));
        let host = |host: &str| Origin { zone: 3, host: Some(host.to_string()) };
        Signed { signature, origin: example.host.map(host) }
    }

    fn scan(&self, _: &Path, _: &dyn Fn() -> bool) -> Defender {
        std::thread::sleep(self.pace * 2);
        Defender::Clean
    }

    fn ask(&self, sha256: &str, _: &Key) -> Result<Option<Known>, Trouble> {
        std::thread::sleep(self.pace * 3);
        let place: usize = sha256.trim_start_matches('0').parse().unwrap_or(0);
        let engines = EXAMPLES[place].engines;
        Ok(engines.map(|(flagged, asked)| Known { flagged, asked, days: Some(900) }))
    }

    fn show(&self, _: &Path) {}

    fn browse(&self, _: &str) {}

    fn load_key(&self) -> Option<Key> {
        self.key.lock().ok()?.clone()
    }

    fn save_key(&self, key: Option<&Key>) -> std::io::Result<()> {
        if let Ok(mut kept) = self.key.lock() {
            *kept = key.cloned();
        }
        Ok(())
    }
}
