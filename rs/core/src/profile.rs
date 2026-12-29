//! The tweaks that are on, in a file for another PC or for a new Windows. The one of 2.9 is the same.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::system::{Error, Result};
use crate::time;

/// The words of the file are the ones of 2.9.
#[derive(Serialize, Deserialize)]
struct File {
    app: String,
    version: u32,
    #[serde(default)]
    creado: String,
    ajustes: Vec<String>,
}

const APP: &str = "OptiEleven";
/// Far more than what it takes. Another file is not read whole.
const LONGEST: u64 = 256 * 1024;

pub fn save(path: &Path, ids: &[String]) -> Result<()> {
    let file = File { app: APP.into(), version: 1, creado: time::now(), ajustes: ids.to_vec() };
    let text = serde_json::to_string_pretty(&file).unwrap_or_default();
    std::fs::write(path, text).map_err(|_| Error::new("No se pudo guardar el archivo."))
}

pub fn load(path: &Path) -> Result<Vec<String>> {
    let is_short = std::fs::metadata(path).is_ok_and(|file| file.len() <= LONGEST);
    let bytes = is_short.then(|| std::fs::read(path).ok()).flatten().unwrap_or_default();
    // Windows PowerShell puts three bytes before the text
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    match serde_json::from_slice::<File>(text) {
        Ok(file) if file.app == APP && !file.ajustes.is_empty() => Ok(file.ajustes),
        _ => Err(Error::new("El archivo no es un perfil de OptiEleven.")),
    }
}
