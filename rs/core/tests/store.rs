use std::fs;
use std::path::PathBuf;

use optieleven_core::store::{Backup, Store};
use optieleven_core::system::{Kind, RegState, ServiceState, TaskState};
use serde_json::{Value, json};

struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
    fn with(content: &[u8]) -> Self {
        let folder = Self::new();
        fs::write(folder.file(), content).unwrap();
        folder
    }
    fn file(&self) -> PathBuf {
        self.0.path().join("backup.json")
    }
    fn json(&self) -> Value {
        let text = fs::read_to_string(self.file()).unwrap();
        serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap()
    }
    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(self.0.path()).unwrap();
        entries.map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
    }
}

fn copy_of_29() -> Folder {
    Folder::with(include_bytes!("data/backup-29.json"))
}

fn backup(time: &str) -> Backup {
    Backup { time: time.into(), ..Backup::default() }
}

fn reg(path: &str, name: &str, value: Value, kind: Option<Kind>) -> RegState {
    RegState { path: path.into(), name: name.into(), exists: kind.is_some(), value, kind }
}

#[test]
fn reads_a_copy_of_29() {
    let folder = copy_of_29();
    let store = Store::open(&folder.file()).unwrap();
    let ads = store.get("priv-ads").unwrap().unwrap();
    assert_eq!(ads.time, "2026-12-01T10:00:00");
    assert_eq!(
        ads.reg,
        [
            reg(r"HKLM:\SOFTWARE\A", "missing", Value::Null, None),
            reg(r"HKCU:\Software\B", "dword", json!(-1), Some(Kind::DWord)),
            reg(r"HKCU:\Software\B", "text", json!("Telemetría"), Some(Kind::String)),
        ]
    );
    assert_eq!(ads.services, [ServiceState { name: "DiagTrack".into(), start: 2, delayed: true }]);
    assert_eq!(ads.tasks, [TaskState { task: r"\Microsoft\Windows\X".into(), enabled: true }]);

    let nagle = store.get("lat-nagle").unwrap().unwrap();
    let states: Vec<RegState> = serde_json::from_value(nagle.custom["States"].clone()).unwrap();
    assert_eq!(states[0].value, json!([1, 2]));
    assert_eq!(states[1].value, json!(["x"]));
    assert_eq!(states[2].value, json!(5000000000_i64));
    assert_eq!(store.get("none").unwrap(), None);
    assert!(store.has("future-tweak") && !store.has("none"));
}

#[test]
fn a_list_of_one_may_come_alone() {
    let folder = Folder::with(
        br#"{"a":{"Time":"t","Reg":{"Path":"HKCU:\\A","Name":"n","Exists":false,"Value":null,"Kind":null},"Svc":null,"Task":[null]}}"#,
    );
    let backup = Store::open(&folder.file()).unwrap().get("a").unwrap().unwrap();
    assert_eq!((backup.reg.len(), backup.services.len(), backup.tasks.len()), (1, 0, 0));
}

#[test]
fn a_copy_it_cannot_read_is_not_a_missing_copy() {
    let folder = Folder::with(br#"{"a":{"Time":"t","Reg":[{"Path":"HKCU:\\A","Kind":"Odd"}]}}"#);
    let store = Store::open(&folder.file()).unwrap();
    assert!(store.has("a"));
    assert!(store.get("a").is_err());
}

#[test]
fn keeps_what_it_does_not_know() {
    let folder = copy_of_29();
    let before = folder.json();
    let mut store = Store::open(&folder.file()).unwrap();
    store.save("ui-ext", &backup("now")).unwrap();
    assert_eq!(folder.json()["ui-ext"]["Time"], "now");
    assert_eq!(folder.json()["future-tweak"], before["future-tweak"]);
    store.remove("ui-ext").unwrap();
    assert_eq!(folder.json(), before);
    assert_eq!(Store::open(&folder.file()).unwrap().get("ui-ext").unwrap(), None);
}

#[test]
fn starts_with_no_file() {
    let folder = Folder::new();
    let mut store = Store::open(&folder.file()).unwrap();
    store.save("a", &backup("1")).unwrap();
    assert_eq!(
        folder.json(),
        json!({ "a": { "Time": "1", "Reg": [], "Svc": [], "Task": [], "Custom": null } })
    );
    store.save("a", &backup("2")).unwrap();
    let mut names = folder.names();
    names.sort();
    assert_eq!(names, ["backup.json", "backup.json.bak"]);
}

#[test]
fn a_damaged_file_is_set_aside() {
    let half = br#"{"priv-ads":{"Time":"2026"#;
    let folder = Folder::with(half);
    let mut store = Store::open(&folder.file()).unwrap();
    assert!(!store.has("priv-ads"));
    assert!(store.note().unwrap().contains("backup.json.corrupt-"), "{:?}", store.note());
    let aside = folder.names().into_iter().find(|n| n.starts_with("backup.json.corrupt-")).unwrap();
    assert_eq!(fs::read(folder.0.path().join(aside)).unwrap(), half);
    store.save("a", &backup("1")).unwrap();
    assert_eq!(folder.json()["a"]["Time"], "1");
}

#[test]
fn a_damaged_file_that_cannot_be_set_aside_is_not_touched() {
    let half = b"{";
    let folder = Folder::with(half);
    // a folder with the name of the copy, for this second and the next ones
    let now = optieleven_core::time::now().replace(['-', 'T', ':'], "").parse::<u64>().unwrap();
    for second in now..now + 5 {
        fs::create_dir(folder.0.path().join(format!("backup.json.corrupt-{second}"))).unwrap();
    }
    let mut store = Store::open(&folder.file()).unwrap();
    assert!(store.save("a", &backup("1")).is_err());
    assert!(store.remove("a").is_err());
    assert_eq!(fs::read(folder.file()).unwrap(), half);
}

#[test]
fn two_programs() {
    let folder = Folder::new();
    std::thread::scope(|scope| {
        for who in ["window", "icon"] {
            let file = folder.file();
            scope.spawn(move || {
                let mut store = Store::open(&file).unwrap();
                for i in 0..50 {
                    store.save(&format!("{who}-{i}"), &backup("now")).unwrap();
                }
            });
        }
    });
    assert_eq!(folder.json().as_object().unwrap().len(), 100);
}

#[test]
fn the_first_copy_is_the_one_that_stays() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("backup.json");
    let copy = |time: &str| Backup { time: time.into(), ..Backup::default() };
    let mut one = Store::open(&file).unwrap();
    let mut other = Store::open(&file).unwrap();
    assert_eq!(other.save_first("a", copy("first")).unwrap().time, "first");
    // `one` has not read the file since: it must not write over it, and gets the good one
    assert_eq!(one.save_first("a", copy("second")).unwrap().time, "first");
    assert_eq!(Store::open(&file).unwrap().get("a").unwrap().unwrap().time, "first");
}
