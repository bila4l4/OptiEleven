//! The icon next to the clock: what it is told, when it frees memory, and one window at a time.

use std::time::Duration;

use optieleven_core::fake::FakeSystem;
use optieleven_core::icon::{Corner, LINK, Screen, Wants, Watch, set_start, starts};
use optieleven_core::ours::{Lock, find};
use optieleven_core::programs::run::target;

#[test]
fn the_icon_reads_what_the_window_saved() {
    let folder = tempfile::tempdir().unwrap();
    let text = r#"{"language":"fr","low_memory":true,"keys":false,"details":true}"#;
    std::fs::write(folder.path().join("settings.json"), text).unwrap();
    let wants = Wants::load(folder.path());
    assert_eq!(wants, Wants { language: Some("fr".into()), low_memory: true, ..Wants::default() });
}

#[test]
fn where_the_meter_is_and_what_it_says() {
    let folder = tempfile::tempdir().unwrap();
    let wants = |text: &str| {
        std::fs::write(folder.path().join("settings.json"), text).unwrap();
        Wants::load(folder.path())
    };
    // one that had 3.0: off, and with the images when it is put
    let old = wants("{}");
    assert!(!old.meter && old.meter_fps);
    assert_eq!(old.meter_corner, Corner::TopRight);
    let new = wants(r#"{"meter":true,"meter_fps":false,"meter_corner":"bottomLeft"}"#);
    assert!(new.meter && !new.meter_fps);
    assert_eq!(new.meter_corner, Corner::BottomLeft);
}

#[test]
fn what_was_chosen_in_2_9_counts_until_3_0_saves_something() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    std::fs::create_dir(&data).unwrap();
    assert_eq!(Wants::load(&data), Wants::default());
    // 2.9 kept them beside the folder of the preferences
    std::fs::write(folder.path().join("keys.txt"), "").unwrap();
    std::fs::write(folder.path().join("auto.txt"), "").unwrap();
    std::fs::write(data.join("lang.txt"), "\u{feff}ar\r\n").unwrap();
    let old =
        Wants { language: Some("ar".into()), low_memory: true, keys: true, ..Wants::default() };
    assert_eq!(Wants::load(&data), old);
    std::fs::write(data.join("settings.json"), "{}").unwrap();
    assert_eq!(Wants::load(&data), Wants::default());
    // half a file is like none
    std::fs::write(data.join("settings.json"), "{\"keys\":").unwrap();
    assert_eq!(Wants::load(&data), old);
}

#[test]
fn memory_is_freed_when_it_is_low_twice_and_not_over_a_game() {
    let minute = |n: u64| Duration::from_secs(60 * n);
    let mut watch = Watch::default();
    assert!(!watch.is_due(0.90, Screen::Free, minute(1)), "it can be a moment");
    assert!(watch.is_due(0.90, Screen::Free, minute(2)));
    assert!(!watch.is_due(0.95, Screen::Free, minute(3)), "it was just done");
    assert!(!watch.is_due(0.95, Screen::Free, minute(31)));
    assert!(watch.is_due(0.95, Screen::Free, minute(32)));

    let mut watch = Watch::default();
    assert!(!watch.is_due(0.90, Screen::Busy, minute(1)));
    assert!(!watch.is_due(0.90, Screen::Busy, minute(2)), "a game is in full screen");
    assert!(watch.is_due(0.90, Screen::Free, minute(3)));

    let mut watch = Watch::default();
    assert!(!watch.is_due(0.90, Screen::Free, minute(1)));
    assert!(!watch.is_due(0.50, Screen::Free, minute(2)));
    assert!(!watch.is_due(0.90, Screen::Free, minute(3)), "it has to be low twice in a row");
}

#[test]
fn it_opens_with_windows_through_a_shortcut() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("OptiEleven-Tray.exe");
    std::fs::write(&program, "").unwrap();
    let mut sys = FakeSystem::default();
    assert!(!starts(&sys, folder.path()));
    set_start(&mut sys, folder.path(), &program, true).unwrap();
    assert!(starts(&sys, folder.path()));
    let link = target(&folder.path().join(LINK)).expect("it is a shortcut");
    assert_eq!(link.file_name(), program.file_name());
}

#[test]
fn turning_it_on_counts_even_if_windows_had_it_off() {
    use optieleven_core::system::{Kind, System};
    use serde_json::Value;
    const APPROVED: &str =
        r"HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("OptiEleven-Tray.exe");
    std::fs::write(&program, "").unwrap();
    std::fs::write(folder.path().join(LINK), "").unwrap();
    let mut sys = FakeSystem::default();
    // what the Task Manager writes when somebody turns it off there
    let off = Value::from(vec![3_u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    sys.set_reg(APPROVED, LINK, &off, Kind::Binary).unwrap();
    assert!(!starts(&sys, folder.path()));
    set_start(&mut sys, folder.path(), &program, true).unwrap();
    assert!(starts(&sys, folder.path()));
}

#[test]
fn a_program_that_is_not_there_does_not_open_with_windows() {
    let folder = tempfile::tempdir().unwrap();
    let mut sys = FakeSystem::default();
    let gone = folder.path().join("OptiEleven-Tray.exe");
    set_start(&mut sys, folder.path(), &gone, true).unwrap_err();
    assert!(!starts(&sys, folder.path()));
}

#[test]
#[ignore = "deletes a file: only on GitHub runners"]
fn turning_it_off_takes_the_shortcut_away() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("OptiEleven-Tray.exe");
    std::fs::write(&program, "").unwrap();
    let mut sys = FakeSystem::default();
    set_start(&mut sys, folder.path(), &program, true).unwrap();
    set_start(&mut sys, folder.path(), &program, false).unwrap();
    assert!(!starts(&sys, folder.path()));
    // and again, when there is nothing to take away
    set_start(&mut sys, folder.path(), &program, false).unwrap();
}

#[test]
fn only_one_of_each_is_open() {
    let first = Lock::take("test-one").expect("nobody has it");
    assert!(Lock::take("test-one").is_none());
    assert!(Lock::take("test-another").is_some());
    drop(first);
    assert!(Lock::take("test-one").is_some());
}

#[test]
fn a_window_of_another_program_is_not_ours() {
    // the desktop always has one with this title, and it is of the Explorer
    assert!(find("Program Manager").is_none());
}
