//! The profiles, also the ones of 2.9.

use optieleven_core::profile::{load, save};

#[test]
fn what_is_saved_is_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("mine.json");
    let ids = ["ui-ext".to_string(), "priv-ads".to_string()];
    save(&file, &ids).unwrap();
    assert_eq!(load(&file).unwrap(), ids);
    assert!(save(&folder.path().join("none").join("mine.json"), &ids).is_err());
}

#[test]
fn reads_the_ones_of_2_9() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("old.json");
    let text = "\u{feff}{\r\n    \"app\":  \"OptiEleven\",\r\n    \"version\":  1,\r\n    \"creado\":  \"2026-12-01T10:00:00\",\r\n    \"ajustes\":  [\r\n \"ui-ext\",\r\n \"gone\"\r\n ]\r\n}\r\n";
    std::fs::write(&file, text).unwrap();
    assert_eq!(load(&file).unwrap(), ["ui-ext", "gone"]);
}

#[test]
fn says_when_it_is_another_file() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("other.json");
    let large =
        format!(r#"{{"app":"OptiEleven","version":1,"ajustes":["{}"]}}"#, "a".repeat(300_000));
    let others = [
        "",
        "{}",
        "[1]",
        r#"{"app":"Other","version":1,"ajustes":["ui-ext"]}"#,
        r#"{"app":"OptiEleven","version":1,"ajustes":[]}"#,
        r#"{"app":"OptiEleven","version":1,"ajustes":"ui-ext"}"#,
        &large,
    ];
    for text in others {
        std::fs::write(&file, text).unwrap();
        let why = load(&file).unwrap_err().message;
        assert_eq!(why, "El archivo no es un perfil de OptiEleven.");
    }
    assert!(load(&folder.path().join("none.json")).is_err());
}
