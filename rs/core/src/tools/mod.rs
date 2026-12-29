//! What the page of tools and the icon next to the clock share: the tools of Windows, the apps that open each thing and the
//! windows that open by themselves.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub mod defaults;
pub mod popups;
pub mod running;
pub mod toolbox;

/// What is written there, or nothing yet.
fn load<T: DeserializeOwned + Default>(folder: &Path, name: &str) -> T {
    let text = std::fs::read_to_string(folder.join(name)).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

/// Whole or nothing: the icon and the window read what the other one writes.
fn save(folder: &Path, name: &str, what: &impl Serialize) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let new = folder.join(format!("{name}.new"));
    std::fs::write(&new, serde_json::to_vec(what)?)?;
    std::fs::rename(new, folder.join(name))
}

fn forget(folder: &Path, name: &str) {
    let _ = std::fs::remove_file(folder.join(name));
}
