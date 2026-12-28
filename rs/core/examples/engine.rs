//! The engine from the command line, for `tests/Parity.Tests.ps1`. It changes Windows, so it only runs on GitHub runners.
//!
//! `engine <folder of tweaks> <backup.json> check|apply|undo [id...]` prints one JSON object: `{ "id": result }`.

use std::path::Path;

use optieleven_core::catalog;
use optieleven_core::engine::Engine;
use optieleven_core::real::RealSystem;
use optieleven_core::special::special;
use optieleven_core::store::Store;
use serde_json::{Map, Value, json};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return Err("changes Windows: only on GitHub runners".into());
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [tweaks, backup, verb, ids @ ..] = &args[..] else {
        return Err("engine <folder of tweaks> <backup.json> check|apply|undo [id...]".into());
    };
    let tweaks = catalog::load(Path::new(tweaks)).tweaks;
    let mut store = Store::open(Path::new(backup))?;
    let mut sys = RealSystem::new(Box::new(|_, text| eprintln!("{text}")));
    let mut engine =
        Engine { sys: &mut sys, store: &mut store, other_account: false, specials: special };
    let mut out = Map::new();
    for t in tweaks.iter().filter(|t| ids.is_empty() || ids.contains(&t.id)) {
        let result = match verb.as_str() {
            "check" => engine.check(t).map(|state| json!(state)),
            "apply" => engine.apply(t).map(|()| Value::Null),
            "undo" => engine.undo(t).map(|()| Value::Null),
            other => return Err(format!("unknown: {other}").into()),
        };
        let value = result.unwrap_or_else(|e| json!({ "error": e.message }));
        out.insert(t.id.clone(), value);
    }
    println!("{}", Value::Object(out));
    Ok(())
}
