//! Reading is safe on any PC. What writes runs only on GitHub runners: `cargo test -- --include-ignored`.

use optieleven_core::real::RealSystem;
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
