use std::fs;
use std::path::{Path, PathBuf};

use optieleven_core::catalog::{Actions, Catalog, built_in, load};

fn real() -> Catalog {
    load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../OptiEleven/tools/tweaks"))
}

fn write(dir: &Path, name: &str, change: impl Fn(&mut serde_json::Value)) {
    let mut json = serde_json::json!({
        "id": name, "kind": "tweak", "category": "Privacidad", "order": 1,
        "name": { "es": "Uno", "en": "One" }, "summary": { "es": "a", "en": "b" },
        "risk": "safe", "presets": [], "reboot": false, "reversible": true,
        "undo": { "type": "snapshot" }, "actions": []
    });
    change(&mut json);
    fs::write(dir.join(format!("{name}.tweak.json")), format!("\u{feff}{json}")).unwrap();
}

#[test]
fn loads_the_63_files() {
    let catalog = real();
    assert_eq!(catalog.problems, Vec::<String>::new());
    assert_eq!(catalog.tweaks.len(), 63);
    assert_eq!(catalog.tweaks.iter().filter(|t| t.retired).count(), 21);
    assert_eq!(catalog.tweaks.iter().filter(|t| t.special.is_some()).count(), 17);

    let sum = |count: fn(&Actions) -> usize| -> usize {
        catalog.tweaks.iter().map(|t| count(&t.actions) + count(&t.undo_only)).sum()
    };
    assert_eq!(sum(|a| a.reg.len()), 122);
    assert_eq!(sum(|a| a.services.len()), 34);
    assert_eq!(sum(|a| a.tasks.len()), 22);
    let old: usize = catalog
        .tweaks
        .iter()
        .map(|t| t.undo_only.reg.len() + t.undo_only.services.len() + t.undo_only.tasks.len())
        .sum();
    assert_eq!(old, 5);
    assert!(catalog.tweaks.is_sorted_by_key(|t| t.order));
}

#[test]
fn one_bad_file_does_not_stop_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "a-good", |_| {});
    write(dir.path(), "b-no-risk", |j| {
        j.as_object_mut().unwrap().remove("risk");
    });
    write(dir.path(), "c-odd-risk", |j| j["risk"] = "huge".into());
    write(dir.path(), "d-repeated", |j| j["id"] = "a-good".into());
    write(dir.path(), "e-outside", |j| j["script"] = "..\\x.ps1".into());
    let catalog = load(dir.path());
    assert_eq!(catalog.tweaks.len(), 1);
    assert_eq!(catalog.problems.len(), 4, "{:?}", catalog.problems);
    assert!(catalog.problems[0].starts_with("b-no-risk.tweak.json: "), "{:?}", catalog.problems);
}

#[test]
fn per_user() {
    let catalog = real();
    let is = |id: &str| catalog.tweaks.iter().find(|t| t.id == id).unwrap().per_user;
    for id in ["ui-ext", "app-onedrive", "app-xbox", "ui-context", "game-windowed"] {
        assert!(is(id), "{id}");
    }
    assert!(!is("priv-telemetry"));
    assert!(!is("app-debloat"));
}

#[test]
fn the_program_has_all_of_them_inside() {
    let (inside, files) = (built_in(), real());
    assert_eq!(inside.problems, files.problems);
    let ids = |c: &Catalog| c.tweaks.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&inside), ids(&files));
}
