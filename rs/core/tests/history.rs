use std::fs;

use optieleven_core::catalog::{self, Tweak};
use optieleven_core::engine::{Done, Engine, Mode, run};
use optieleven_core::fake::FakeSystem;
use optieleven_core::history::{Entry, History};
use optieleven_core::store::Store;
use serde_json::{Value, json};

fn tweaks(folder: &std::path::Path) -> Vec<Tweak> {
    for (order, id) in ["one", "two", "three"].iter().enumerate() {
        let json = json!({
            "id": id, "category": "Test", "order": order, "name": { "es": id }, "summary": { "es": "x" },
            "risk": "safe", "presets": [], "reversible": true, "reboot": *id == "three",
            "undo": { "type": "snapshot" }, "actions": [
                { "registry": r"HKLM:\SOFTWARE\S", "name": id, "type": "DWord", "value": 1, "default": null }
            ]
        });
        fs::write(folder.join(format!("{id}.tweak.json")), json.to_string()).unwrap();
    }
    catalog::load(folder).tweaks
}

struct Pc {
    folder: tempfile::TempDir,
    sys: FakeSystem,
    store: Store,
    history: History,
    tweaks: Vec<Tweak>,
}

impl Pc {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        Self {
            sys: FakeSystem::default(),
            store: Store::open(&folder.path().join("backup.json")).unwrap(),
            history: History::open(&folder.path().join("history.jsonl"), &[]),
            tweaks: tweaks(folder.path()),
            folder,
        }
    }
    /// What each one gave: changed, already there, cannot undo, or the error.
    fn run(&mut self, mode: Mode) -> Vec<(String, String, bool)> {
        let mut engine = Engine {
            sys: &mut self.sys,
            store: &mut self.store,
            other_account: false,
            specials: |_| None,
        };
        let list: Vec<&str> = self.tweaks.iter().map(|t| t.id.as_str()).collect();
        let mut steps = Vec::new();
        let outcomes = run(&mut engine, &self.history, &self.tweaks, &list, mode, &mut |i, t| {
            steps.push((i, t.id.clone()))
        });
        assert_eq!(steps.len(), list.len());
        outcomes
            .into_iter()
            .map(|o| {
                let result = match o.result {
                    Ok(Done::Changed) => "changed".into(),
                    Ok(Done::AlreadyThere) => "already".into(),
                    Ok(Done::CannotUndo) => "cannot".into(),
                    Err(e) => e.message,
                };
                (o.id, result, o.reboot)
            })
            .collect()
    }
    fn lines(&self) -> Vec<String> {
        let text = fs::read_to_string(self.folder.path().join("history.jsonl")).unwrap();
        text.lines().map(String::from).collect()
    }
}

#[test]
fn line_like_29() {
    let mut pc = Pc::new();
    pc.run(Mode::Apply);
    let line = &pc.lines()[0];
    let json: Value = serde_json::from_str(line).unwrap();
    let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["time", "source", "action", "id", "text", "ok", "changes"]);
    assert!(line.ends_with(
        r#""source":"tweak","action":"apply","id":"one","text":"","ok":true,"changes":[{"what":"HKLM\\SOFTWARE\\S\\one","before":"(no existe)","after":"1 (DWord)"}]}"#
    ), "{line}");
    pc.run(Mode::Undo);
    let undone: Value = serde_json::from_str(&pc.lines()[3]).unwrap();
    assert_eq!(
        (&undone["action"], &undone["changes"][0]["after"]),
        (&json!("revert"), &json!("(no existe)"))
    );
}

#[test]
fn one_failure_does_not_stop_the_rest() {
    let mut pc = Pc::new();
    pc.sys.fail_on.insert(r"HKLM:\SOFTWARE\S\two".into());
    let error = r"acceso denegado: HKLM:\SOFTWARE\S\two";
    let expected = [("one", "changed", false), ("two", error, false), ("three", "changed", true)];
    assert_eq!(pc.run(Mode::Apply), expected.map(|(a, b, c)| (a.into(), b.into(), c)));
    let second: Value = serde_json::from_str(&pc.lines()[1]).unwrap();
    assert_eq!((&second["ok"], &second["error"]), (&json!(false), &json!(error)));
}

#[test]
fn what_is_already_there_is_not_a_change() {
    let mut pc = Pc::new();
    pc.run(Mode::Apply);
    let again = pc.run(Mode::Apply);
    assert!(again.iter().all(|(_, result, reboot)| result == "already" && !reboot), "{again:?}");
    assert_eq!(pc.lines().len(), 3);
}

#[test]
fn what_cannot_be_undone_says_so() {
    let mut pc = Pc::new();
    pc.tweaks.truncate(1);
    pc.tweaks[0].reversible = false;
    assert_eq!(pc.run(Mode::Apply)[0].1, "changed");
    assert!(!pc.store.has("one"));
    let before = pc.sys.reg.clone();
    assert_eq!(pc.run(Mode::Undo)[0].1, "cannot");
    assert_eq!(pc.sys.reg, before);
    assert_eq!(pc.lines().len(), 1);
}

#[test]
fn reads_bad_lines() {
    let folder = tempfile::tempdir().unwrap();
    let (main, other) = (folder.path().join("a.jsonl"), folder.path().join("b.jsonl"));
    // Windows PowerShell 5.1 starts the file with a mark, and writes one change alone or in a list
    let first = r#"{"time":"2026-12-01T10:00:00","source":"tweak","action":"apply","id":"x","text":"","ok":true,"changes":[{"what":"a","before":"b","after":"c"}]}"#;
    fs::write(&main, format!("\u{feff}{first}\r\n{{\"time\":\"2026\r\n")).unwrap();
    fs::write(&other, "{\"time\":\"2026-11-01T10:00:00\",\"source\":\"cleanup\",\"action\":\"run\",\"id\":\"\",\"text\":\"3 GB\",\"ok\":true}\n").unwrap();
    let history = History::open(&main, &[other, folder.path().join("none.jsonl")]);
    let all = history.all();
    assert_eq!(all.iter().map(|e| e.source.as_str()).collect::<Vec<_>>(), ["tweak", "cleanup"]);
    assert_eq!(all[0].changes[0].after, "c");
    assert_eq!(all[1].changes, []);

    // after half a line, the next one still starts on its own
    history.add(&Entry { source: "new".into(), ..Entry::default() });
    assert!(history.all().iter().any(|e| e.source == "new"));
}

#[test]
fn half_a_line_at_the_end_does_not_swallow_the_next() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a.jsonl");
    fs::write(&file, "{\"time\":\"2026").unwrap();
    let history = History::open(&file, &[]);
    history.add(&Entry { source: "new".into(), ..Entry::default() });
    assert_eq!(history.all().len(), 1);
}

#[test]
fn cannot_write_history() {
    let mut pc = Pc::new();
    // a folder in its place
    fs::create_dir(pc.folder.path().join("history.jsonl")).unwrap();
    assert!(pc.run(Mode::Apply).iter().all(|(_, result, _)| result == "changed"));
}
