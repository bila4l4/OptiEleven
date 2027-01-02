//! What was done and when: `history.jsonl`, one line for each change, as 2.9 writes it. It only informs: undo does
//! not use it.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::Change;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub time: String,
    pub source: String,
    pub action: String,
    pub id: String,
    pub text: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// What went to the AI, word for word.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent: Option<String>,
}

pub struct History {
    main: PathBuf,
    others: Vec<PathBuf>,
}

impl History {
    /// `others` are only read: the history can be in two folders.
    pub fn open(main: &Path, others: &[PathBuf]) -> Self {
        Self { main: main.into(), others: others.into() }
    }

    /// If it cannot be written, nothing stops: the line is lost.
    pub fn add(&self, entry: &Entry) {
        let _ = self.append(entry);
    }

    fn append(&self, entry: &Entry) -> std::io::Result<()> {
        let mut file = OpenOptions::new().read(true).append(true).create(true).open(&self.main)?;
        let mut line = serde_json::to_string(entry)?;
        line.push('\n');
        // a power cut can leave half a line: the new one must not join it
        if file.seek(SeekFrom::End(-1)).is_ok() {
            let mut last = [0];
            file.read_exact(&mut last)?;
            if last != *b"\n" {
                line.insert(0, '\n');
            }
        }
        // in one go, so that two programs do not mix their lines
        file.write_all(line.as_bytes())
    }

    /// Lines that cannot be read are left out.
    pub fn all(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        for file in [&self.main].into_iter().chain(&self.others) {
            let Ok(bytes) = std::fs::read(file) else { continue };
            let text = String::from_utf8_lossy(&bytes);
            let lines = text.trim_start_matches('\u{feff}').lines();
            entries.extend(lines.filter_map(|line| serde_json::from_str::<Entry>(line).ok()));
        }
        entries
    }
}
