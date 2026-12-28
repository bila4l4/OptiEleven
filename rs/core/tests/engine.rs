use std::path::PathBuf;

use optieleven_core::catalog::{self, Tweak};
use optieleven_core::engine::{Change, Engine, Special};
use optieleven_core::fake::FakeSystem;
use optieleven_core::store::{Backup, Store};
use optieleven_core::system::{Kind, Level, RegState, Result, ServiceState, System};
use serde_json::{Value, json};

struct Pc {
    sys: FakeSystem,
    store: Store,
    _folder: tempfile::TempDir,
}

impl Pc {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(&folder.path().join("backup.json")).unwrap();
        Self { sys: FakeSystem::default(), store, _folder: folder }
    }
    fn engine(&mut self) -> Engine<'_> {
        Engine {
            sys: &mut self.sys,
            store: &mut self.store,
            other_account: false,
            specials: |_| Some(Box::new(Flag)),
        }
    }
    /// Everything a tweak can change.
    fn state(&self) -> impl PartialEq + std::fmt::Debug + use<> {
        (self.sys.reg.clone(), self.sys.services.clone(), self.sys.tasks.clone())
    }
}

/// A script that turns a value on, and notes something in the copy while it applies.
struct Flag;
const FLAG: (&str, &str) = (r"HKLM:\SOFTWARE\Flag", "On");

impl Special for Flag {
    fn check(&self, sys: &dyn System, _: Option<&Backup>) -> Result<Option<bool>> {
        Ok(Some(sys.reg(FLAG.0, FLAG.1)?.exists))
    }
    fn backup(&self, _: &dyn System) -> Result<Value> {
        Ok(json!({ "Prev": "before" }))
    }
    fn apply(&self, sys: &mut dyn System, custom: &mut Value) -> Result<()> {
        custom["Created"] = "new".into();
        sys.set_reg(FLAG.0, FLAG.1, &json!(1), Kind::DWord)
    }
    fn undo(&self, sys: &mut dyn System, backup: Option<&Backup>) -> Result<()> {
        assert_eq!(backup.unwrap().custom, json!({ "Prev": "before", "Created": "new" }));
        sys.delete_reg(FLAG.0, FLAG.1)
    }
}

fn all() -> Vec<Tweak> {
    catalog::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../OptiEleven/tools/tweaks"))
        .tweaks
}

fn tweak(id: &str) -> Tweak {
    all().into_iter().find(|t| t.id == id).unwrap()
}

/// One value, one service and one task, with something that only an old version changed.
fn sample() -> Tweak {
    let folder = tempfile::tempdir().unwrap();
    let json = json!({
        "id": "sample", "category": "Test", "order": 1, "name": { "es": "Muestra" }, "summary": { "es": "x" },
        "risk": "safe", "presets": [], "reversible": true, "undo": { "type": "snapshot" }, "actions": [
            { "registry": r"HKLM:\SOFTWARE\S", "name": "A", "type": "DWord", "value": 1, "default": 0 },
            { "registry": r"HKLM:\SOFTWARE\S", "name": "B", "type": "String", "value": "x", "default": null },
            { "registry": r"HKLM:\SOFTWARE\S", "name": "Old", "type": "DWord", "value": 1, "default": null, "undoOnly": true },
            { "service": "Svc", "startup": "Disabled", "default": "Manual" },
            { "task": r"\T\One" }
        ]
    });
    std::fs::write(folder.path().join("s.tweak.json"), json.to_string()).unwrap();
    catalog::load(folder.path()).tweaks.remove(0)
}

fn sample_pc() -> Pc {
    let mut pc = Pc::new();
    pc.sys.set_reg(r"HKLM:\SOFTWARE\S", "A", &json!(5), Kind::DWord).unwrap();
    pc.sys.add_service("Svc", 2, true);
    pc.sys.add_task(r"\T\One", true);
    pc
}

#[test]
fn every_tweak_goes_and_comes_back() {
    let tweaks: Vec<Tweak> =
        all().into_iter().filter(|t| !t.retired && t.special.is_none()).collect();
    assert_eq!(tweaks.len(), 32);
    for t in &tweaks {
        let mut pc = Pc::new();
        for r in t.actions.reg.iter().step_by(2) {
            pc.sys.set_reg(&r.path, &r.name, &json!("antes"), Kind::ExpandString).unwrap();
        }
        for (i, s) in t.actions.services.iter().enumerate() {
            // one of them is not in this Windows
            if i != 1 {
                pc.sys.add_service(&s.name, if i % 2 == 0 { 2 } else { 3 }, i % 4 == 0);
            }
        }
        for (i, task) in t.actions.tasks.iter().enumerate() {
            pc.sys.add_task(task, i % 2 == 0);
        }
        let before = pc.state();
        assert_eq!(pc.engine().check(t).unwrap(), Some(false), "{}", t.id);
        pc.engine().apply(t).unwrap();
        assert_eq!(pc.engine().check(t).unwrap(), Some(true), "{}", t.id);
        assert!(pc.store.has(&t.id));
        assert_eq!(pc.engine().changes(t, false).unwrap(), [], "{}", t.id);
        assert!(!pc.engine().changes(t, true).unwrap().is_empty(), "{}", t.id);
        pc.engine().undo(t).unwrap();
        assert_eq!(pc.state(), before, "{}", t.id);
        assert!(!pc.store.has(&t.id));
        assert_eq!(pc.sys.logged, [], "{}", t.id);
    }
}

#[test]
fn applying_twice_keeps_the_first_copy() {
    let (mut pc, t) = (sample_pc(), sample());
    let before = pc.state();
    pc.engine().apply(&t).unwrap();
    pc.engine().apply(&t).unwrap();
    pc.engine().undo(&t).unwrap();
    assert_eq!(pc.state(), before);
}

#[test]
fn undo_without_a_copy() {
    let (mut pc, t) = (Pc::new(), sample());
    pc.sys.set_reg(r"HKLM:\SOFTWARE\S", "A", &json!(1), Kind::DWord).unwrap();
    pc.sys.set_reg(r"HKLM:\SOFTWARE\S", "B", &json!("x"), Kind::String).unwrap();
    pc.sys.add_service("Svc", 4, false);
    pc.sys.add_task(r"\T\One", false);
    pc.engine().undo(&t).unwrap();
    assert_eq!(pc.sys.reg(r"HKLM:\SOFTWARE\S", "A").unwrap().value, json!(0));
    assert!(!pc.sys.reg(r"HKLM:\SOFTWARE\S", "B").unwrap().exists);
    assert_eq!(pc.sys.service("Svc").unwrap().unwrap().start, 3);
    assert!(pc.sys.task(r"\T\One").unwrap().unwrap().enabled);
}

#[test]
fn stops_halfway() {
    let (mut pc, t) = (sample_pc(), sample());
    let before = pc.state();
    pc.sys.fail_on.insert("Svc".into());
    assert!(pc.engine().apply(&t).is_err());
    assert_eq!(pc.store.get("sample").unwrap().unwrap().reg[0].value, json!(5));
    // undo cannot finish either: the copy has to stay
    assert!(pc.engine().undo(&t).is_err());
    assert!(pc.store.has("sample"));
    pc.sys.fail_on.clear();
    pc.engine().apply(&t).unwrap();
    pc.engine().undo(&t).unwrap();
    assert_eq!(pc.state(), before);
}

#[test]
fn ignores_what_is_not_its_own() {
    let (mut pc, t) = (sample_pc(), sample());
    pc.engine().apply(&t).unwrap();
    pc.sys.add_service("Other", 3, false);
    let mut copy = pc.store.get("sample").unwrap().unwrap();
    let evil = (r"HKLM:\SOFTWARE\Evil", "Run");
    copy.reg.push(RegState {
        path: evil.0.into(),
        name: evil.1.into(),
        exists: true,
        value: json!("x.exe"),
        kind: Some(Kind::String),
    });
    copy.services.push(ServiceState { name: "Other".into(), start: 4, delayed: false });
    // the same place, written in another way, is its own
    copy.reg[0].path = copy.reg[0].path.to_uppercase();
    pc.store.save("sample", &copy).unwrap();
    pc.engine().undo(&t).unwrap();
    assert!(!pc.sys.reg(evil.0, evil.1).unwrap().exists);
    assert_eq!(pc.sys.service("Other").unwrap().unwrap().start, 3);
    assert_eq!(pc.sys.reg(r"HKLM:\SOFTWARE\S", "A").unwrap().value, json!(5));
    assert_eq!(pc.sys.logged.iter().filter(|(level, _)| *level == Level::Warn).count(), 2);
}

#[test]
fn a_start_type_that_no_one_sets_is_skipped() {
    let (mut pc, t) = (sample_pc(), sample());
    pc.engine().apply(&t).unwrap();
    let mut copy = pc.store.get("sample").unwrap().unwrap();
    copy.services[0].start = 0; // starts with the PC: only for drivers
    pc.store.save("sample", &copy).unwrap();
    pc.engine().undo(&t).unwrap();
    assert_eq!(pc.sys.service("Svc").unwrap().unwrap().start, 4);
}

#[test]
fn undo_only() {
    let (mut pc, t) = (sample_pc(), sample());
    let old = (r"HKLM:\SOFTWARE\S", "Old");
    pc.engine().apply(&t).unwrap();
    assert!(!pc.sys.reg(old.0, old.1).unwrap().exists);
    // an old version did change it
    pc.sys.set_reg(old.0, old.1, &json!(1), Kind::DWord).unwrap();
    assert!(!pc.engine().changes(&t, true).unwrap().iter().any(|c| c.what.ends_with("Old")));
    let mut copy = pc.store.get("sample").unwrap().unwrap();
    copy.reg.push(RegState {
        path: old.0.into(),
        name: old.1.into(),
        exists: false,
        value: Value::Null,
        kind: None,
    });
    pc.store.save("sample", &copy).unwrap();
    assert!(pc.engine().changes(&t, true).unwrap().iter().any(|c| c.what.ends_with("Old")));
    pc.engine().undo(&t).unwrap();
    assert!(!pc.sys.reg(old.0, old.1).unwrap().exists);
}

#[test]
fn retired() {
    let (mut pc, mut t) = (sample_pc(), sample());
    pc.engine().apply(&t).unwrap();
    t.retired = true;
    pc.sys.delete_reg(r"HKLM:\SOFTWARE\S", "A").unwrap();
    assert_eq!(pc.engine().check(&t).unwrap(), Some(true));
    pc.engine().undo(&t).unwrap();
    assert_eq!(pc.engine().check(&t).unwrap(), Some(false));
    let before = pc.state();
    let error = pc.engine().apply(&t).unwrap_err();
    assert_eq!(error.message, "Retirado, no se aplica: Muestra");
    assert_eq!(pc.state(), before);
}

#[test]
fn other_account() {
    let (mut pc, mut t) = (sample_pc(), sample());
    pc.engine().apply(&t).unwrap();
    let before = pc.state();
    t.per_user = true;
    let mut engine = pc.engine();
    engine.other_account = true;
    assert_eq!(engine.check(&t).unwrap(), None);
    assert_eq!(engine.changes(&t, true).unwrap(), []);
    assert!(engine.apply(&t).is_err());
    assert!(engine.undo(&t).is_err());
    assert_eq!(pc.state(), before);
    assert!(pc.store.has("sample"));
}

#[test]
fn does_not_apply_to_this_pc() {
    let (mut pc, mut t) = (Pc::new(), sample());
    t.actions.reg.clear();
    assert_eq!(pc.engine().check(&t).unwrap(), None);
}

#[test]
fn changes_text() {
    let mut pc = Pc::new();
    let first = pc.engine().changes(&tweak("priv-telemetry"), false).unwrap().remove(0);
    let change = |what: &str, before: &str, after: &str| Change {
        what: what.into(),
        before: before.into(),
        after: after.into(),
    };
    assert_eq!(
        first,
        change(r"HKLM\Policies\Windows\DataCollection\AllowTelemetry", "(no existe)", "0 (DWord)")
    );

    let (mut pc, t) = (sample_pc(), sample());
    assert_eq!(
        pc.engine().changes(&t, false).unwrap(),
        [
            change(r"HKLM\SOFTWARE\S\A", "5 (DWord)", "1 (DWord)"),
            change(r"HKLM\SOFTWARE\S\B", "(no existe)", "x (String)"),
            change("servicio Svc", "auto (retrasado)", "disabled"),
            change(r"tarea \T\One", "activa", "desactivada"),
        ]
    );
}

#[test]
fn special_goes_and_comes_back() {
    let (mut pc, mut t) = (sample_pc(), sample());
    t.special = Some("flag.tweak.ps1".into());
    let before = pc.state();
    pc.engine().apply(&t).unwrap();
    assert_eq!(pc.engine().check(&t).unwrap(), Some(true));
    pc.engine().undo(&t).unwrap();
    assert_eq!(pc.state(), before);
}

#[test]
fn what_a_special_noted_stays_if_it_fails() {
    let (mut pc, mut t) = (sample_pc(), sample());
    t.special = Some("flag.tweak.ps1".into());
    pc.sys.fail_on.insert(format!("{}\\{}", FLAG.0, FLAG.1));
    assert!(pc.engine().apply(&t).is_err());
    assert_eq!(pc.store.get("sample").unwrap().unwrap().custom["Created"], "new");
}

#[test]
fn an_unknown_special_changes_nothing() {
    let (mut pc, mut t) = (sample_pc(), sample());
    t.special = Some("odd.tweak.ps1".into());
    let before = pc.state();
    let mut engine = pc.engine();
    engine.specials = |_| None;
    assert!(engine.check(&t).is_err());
    assert!(engine.apply(&t).is_err());
    assert_eq!(pc.state(), before);
    assert!(!pc.store.has("sample"));
}

#[test]
fn nothing_changes_without_a_copy() {
    let (mut pc, t) = (sample_pc(), sample());
    let before = pc.state();
    pc._folder.close().unwrap(); // the copy cannot be saved
    pc._folder = tempfile::tempdir().unwrap();
    assert!(pc.engine().apply(&t).is_err());
    assert_eq!(pc.state(), before);
}

#[test]
fn sees_the_copy_that_another_program_saved() {
    let (mut pc, t) = (sample_pc(), sample());
    let before = pc.state();
    // the icon opens the copies, and then the window applies
    let mut icon = Store::open(&pc._folder.path().join("backup.json")).unwrap();
    pc.engine().apply(&t).unwrap();
    let sys = &mut pc.sys;
    let mut engine = Engine { sys, store: &mut icon, other_account: false, specials: |_| None };
    engine.apply(&t).unwrap();
    engine.undo(&t).unwrap();
    assert_eq!(pc.state(), before);
}

#[test]
fn a_task_only_administrators_can_read() {
    let t = tweak("priv-telemetry");
    let task = t.actions.tasks[0].clone();
    let mut pc = Pc::new();
    pc.sys.add_task(&task, true);
    pc.sys.hidden.insert(task.clone());
    let changes = pc.engine().changes(&t, false).unwrap();
    let line = changes.iter().find(|c| c.what.starts_with("tarea ")).unwrap();
    assert_eq!((line.before.as_str(), line.after.as_str()), ("?", "desactivada"));
    assert_eq!(pc.engine().check(&t).unwrap(), Some(false));
    // it goes by what it can see
    for r in &t.actions.reg {
        pc.sys.set_reg(&r.path, &r.name, &r.value, r.kind).unwrap();
    }
    assert_eq!(pc.engine().check(&t).unwrap(), Some(true));
    // but a copy without that task would lose it
    assert!(pc.engine().apply(&t).is_err());
    assert!(!pc.store.has(&t.id));
    // any other problem is still a problem
    pc.sys.hidden.clear();
    assert_eq!(pc.engine().check(&t).unwrap(), Some(false));
}

#[test]
fn a_tweak_that_grew_in_a_new_version_is_undone_whole() {
    let new = sample();
    let mut old = new.clone();
    old.actions.reg.truncate(1);
    old.actions.services.clear();
    old.actions.tasks.clear();
    let mut pc = Pc::new();
    pc.sys.set_reg(r"HKLM:\SOFTWARE\S", "B", &json!("mine"), Kind::String).unwrap();
    pc.sys.add_service("Svc", 2, true);
    pc.sys.add_task(r"\T\One", true);
    let before = pc.state();
    pc.engine().apply(&old).unwrap();
    pc.engine().apply(&new).unwrap();
    pc.engine().apply(&new).unwrap(); // and what it notes is still the first
    pc.engine().undo(&new).unwrap();
    assert_eq!(pc.state(), before);
}

#[test]
fn undo_does_not_write_the_defaults_over_copies_that_cannot_be_used() {
    let mut pc = Pc::new();
    pc.store.lost = Some("Hay copias antiguas".into());
    let before = pc.state();
    assert_eq!(pc.engine().undo(&sample()).unwrap_err().message, "Hay copias antiguas");
    assert_eq!(pc.state(), before);
}
