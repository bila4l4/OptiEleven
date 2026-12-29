//! Reading is safe on any PC. What writes runs only on GitHub runners: `cargo test -- --include-ignored`.

use optieleven_core::catalog;
use optieleven_core::engine::Engine;
use optieleven_core::real::RealSystem;
use optieleven_core::special::special;
use optieleven_core::store::Store;
use optieleven_core::system::{Kind, Level, System};
use serde_json::json;

const VERSION: &str = r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion";

fn real() -> RealSystem {
    RealSystem::new(Box::new(|_: Level, _: &str| {}))
}

/// The tests that write call this too: `--include-ignored` typed on a normal PC must not change it.
fn only_on_a_runner() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"), "changes Windows");
}

#[test]
fn reads_this_pc() {
    let sys = real();
    let build = sys.reg(VERSION, "CurrentBuild").unwrap();
    assert_eq!((build.exists, build.kind), (true, Some(Kind::String)));
    assert!(build.value.as_str().unwrap().parse::<u32>().unwrap() >= 20000);
    let major = sys.reg(VERSION, "CurrentMajorVersionNumber").unwrap();
    assert_eq!(major.value, json!(10));

    assert!(!sys.reg(VERSION, "OptiEleven-None").unwrap().exists);
    assert!(!sys.reg(r"HKCU:\Software\OptiEleven-None\Deeper", "x").unwrap().exists);
    assert!(sys.reg(r"HKXX:\Software", "x").is_err());
}

#[test]
fn not_allowed_is_not_missing() {
    // only SYSTEM may read this key, also when the tests run as administrator
    let result = real().reg(r"HKLM:\SECURITY\Policy", "x");
    assert_eq!(result.unwrap_err().code, Some(5));
}

#[test]
fn reads_services_and_tasks() {
    let sys = real();
    let log = sys.service("EventLog").unwrap().unwrap();
    assert_eq!((log.name.as_str(), log.start), ("EventLog", 2));
    assert_eq!(sys.service("OptiEleven-None").unwrap(), None);
    let task = r"\Microsoft\Windows\Time Synchronization\SynchronizeTime";
    assert_eq!(sys.task(task).unwrap().unwrap().task, task);
    assert_eq!(sys.task(r"\Microsoft\Windows\OptiEleven-None").unwrap(), None);
    assert_eq!(sys.task(r"\OptiEleven-None\x").unwrap(), None);
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn every_kind_comes_back_from_the_registry() {
    only_on_a_runner();
    let mut sys = real();
    let key = format!(r"HKCU:\Software\OptiEleven-Test\{}", std::process::id());
    let cases = [
        (Kind::DWord, json!(-1)),
        (Kind::QWord, json!(5000000000_i64)),
        (Kind::String, json!("Telemetría")),
        (Kind::ExpandString, json!("%SystemRoot%\\x")),
        (Kind::MultiString, json!(["a", "ñ"])),
        (Kind::Binary, json!([0, 255])),
    ];
    for (kind, value) in cases {
        sys.set_reg(&key, "N", &value, kind).unwrap();
        let state = sys.reg(&key, "N").unwrap();
        assert_eq!((state.exists, state.kind, state.value), (true, Some(kind), value));
    }
    sys.delete_reg(&key, "N").unwrap();
    assert!(!sys.reg(&key, "N").unwrap().exists);
    sys.delete_reg(&key, "N").unwrap();
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_service_goes_and_comes_back() {
    only_on_a_runner();
    let mut sys = real();
    let before = sys.service("MapsBroker").unwrap().expect("this service is in every Windows");
    sys.set_service("MapsBroker", 4, false).unwrap();
    assert_eq!(sys.service("MapsBroker").unwrap().unwrap().start, 4);
    sys.set_service("MapsBroker", 2, true).unwrap();
    let delayed = sys.service("MapsBroker").unwrap().unwrap();
    assert_eq!((delayed.start, delayed.delayed), (2, true));
    sys.set_service("MapsBroker", before.start, before.delayed).unwrap();
    assert_eq!(sys.service("MapsBroker").unwrap().unwrap().start, before.start);
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_task_goes_and_comes_back() {
    only_on_a_runner();
    let mut sys = real();
    let task = r"\Microsoft\Windows\Maps\MapsUpdateTask";
    let before = sys.task(task).unwrap().expect("this task is in every Windows");
    for enabled in [!before.enabled, before.enabled] {
        sys.set_task(task, enabled).unwrap();
        assert_eq!(sys.task(task).unwrap().unwrap().enabled, enabled);
    }
}

// ---------- power and apps

const USB: (&str, &str) =
    ("2a737441-1930-4402-8d77-b2bebba308a3", "48e6b7a6-50f5-4782-a5d4-53bb8f07e226");
const NOBODY: &str = "11111111-2222-3333-4444-555555555555";

fn is_guid(text: &str) -> bool {
    let lengths: Vec<_> = text.split('-').map(str::len).collect();
    lengths == [8, 4, 4, 4, 12] && text == text.to_lowercase()
}

#[test]
fn reads_the_power_settings() {
    let sys = real();
    let plan = sys.power_plan().unwrap();
    assert!(is_guid(&plan), "{plan}");
    // as powercfg writes it: 2.9 compares it as text
    let powercfg = std::process::Command::new("powercfg").arg("/getactivescheme").output().unwrap();
    assert!(String::from_utf8_lossy(&powercfg.stdout).contains(&plan));
    assert!(sys.has_power_plan(&plan));
    assert!(!sys.has_power_plan(NOBODY));
    assert!(!sys.has_power_plan("; calc"));
    assert!(sys.power_setting(&plan, USB.0, USB.1).unwrap().is_some_and(|value| value <= 1));
    assert_eq!(sys.power_setting(&plan, USB.0, NOBODY).unwrap(), None);
    assert!(is_guid(&sys.power_mode().unwrap()));
}

#[test]
fn reads_the_apps() {
    let apps = real().apps().unwrap();
    // part of every Windows 11, and of the server that the tests run on
    assert!(!apps.is_empty());
    assert!(apps.iter().all(|app| !app.contains('_')), "names, not packages: {apps:?}");
    // Windows does not let anyone remove it
    assert!(!apps.iter().any(|app| app == "Microsoft.Windows.ShellExperienceHost"));
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_key_goes_with_all_that_is_below() {
    only_on_a_runner();
    let mut sys = real();
    let top = r"HKCU:\Software\OptiEleven.test.key";
    sys.set_reg(&format!(r"{top}\a\b"), "", &json!(""), Kind::String).unwrap();
    sys.set_reg(&format!("{top}.other"), "N", &json!(1), Kind::DWord).unwrap();
    sys.delete_key(top).unwrap();
    assert!(!sys.reg(&format!(r"{top}\a\b"), "").unwrap().exists);
    assert!(sys.reg(&format!("{top}.other"), "N").unwrap().exists);
    sys.delete_key(top).unwrap(); // not there: fine
    sys.delete_key(&format!("{top}.other")).unwrap();
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn power_settings_go_and_come_back() {
    only_on_a_runner();
    let mut sys = real();
    let plan = sys.power_plan().unwrap();
    let before = sys.power_setting(&plan, USB.0, USB.1).unwrap().unwrap();
    for value in [1 - before, before] {
        sys.set_power_setting(&plan, USB.0, USB.1, value).unwrap();
        assert_eq!(sys.power_setting(&plan, USB.0, USB.1).unwrap(), Some(value));
        assert_eq!(sys.power_plan().unwrap(), plan);
    }
    assert!(sys.set_power_plan(NOBODY).is_err());
    assert!(sys.delete_power_plan(NOBODY).is_err());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn memory_compression_comes_back() {
    only_on_a_runner();
    real().set_memory_compression(true).unwrap();
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn an_app_that_is_not_there_is_not_a_problem() {
    only_on_a_runner();
    assert!(real().remove_apps(&["OptiEleven.NoSuchApp"]).unwrap().is_empty());
}

#[test]
fn every_tweak_can_be_read_on_this_pc() {
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(&folder.path().join("backup.json")).unwrap();
    let mut sys = real();
    let engine =
        Engine { sys: &mut sys, store: &mut store, other_account: false, specials: special };
    let tweaks = concat!(env!("CARGO_MANIFEST_DIR"), "/../../OptiEleven/tools/tweaks");
    let tweaks = catalog::load(tweaks.as_ref()).tweaks;
    assert_eq!(tweaks.len(), 63);
    for t in &tweaks {
        let state = engine.check(t).unwrap_or_else(|e| panic!("{}: {}", t.id, e.message));
        let changes = engine.changes(t, false).unwrap();
        // applied means that there is nothing left to change, in what this account can see
        if !t.retired && state == Some(true) {
            let seen: Vec<_> = changes.iter().filter(|c| c.before != "?").collect();
            assert!(seen.is_empty(), "{}: {seen:?}", t.id);
        }
    }
}

/// Windows Server has no restore points: there, what counts is that it says why and leaves the limit as it was.
#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn makes_a_restore_point_or_says_why_not() {
    only_on_a_runner();
    const LIMIT: (&str, &str) = (
        r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore",
        "SystemRestorePointCreationFrequency",
    );
    let mut sys = real();
    let before = sys.reg(LIMIT.0, LIMIT.1).unwrap();
    let made = sys.restore_point();
    println!("restore point: {made:?}");
    if let Err(e) = made {
        assert!(!e.message.is_empty());
    }
    assert_eq!(sys.reg(LIMIT.0, LIMIT.1).unwrap(), before);
}

// ---------- the fixes of the check of the PC

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_dead_program_stops_opening_and_comes_back() {
    use optieleven_core::check::facts::From;
    use optieleven_core::check::fixes::{is_on, startup};
    use optieleven_core::opening;
    only_on_a_runner();
    let mut sys = real();
    let run = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run";
    let name = "OptiEleven-Dead";
    sys.set_reg(run, name, &json!(r#""C:\OptiEleven-None\gone.exe" -x"#), Kind::String).unwrap();
    assert!(opening::is_there(&sys, From::User, name) && is_on(&sys, From::User, name));
    let found = |all: Vec<opening::Opens>| all.into_iter().find(|one| one.name == name).unwrap();
    let one = found(opening::all());
    assert!(one.gone && one.on && one.title == name);
    let tweak = startup(From::User, name).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(&folder.path().join("backup.json")).unwrap();
    let mut engine =
        Engine { sys: &mut sys, store: &mut store, other_account: false, specials: special };
    assert_eq!(engine.check(&tweak).unwrap(), Some(false));
    engine.apply(&tweak).unwrap();
    assert_eq!(engine.check(&tweak).unwrap(), Some(true));
    let approved = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    assert_eq!(engine.sys.reg(approved, name).unwrap().value[0], json!(3));
    assert!(!found(opening::all()).on);
    engine.undo(&tweak).unwrap();
    assert!(!engine.sys.reg(approved, name).unwrap().exists);
    sys.delete_reg(run, name).unwrap();
}

/// The runners have Defender with some parts turned off by their owner: it works, or says why in our words.
#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn defender_answers() {
    use optieleven_core::check::rules::DefenderJob;
    only_on_a_runner();
    let mut sys = real();
    for job in [DefenderJob::On, DefenderJob::Update] {
        let answer = sys.defender(job);
        println!("{job:?}: {answer:?}");
        if let Err(error) = answer {
            assert!(error.message.ends_with('.') && !error.message.contains("0x"), "{error:?}");
        }
    }
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn cleans_what_is_of_windows() {
    use optieleven_core::clean::Junk;
    use std::os::windows::fs::FileTimesExt;
    use std::time::{Duration, SystemTime};
    only_on_a_runner();
    let temp = std::path::PathBuf::from(std::env::var("SystemRoot").unwrap()).join("Temp");
    let (old, new) = (temp.join("OptiEleven-old.tmp"), temp.join("OptiEleven-new.tmp"));
    for path in [&old, &new] {
        std::fs::write(path, vec![7; 5000]).unwrap();
    }
    // both dates count: installers take out files with their old date
    let week_ago = SystemTime::now() - Duration::from_secs(7 * 24 * 3600);
    let times = std::fs::FileTimes::new().set_modified(week_ago).set_created(week_ago);
    std::fs::File::options().write(true).open(&old).unwrap().set_times(times).unwrap();
    let mut sys = real();
    assert!(sys.clean(Junk::WindowsTemp, &mut |_| {}).unwrap() >= 5000);
    assert!(!old.exists() && new.exists(), "what is of today stays");
    std::fs::remove_file(new).unwrap();
    for junk in [Junk::Delivery, Junk::Dumps, Junk::Updates] {
        let answer = sys.clean(junk, &mut |_| {});
        println!("{junk:?}: {answer:?}");
        if let Err(error) = answer {
            assert!(error.message.ends_with('.') && !error.message.contains("0x"), "{error:?}");
        }
    }
    // what Windows Update needs is on again
    let update = sys.service("wuauserv").unwrap().unwrap();
    assert_ne!(update.start, 4, "{update:?}");
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_file_goes_to_the_recycle_bin() {
    use optieleven_core::disk::bin::recycle;
    only_on_a_runner();
    let home = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap());
    let folder = home.join("OptiEleven-test");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("one.bin"), vec![1; 3000]).unwrap();
    std::fs::write(folder.join("two.bin"), vec![2; 3000]).unwrap();
    recycle(&folder.join("one.bin")).unwrap();
    assert!(!folder.join("one.bin").exists() && folder.join("two.bin").exists());
    recycle(&folder).unwrap();
    assert!(!folder.exists());
    assert!(recycle(&home.join("AppData")).is_err(), "what the programs need is never sent");
    assert!(home.join("AppData").exists());
}
