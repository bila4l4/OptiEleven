//! The tools on a made-up PC.

use std::time::Duration;

use optieleven_core::check::facts::From;
use optieleven_core::opening::{self, Opens};

use crate::hands::{Hands, Opening};
use crate::icon;

pub struct DemoHands {
    pace: Duration,
}

impl DemoHands {
    pub fn new(pace: Duration) -> Self {
        Self { pace }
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
}
