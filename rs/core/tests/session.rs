//! The game session: the programs of the person. What the administrator program does is in its own tests.

use std::process::Command;

use optieleven_core::live;
use optieleven_core::real::RealSystem;
use optieleven_core::session::person::{Closed, FILE, Mine, close, open_again, running, trim};
use optieleven_core::session::{self, APPS, App, Rest};
use optieleven_core::system::System;

fn only_on_a_runner() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"), "it changes Windows");
}

#[test]
fn the_list_is_well_made() {
    for app in &APPS {
        assert_eq!(App::find(app.name), Some(app));
        let programs = app.opens.iter().map(|(name, _)| *name).chain(app.others.iter().copied());
        for program in programs {
            assert!(program.ends_with(".exe") && program == program.to_lowercase(), "{program}");
            let of = APPS.iter().filter(|other| other.has(program)).count();
            assert_eq!(of, 1, "{program} is of two");
        }
    }
    // Defender, the sound, the network... are never paused
    let all: Vec<_> = Rest::ALL.into_iter().flat_map(Rest::services).copied().collect();
    let mut sorted = all.clone();
    sorted.sort_unstable();
    let wanted = ["BITS", "DiagTrack", "DoSvc", "Spooler", "SysMain", "WSearch", "wuauserv"];
    assert_eq!(sorted, wanted);
    assert!(Rest::USUAL.iter().all(|rest| Rest::ALL.contains(rest)));
}

#[test]
fn keeps_what_it_closed() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("data").join(FILE);
    assert_eq!(Mine::load(&file), None);
    let apps = vec![Closed { name: "OneDrive".into(), opens: vec![r"C:\a.exe".into()] }];
    let mine = Mine { since: "2026-12-29T21:00:00".into(), apps, freed: 7 };
    mine.save(&file).unwrap();
    assert_eq!(Mine::load(&file), Some(mine));
}

#[test]
fn only_opens_what_is_of_the_list() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("otro.exe");
    std::fs::write(&file, "").unwrap();
    let one = |name: &str, path| Closed { name: name.into(), opens: vec![path] };
    // a program that is not of that one, one that is not there any more, and one that nobody knows
    let gone = folder.path().join("onedrive.exe");
    let all = [one("OneDrive", file.clone()), one("OneDrive", gone), one("Nada", file)];
    assert_eq!(open_again(&all), Vec::<String>::new());
}

#[test]
fn reads_how_the_pc_is_now() {
    let memory = live::memory();
    assert!(memory.total > 1 << 30 && memory.free > 0 && memory.free < memory.total);
    let times = live::times();
    let me = std::process::id();
    assert!(times.keys().any(|(process, _)| *process == me), "{} processes", times.len());
    let load = live::load();
    assert!(load.free.is_some());
    println!("{:?} {load:?} {:?}", live::cards(), running());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn closes_a_program_of_the_list() {
    only_on_a_runner();
    static ONE: App = App {
        name: "Prueba",
        opens: &[("optieleven-prueba.exe", "")],
        others: &[],
        usual: true,
        needs_window: false,
        about: "",
    };
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("OptiEleven-Prueba.exe");
    std::fs::copy(r"C:\Windows\System32\PING.EXE", &program).unwrap();
    let mut child = Command::new(&program).args(["-n", "120", "127.0.0.1"]).spawn().unwrap();
    // without writing it down, nothing is closed
    assert!(close(&[&ONE], &|_| Err(std::io::ErrorKind::PermissionDenied.into())).is_err());
    assert!(child.try_wait().unwrap().is_none());
    let closed = close(&[&ONE], &|_| Ok(())).unwrap();
    assert!(child.wait().is_ok());
    assert_eq!(closed.len(), 1);
    assert!(closed[0].opens[0].ends_with("OptiEleven-Prueba.exe"), "{closed:?}");
    assert_eq!(close(&[&ONE], &|_| Ok(())).unwrap(), []);
    trim();
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn stops_a_service_and_starts_it_again() {
    only_on_a_runner();
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join(session::FILE);
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    // Windows says yes before it is running
    let runs = |sys: &RealSystem| {
        (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            sys.is_running("Spooler")
        })
    };
    sys.run_service("Spooler", true).unwrap();
    assert!(runs(&sys));
    assert_eq!(session::start(&mut sys, &file, &[Rest::Printer], false).unwrap(), [""; 0]);
    assert!(!sys.is_running("Spooler") && file.exists());
    session::end(&mut sys, &file).unwrap();
    assert!(runs(&sys) && !file.exists());
    // one that Windows has started by itself in between is not a problem
    sys.run_service("Spooler", true).unwrap();
}
