//! The texts of the program in each language.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use optieleven_core::catalog::built_in;
use optieleven_core::words::{LANGUAGES, Words, language};
use regex_lite::Regex;

#[test]
fn spanish_is_the_one_in_the_code() {
    let words = Words::new("es");
    assert_eq!(words.t("Historial"), "Historial");
    assert_eq!(words.t("12 se abren con Windows"), "12 se abren con Windows");
}

#[test]
fn each_language() {
    for (code, text) in [("en", "History"), ("fr", "Historique"), ("ar", "السجل")] {
        assert_eq!(Words::new(code).t("Historial"), text);
    }
    assert!(Words::new("ar").right_to_left() && !Words::new("fr").right_to_left());
}

#[test]
fn texts_with_something_inside() {
    let words = Words::new("en");
    assert_eq!(words.t("12 se abren con Windows"), "12 open with Windows");
    assert_eq!(words.t("Esto no lo ha traducido nadie"), "Esto no lo ha traducido nadie");
    assert_eq!(words.t("Historial\n12 se abren con Windows"), "History\n12 open with Windows");
    assert_eq!(words.with("Hola, {0} y {1}", &["a", "{0}"]), "Hola, a y {0}");
}

#[test]
fn the_names_of_the_tweaks() {
    let tweaks = built_in().tweaks;
    let name = &tweaks.iter().find(|t| t.id == "ui-ext").unwrap().name;
    assert_eq!(Words::new("es").of(name), "Extensiones de archivo visibles");
    assert_eq!(Words::new("en").of(name), "Show file extensions");
    assert_ne!(Words::new("fr").of(name), "Extensiones de archivo visibles");
}

#[test]
fn which_language() {
    assert_eq!(language(Some("fr"), "es-ES"), "fr");
    assert_eq!(language(None, "ar-MA"), "ar");
    assert_eq!(language(None, "ES"), "es");
    assert_eq!(language(None, "de-DE"), "en");
    assert_eq!(language(Some("xx"), "es-ES"), "es");
}

#[test]
fn all_the_patterns_work_here_too() {
    for code in LANGUAGES {
        assert_eq!(Words::new(code).problems(), Vec::<String>::new(), "{code}");
    }
}

/// The constant texts of the programs: `t("...")`, `with("...")` and the errors.
#[test]
fn every_text_of_the_programs_is_translated() {
    let call = Regex::new(
        r#"(?:\bt|\bwith|\bError::new|\bErr|\bSome|\bfailed)\(\s*"((?:[^"\\]|\\.)*)"|message: "((?:[^"\\]|\\.)*)""#,
    )
    .unwrap();
    let mut texts = BTreeSet::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for folder in ["core/src", "admin/src", "app/src", "tray/src", "bar/src"] {
        for file in sources(&root.join(folder)) {
            let code = std::fs::read_to_string(&file).unwrap();
            // the tests of a file are at its end
            let code = code.split("#[cfg(test)]").next().unwrap();
            for found in call.captures_iter(code) {
                let text = found.get(1).or(found.get(2)).unwrap().as_str();
                // names and codes have no spaces or no letters
                let is_order = text.starts_with('-');
                if text.contains(' ') && !is_order && text.chars().any(char::is_alphabetic) {
                    texts.insert(text.replace("\\\"", "\"").replace("\\\\", "\\"));
                }
            }
        }
    }
    // many are given to the functions that draw: there, whatever looks like a sentence
    let any = Regex::new(r#""((?:[^"\\\n]|\\.)*)""#).unwrap();
    let mut drawn = sources(&root.join("app/src/view"));
    drawn.push(root.join("core/src/programs/winget.rs"));
    for file in drawn {
        for line in std::fs::read_to_string(&file).unwrap().lines() {
            let code = line.split("//").next().unwrap();
            for found in any.captures_iter(code) {
                let text = found[1].replace("\\\"", "\"");
                let first = text.chars().find(|c| !matches!(c, '¿' | '«')).unwrap_or(' ');
                // the lines of a drawing start by going to a place
                let is_other = ["Segoe", "Cascadia", "M "].iter().any(|it| text.starts_with(it));
                if text.contains(' ') && first.is_uppercase() && !is_other {
                    texts.insert(text);
                }
            }
        }
    }
    assert!(texts.len() > 10, "{texts:?}");
    for code in ["en", "fr", "ar"] {
        let words = Words::new(code);
        let missing: Vec<_> = texts.iter().filter(|text| !words.has(text)).collect();
        assert!(missing.is_empty(), "{code}: {missing:#?}");
    }
}

/// The ones that have something inside, as they reach the window.
#[test]
fn every_message_with_data_is_translated() {
    let messages = [
        "Las dos partes de OptiEleven no pueden hablar entre ellas: x",
        "La carpeta de datos la podía cambiar otra cuenta. Se ha apartado como x y se ha creado una nueva con tus preferencias y tu historial.",
        "La carpeta segura no era de fiar (la creó otra cuenta o tenía archivos ajenos). Se ha apartado como x y se ha creado una nueva.",
        r"La carpeta segura antigua no es de fiar, porque la pudo cambiar otra cuenta: no se usa (C:\x).",
        r"Hay copias de deshacer de una versión anterior que aquí no se usan (C:\x). Para deshacer esos cambios abre esa versión; si ya no te hacen falta, borra la carpeta.",
        "no se pudo mover la carpeta segura antigua; cierra otros paneles y vuelve a abrir OptiEleven. x",
        "No se pudo mover la copia antigua (backup.json): x",
        r"No se pudo proteger la carpeta segura (C:\x): x",
        r"La carpeta segura no quedó protegida: C:\x",
        "No se entiende la copia de deshacer de ui-ext: x",
        "Esta versión no conoce x.ps1",
    ];
    for code in ["en", "fr", "ar"] {
        let words = Words::new(code);
        let missing: Vec<_> = messages.iter().filter(|text| !words.has(text)).collect();
        assert!(missing.is_empty(), "{code}: {missing:#?}");
    }
}

fn sources(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let paths = entries.map(|entry| entry.unwrap().path());
    paths.flat_map(|path| if path.is_dir() { sources(&path) } else { vec![path] }).collect()
}
