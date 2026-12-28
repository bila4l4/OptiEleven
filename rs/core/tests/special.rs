use std::path::PathBuf;

use optieleven_core::catalog::{self, Tweak};
use optieleven_core::engine::{Done, Engine, Mode, all_changes, run};
use optieleven_core::fake::FakeSystem;
use optieleven_core::history::History;
use optieleven_core::special::special;
use optieleven_core::store::{Backup, Store};
use optieleven_core::system::{Kind, Level, System};
use serde_json::{Value, json};

const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const OTHER: &str = "11111111-1111-1111-1111-111111111111";
const USB: &str = "2a737441-1930-4402-8d77-b2bebba308a3/48e6b7a6-50f5-4782-a5d4-53bb8f07e226";

struct Pc {
    sys: FakeSystem,
    store: Store,
    history: History,
    all: Vec<Tweak>,
    _folder: tempfile::TempDir,
}

impl Pc {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let mut sys = FakeSystem { plan: BALANCED.into(), ..FakeSystem::default() };
        for plan in [BALANCED, OTHER] {
            sys.plans.insert(plan.into(), [(USB.to_string(), 1)].into());
        }
        let tweaks =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../OptiEleven/tools/tweaks");
        Self {
            sys,
            store: Store::open(&folder.path().join("backup.json")).unwrap(),
            history: History::open(&folder.path().join("history.jsonl"), &[]),
            all: catalog::load(&tweaks).tweaks,
            _folder: folder,
        }
    }
    fn run(&mut self, ids: &[&str], mode: Mode) -> Vec<Result<Done, String>> {
        let mut engine = Engine {
            sys: &mut self.sys,
            store: &mut self.store,
            other_account: false,
            specials: special,
        };
        let outcomes = run(&mut engine, &self.history, &self.all, ids, mode, &mut |_, _| {});
        outcomes.into_iter().map(|o| o.result.map_err(|e| e.message)).collect()
    }
    fn apply(&mut self, id: &str) {
        assert_eq!(self.run(&[id], Mode::Apply), [Ok(Done::Changed)], "{id}");
        assert_eq!(self.run(&[id], Mode::Apply), [Ok(Done::AlreadyThere)], "{id}");
    }
    fn undo(&mut self, id: &str) {
        assert_eq!(self.run(&[id], Mode::Undo), [Ok(Done::Changed)], "{id}");
        assert!(!self.store.has(id));
    }
    /// As an older version left it, with this in the copy.
    fn applied_before(&mut self, id: &str, custom: Value) {
        self.store.save(id, &Backup { custom, ..Backup::default() }).unwrap();
    }
    fn usb(&self, plan: &str) -> u32 {
        self.sys.plans[plan][USB]
    }
}

#[test]
fn all_specials_exist() {
    let missing: Vec<_> = Pc::new()
        .all
        .iter()
        .filter_map(|t| t.special.clone())
        .filter(|file| special(file).is_none())
        .collect();
    assert_eq!(missing, Vec::<String>::new());
    assert!(special("odd.tweak.ps1").is_none());
}

#[test]
fn a_power_setting_goes_and_comes_back() {
    let mut pc = Pc::new();
    pc.apply("lat-usb");
    assert_eq!(pc.usb(BALANCED), 0);
    let custom = pc.store.get("lat-usb").unwrap().unwrap().custom;
    assert_eq!(custom, json!({ "Prev": 1, "Scheme": BALANCED }));
    pc.undo("lat-usb");
    assert_eq!((pc.usb(BALANCED), pc.usb(OTHER)), (1, 1));
}

#[test]
fn a_power_setting_comes_back_in_the_plan_it_was_changed_in() {
    let mut pc = Pc::new();
    pc.apply("lat-usb");
    pc.sys.set_power_plan(OTHER).unwrap();
    pc.sys.plans.get_mut(OTHER).unwrap().insert(USB.into(), 0);
    pc.undo("lat-usb");
    assert_eq!((pc.usb(BALANCED), pc.usb(OTHER)), (1, 1));

    // and that plan may be gone
    pc.sys.set_power_plan(BALANCED).unwrap();
    pc.apply("lat-usb");
    pc.sys.set_power_plan(OTHER).unwrap();
    pc.sys.delete_power_plan(BALANCED).unwrap();
    pc.undo("lat-usb");
    assert_eq!(pc.usb(OTHER), 1);
}

#[test]
fn a_power_setting_this_pc_does_not_have() {
    let mut pc = Pc::new();
    pc.sys.plans.get_mut(BALANCED).unwrap().clear();
    let t = pc.all.iter().find(|t| t.id == "lat-usb").unwrap().clone();
    let engine =
        Engine { sys: &mut pc.sys, store: &mut pc.store, other_account: false, specials: special };
    assert_eq!(engine.check(&t).unwrap(), None);
}

#[test]
fn power_mode() {
    let mut pc = Pc::new();
    pc.sys.mode = "961cc777-2547-4f9d-8174-7d86181b8a7a".into();
    pc.apply("perf-powermode");
    assert_eq!(pc.sys.mode, "ded574b5-45a0-4f42-8737-46345c09c238");
    pc.undo("perf-powermode");
    assert_eq!(pc.sys.mode, "961cc777-2547-4f9d-8174-7d86181b8a7a");
    // without a copy: balanced
    pc.run(&["perf-powermode"], Mode::Undo);
    assert_eq!(pc.sys.mode, "00000000-0000-0000-0000-000000000000");
}

#[test]
fn hibernation() {
    let mut pc = Pc::new();
    pc.sys.set_hibernation(true).unwrap();
    pc.apply("perf-hibernate");
    assert_eq!(pc.sys.hibernation, Some(false));
    pc.undo("perf-hibernate");
    assert_eq!(pc.sys.hibernation, Some(true));
}

#[test]
fn memory_compression_only_comes_back() {
    let mut pc = Pc::new();
    pc.applied_before("lat-memcomp", Value::Null);
    pc.undo("lat-memcomp");
    assert_eq!(pc.sys.memory_compression, Some(true));
}

#[test]
fn the_ultimate_plan_goes_away() {
    let created = "22222222-2222-2222-2222-222222222222";
    let with_plan = |prev: &str| {
        let mut pc = Pc::new();
        pc.sys.plans.insert(created.into(), [].into());
        pc.sys.plan = created.into();
        pc.applied_before("perf-ultimate", json!({ "Prev": prev, "Created": created }));
        pc
    };
    let mut pc = with_plan(OTHER);
    pc.undo("perf-ultimate");
    assert_eq!(pc.sys.plan, OTHER);
    assert!(!pc.sys.has_power_plan(created));

    // the one from before is gone: balanced
    let mut pc = with_plan("33333333-3333-3333-3333-333333333333");
    pc.undo("perf-ultimate");
    assert_eq!(pc.sys.plan, BALANCED);
    assert!(!pc.sys.has_power_plan(created));

    // it cannot be deleted: the copy stays, or it would be there for ever
    let mut pc = with_plan(OTHER);
    pc.sys.fail_on.insert(created.into());
    assert!(pc.run(&["perf-ultimate"], Mode::Undo)[0].is_err());
    assert!(pc.store.has("perf-ultimate"));
}

#[test]
fn network_and_graphics_values_come_back() {
    let card = r"HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{1}";
    let gpu = r"HKLM:\SYSTEM\CurrentControlSet\Enum\PCI\X\1\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties";
    let state = |path: &str, name: &str, value: Value| {
        let kind = if value.is_null() { Value::Null } else { "DWord".into() };
        json!({ "Path": path, "Name": name, "Exists": !value.is_null(), "Value": value, "Kind": kind })
    };
    let mut pc = Pc::new();
    for (path, name) in [(card, "TcpAckFrequency"), (card, "TCPNoDelay"), (gpu, "MSISupported")] {
        pc.sys.set_reg(path, name, &json!(1), Kind::DWord).unwrap();
    }
    let evil = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    let climb = r"HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{1}\Deeper";
    pc.applied_before("lat-nagle", json!({ "States": [
        state(card, "TcpAckFrequency", json!(2)), state(card, "TCPNoDelay", Value::Null),
        state(evil, "TCPNoDelay", json!(5)), state(card, "Other", json!(5)), state(climb, "TCPNoDelay", json!(5))
    ] }));
    // a list of one may come alone
    pc.applied_before("lat-msi", json!({ "States": state(gpu, "MSISupported", json!(0)) }));
    pc.undo("lat-nagle");
    pc.undo("lat-msi");
    assert_eq!(pc.sys.reg(card, "TcpAckFrequency").unwrap().value, json!(2));
    assert!(!pc.sys.reg(card, "TCPNoDelay").unwrap().exists);
    assert_eq!(pc.sys.reg(gpu, "MSISupported").unwrap().value, json!(0));
    assert_eq!(pc.sys.reg.len(), 2, "{:?}", pc.sys.reg);
    assert_eq!(pc.sys.logged.iter().filter(|(level, _)| *level == Level::Warn).count(), 3);
}

#[test]
fn removes_only_the_apps_of_the_list() {
    let mut pc = Pc::new();
    pc.sys.apps =
        ["Microsoft.BingNews", "microsoft.people", "Microsoft.Paint"].map(String::from).into();
    let t = pc.all.iter().find(|t| t.id == "app-debloat").unwrap().clone();
    let engine =
        Engine { sys: &mut pc.sys, store: &mut pc.store, other_account: false, specials: special };
    let changes = engine.changes(&t, false).unwrap();
    assert_eq!(
        changes.iter().map(|c| c.what.as_str()).collect::<Vec<_>>(),
        ["appx Microsoft.BingNews", "appx Microsoft.People"]
    );
    pc.apply("app-debloat");
    assert_eq!(pc.sys.apps, ["Microsoft.Paint"]);
    assert!(!pc.store.has("app-debloat"));
    assert_eq!(pc.run(&["app-debloat"], Mode::Undo), [Ok(Done::CannotUndo)]);
}

#[test]
fn an_app_that_stays_is_said_and_the_rest_go() {
    let mut pc = Pc::new();
    pc.sys.apps = ["Microsoft.BingNews", "Microsoft.People"].map(String::from).into();
    pc.sys.fail_on.insert("Microsoft.BingNews".into());
    let error = pc.run(&["app-debloat"], Mode::Apply).remove(0).unwrap_err();
    assert!(error.contains("Microsoft.BingNews"), "{error}");
    assert_eq!(pc.sys.apps, ["Microsoft.BingNews"]);
}

const CAPTURE: (&str, &str) =
    (r"HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled");

fn with_xbox(capture: Option<i32>) -> Pc {
    let mut pc = Pc::new();
    pc.sys.apps = vec!["Microsoft.XboxGamingOverlay".into()];
    if let Some(value) = capture {
        pc.sys.set_reg(CAPTURE.0, CAPTURE.1, &value.into(), Kind::DWord).unwrap();
    }
    pc
}

#[test]
fn removing_xbox_turns_capture_off_and_undo_puts_it_back() {
    for before in [Some(1), None, Some(0)] {
        let mut pc = with_xbox(before);
        pc.apply("app-xbox");
        assert_eq!(pc.sys.reg(CAPTURE.0, CAPTURE.1).unwrap().value, json!(0));
        assert_eq!(pc.run(&["app-xbox"], Mode::Undo), [Ok(Done::CannotUndo)]);
        assert_eq!(pc.sys.reg(CAPTURE.0, CAPTURE.1).unwrap().value.as_i64(), before.map(i64::from));
    }
}

#[test]
fn undoing_xbox_and_its_notice_in_one_go() {
    let mut pc = with_xbox(Some(1));
    pc.apply("app-xbox");
    pc.run(&["app-xbox-popup", "app-xbox"], Mode::Undo);
    assert_eq!(pc.sys.reg(CAPTURE.0, CAPTURE.1).unwrap().value, json!(1));
}

#[test]
fn a_problem_with_the_notice_does_not_hide_that_xbox_went() {
    let mut pc = with_xbox(Some(1));
    pc.sys.fail_on.insert(format!("{}\\{}", CAPTURE.0, CAPTURE.1));
    assert_eq!(pc.run(&["app-xbox"], Mode::Apply), [Ok(Done::Changed)]);
    assert!(
        pc.sys
            .logged
            .iter()
            .any(|(level, text)| *level == Level::Warn && text.contains("ms-gamingoverlay"))
    );
}

#[test]
fn onedrive_stays_if_something_would_be_lost() {
    let mut pc = Pc::new();
    pc.sys.onedrive = true;
    pc.sys.onedrive_block = Some("hay archivos en la nube".into());
    assert_eq!(pc.run(&["app-onedrive"], Mode::Apply), [Err("hay archivos en la nube".into())]);
    assert!(pc.sys.onedrive);
    pc.sys.onedrive_block = None;
    pc.apply("app-onedrive");
    assert!(!pc.sys.onedrive);
}

#[test]
fn the_old_menu() {
    let mut pc = Pc::new();
    pc.apply("ui-context");
    let clsid = r"HKCU:\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
    let value = pc.sys.reg(&format!(r"{clsid}\InprocServer32"), "").unwrap();
    assert_eq!((value.value, value.kind), (json!(""), Some(Kind::String)));
    pc.undo("ui-context");
    assert!(pc.sys.reg.is_empty());
}

#[test]
fn games_in_a_window_keep_the_other_options() {
    let list =
        (r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings");
    for (before, during) in [
        (
            Some("AutoHDREnable=1;SwapEffectUpgradeEnable=0;VRROptimizeEnable=0;"),
            "AutoHDREnable=1;VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;",
        ),
        (Some("AutoHDREnable=1;"), "AutoHDREnable=1;SwapEffectUpgradeEnable=1;"),
        (None, "SwapEffectUpgradeEnable=1;"),
    ] {
        let mut pc = Pc::new();
        if let Some(before) = before {
            pc.sys.set_reg(list.0, list.1, &before.into(), Kind::String).unwrap();
        }
        pc.apply("game-windowed");
        assert_eq!(pc.sys.reg(list.0, list.1).unwrap().value, json!(during));
        pc.undo("game-windowed");
        let after = pc.sys.reg(list.0, list.1).unwrap().value;
        let sorted = |text: Option<&str>| {
            let mut parts: Vec<String> =
                text.unwrap_or("").split_terminator(';').map(String::from).collect();
            parts.sort();
            parts
        };
        assert_eq!(sorted(after.as_str()), sorted(before));
        assert_eq!(after.is_null(), before.is_none());
    }
}

#[test]
fn the_notice_goes_even_if_another_xbox_app_stays() {
    let mut pc = with_xbox(Some(1));
    pc.sys.apps.push("Microsoft.GamingApp".into());
    pc.sys.fail_on.insert("Microsoft.GamingApp".into());
    assert!(pc.run(&["app-xbox"], Mode::Apply)[0].is_err());
    assert_eq!(pc.sys.reg(CAPTURE.0, CAPTURE.1).unwrap().value, json!(0));

    // but not if Game Bar itself stays
    let mut pc = with_xbox(Some(1));
    pc.sys.fail_on.insert("Microsoft.XboxGamingOverlay".into());
    assert!(pc.run(&["app-xbox"], Mode::Apply)[0].is_err());
    assert_eq!(pc.sys.reg(CAPTURE.0, CAPTURE.1).unwrap().value, json!(1));
}

#[test]
fn only_the_undo_of_edge_lets_edge_come_back() {
    let edge = (r"HKLM:\SOFTWARE\Microsoft\EdgeUpdate", "DoNotUpdateToEdgeWithChromium");
    let mut pc = Pc::new();
    pc.sys.set_reg(edge.0, edge.1, &json!(1), Kind::DWord).unwrap();
    pc.run(&["app-capabilities"], Mode::Undo);
    assert!(pc.sys.reg(edge.0, edge.1).unwrap().exists);
    pc.run(&["app-edge"], Mode::Undo);
    assert!(!pc.sys.reg(edge.0, edge.1).unwrap().exists);
}

#[test]
fn what_it_will_change_with_xbox_has_its_notice_too() {
    let mut pc = with_xbox(Some(1));
    let lines = |pc: &mut Pc, mode| {
        let engine = Engine {
            sys: &mut pc.sys,
            store: &mut pc.store,
            other_account: false,
            specials: special,
        };
        let changes = |id: &str| {
            let t = pc.all.iter().find(|t| t.id == id).unwrap();
            all_changes(&engine, &pc.all, t, mode).unwrap().len()
        };
        (changes("app-xbox"), changes("app-xbox-popup"), changes("ui-ext"))
    };
    let (xbox, notice, other) = lines(&mut pc, Mode::Apply);
    assert!(notice > 0 && xbox > notice, "{xbox} {notice}");
    assert_eq!(other, 1);
    // undoing it brings the notice back only if it went with this
    let (before, _, _) = lines(&mut pc, Mode::Undo);
    pc.apply("app-xbox");
    let (after, notice, _) = lines(&mut pc, Mode::Undo);
    assert_eq!(after, before + notice);
}
