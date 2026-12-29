//! The tools on a made-up PC.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::Duration;

use optieleven_core::check::facts::From;
use optieleven_core::clean::{Junk, Side};
use optieleven_core::opening::{self, Opens};

use crate::hands::{Hands, Opening};
use crate::icon;

pub struct DemoHands {
    pace: Duration,
    cleaned: Mutex<BTreeSet<Junk>>,
}

impl DemoHands {
    pub fn new(pace: Duration) -> Self {
        Self { pace, cleaned: Mutex::default() }
    }
}

/// The pictures are of programs that are in every Windows.
fn picture(program: &str) -> Option<icon::Icon> {
    let windows = std::env::var_os("SystemRoot")?;
    icon::of(&std::path::Path::new(&windows).join(program))
}

pub fn openings() -> Vec<Opens> {
    let one = |from, name: &str, title: &str, maker: &str, on| Opens {
        from,
        name: name.into(),
        title: title.into(),
        maker: (!maker.is_empty()).then(|| maker.into()),
        path: None,
        on,
        gone: false,
    };
    let mut all = vec![
        one(From::User, "OneDrive", "Microsoft OneDrive", "Microsoft Corporation", true),
        one(From::User, "Discord", "Discord", "Discord Inc.", true),
        one(From::User, "Steam", "Steam", "Valve Corporation", true),
        one(From::Machine, "RtkAudUService", "Realtek HD Audio", "Realtek Semiconductor", true),
        one(From::Machine32, "AdobeGCInvoker", "Adobe GC Invoker Utility", "Adobe Inc.", false),
        one(From::UserFolder, "Notas.lnk", "Notas", "", false),
        Opens { gone: true, ..one(From::User, "Example", "Example", "", true) },
    ];
    opening::sort(&mut all);
    all
}

const MB: u64 = 1 << 20;

/// What there is to clean. `None`: only the administrator program sees it.
const JUNK: [(Junk, Option<u64>); 11] = [
    (Junk::Temp, Some(1434 * MB)),
    (Junk::WindowsTemp, None),
    (Junk::Updates, Some(2355 * MB)),
    (Junk::Delivery, Some(410 * MB)),
    (Junk::Shaders, Some(890 * MB)),
    (Junk::Browsers, Some(1126 * MB)),
    (Junk::Apps, Some(318 * MB)),
    (Junk::Thumbnails, Some(96 * MB)),
    (Junk::Dumps, Some(0)),
    (Junk::Logs, Some(44 * MB)),
    (Junk::Bin, Some(5325 * MB)),
];

/// What the administrator program finds.
pub fn junk_of_windows() -> BTreeMap<Junk, u64> {
    let all = JUNK.into_iter().filter(|(junk, _)| junk.is_of(Side::Windows));
    all.map(|(junk, bytes)| (junk, bytes.unwrap_or(260 * MB))).collect()
}

impl Hands for DemoHands {
    fn openings(&self) -> Vec<Opening> {
        std::thread::sleep(self.pace / 2);
        let pictures = ["explorer.exe", "notepad.exe", "regedit.exe", r"System32\mspaint.exe"];
        let all = openings().into_iter().zip(pictures.into_iter().cycle());
        all.map(|(opens, program)| Opening {
            icon: picture(program).filter(|_| !opens.gone),
            opens,
        })
        .collect()
    }

    fn measure(&self, measured: &(dyn Fn(Junk, Option<u64>) + Sync)) {
        for (junk, bytes) in JUNK {
            std::thread::sleep(self.pace / 8);
            let is_gone = self.cleaned.lock().expect("nobody panics").contains(&junk);
            measured(junk, if is_gone { bytes.map(|_| 0) } else { bytes });
        }
    }

    fn clean(&self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<(), String> {
        let bytes = JUNK.iter().find(|one| one.0 == junk).and_then(|one| one.1).unwrap_or(0);
        for part in 1..=8 {
            std::thread::sleep(self.pace / 6);
            gone(bytes * part / 8);
        }
        self.cleaned.lock().expect("nobody panics").insert(junk);
        Ok(())
    }
}
