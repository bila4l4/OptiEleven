//! The undo copies: `backup.json`, in the format of 2.4 to 2.9. Those versions must be able to read what this writes,
//! because a failed update goes back to them.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_DELETE_ON_CLOSE, REPLACE_FILE_FLAGS, ReplaceFileW,
};
use windows::core::HSTRING;

use crate::system::{Error, RegState, Result, ServiceState, TaskState};
use crate::time;

/// How everything was before a tweak changed it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Backup {
    pub time: String,
    #[serde(deserialize_with = "list")]
    pub reg: Vec<RegState>,
    #[serde(rename = "Svc", deserialize_with = "list")]
    pub services: Vec<ServiceState>,
    #[serde(rename = "Task", deserialize_with = "list")]
    pub tasks: Vec<TaskState>,
    pub custom: Value,
}

/// PowerShell may write a list of one as the thing itself, and an empty one as null.
fn list<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    from: D,
) -> std::result::Result<Vec<T>, D::Error> {
    let parts = match Value::deserialize(from)? {
        Value::Array(parts) => parts,
        one => vec![one],
    };
    parts
        .into_iter()
        .filter(|part| !part.is_null())
        .map(|part| serde_json::from_value(part).map_err(serde::de::Error::custom))
        .collect()
}

pub struct Store {
    file: PathBuf,
    /// As it is in the file, with what this version does not know.
    entries: Map<String, Value>,
    note: Option<String>,
    /// The file is damaged and could not be set aside: nothing is written over it.
    blocked: bool,
    /// Why there may be copies in a place that is not used. Without a copy, undo must not write the defaults of Windows then.
    pub lost: Option<String>,
}

enum Read {
    Missing,
    Good(Map<String, Value>),
    Damaged,
}

impl Store {
    pub fn open(file: &Path) -> Result<Self> {
        let mut store =
            Self { file: file.into(), entries: Map::new(), note: None, blocked: false, lost: None };
        store.refresh()?;
        Ok(store)
    }

    /// What the person should know about the file, if anything.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn has(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    /// A copy that cannot be read is an error, not "there is none": undo would write the Windows defaults.
    pub fn get(&self, id: &str) -> Result<Option<Backup>> {
        let Some(entry) = self.entries.get(id) else { return Ok(None) };
        Backup::deserialize(entry)
            .map(Some)
            .map_err(|e| Error::new(format!("No se entiende la copia de deshacer de {id}: {e}")))
    }

    pub fn save(&mut self, id: &str, backup: &Backup) -> Result<()> {
        let entry = serde_json::to_value(backup).map_err(|e| Error::new(e.to_string()))?;
        self.change(|entries| {
            entries.insert(id.into(), entry);
        })
    }

    /// Saves it only if there is none, and returns the one that counts.
    pub fn save_first(&mut self, id: &str, backup: Backup) -> Result<Backup> {
        let entry = serde_json::to_value(&backup).map_err(|e| Error::new(e.to_string()))?;
        self.change(|entries| {
            entries.entry(id).or_insert(entry);
        })?;
        Ok(self.get(id)?.unwrap_or(backup))
    }

    pub fn remove(&mut self, id: &str) -> Result<()> {
        self.change(|entries| {
            entries.shift_remove(id);
        })
    }

    /// Reads the file again first: another program may have saved its copies since.
    fn change(&mut self, edit: impl FnOnce(&mut Map<String, Value>)) -> Result<()> {
        let _lock = lock(&self.beside("lock"))?;
        self.refresh()?;
        if self.blocked {
            return Err(Error::new(self.note.clone().unwrap_or_default()));
        }
        let mut entries = self.entries.clone();
        edit(&mut entries);
        self.write(&entries).map_err(|e| failed("guardar", &e))?;
        self.entries = entries;
        Ok(())
    }

    /// Reads the file again: another program may have changed it.
    pub fn refresh(&mut self) -> Result<()> {
        match read(&self.file).map_err(|e| failed("leer", &e))? {
            Read::Missing => {}
            Read::Good(entries) => {
                self.entries = entries;
                self.blocked = false;
            }
            Read::Damaged => {
                let date: String = time::now().chars().filter(char::is_ascii_digit).collect();
                let aside = self.beside(&format!("corrupt-{date}"));
                let copied = std::fs::copy(&self.file, &aside);
                self.blocked = copied.is_err();
                self.note = Some(match copied {
                    Ok(_) => format!(
                        "La copia de deshacer (backup.json) estaba dañada. Se ha guardado aparte: {}",
                        aside.display()
                    ),
                    Err(e) => format!(
                        "La copia de deshacer (backup.json) está dañada y no se pudo apartar: no se guardará nada en ella. {e}"
                    ),
                });
            }
        }
        Ok(())
    }

    /// A power cut must not leave half a file: all of it goes to disk with another name, and then takes its place.
    fn write(&self, entries: &Map<String, Value>) -> std::io::Result<()> {
        let new = self.beside("tmp");
        let file = File::create(&new)?;
        serde_json::to_writer_pretty(&file, entries)?;
        file.sync_all()?;
        drop(file);
        if !self.file.exists() {
            return std::fs::rename(&new, &self.file);
        }
        let name = |path: &Path| HSTRING::from(path);
        // SAFETY: the three texts live through the call.
        let swapped = unsafe {
            ReplaceFileW(
                &name(&self.file),
                &name(&new),
                &name(&self.beside("bak")),
                REPLACE_FILE_FLAGS(0),
                None,
                None,
            )
        };
        // some file systems cannot do that
        if swapped.is_err() { std::fs::rename(&new, &self.file) } else { Ok(()) }
    }

    fn beside(&self, end: &str) -> PathBuf {
        let mut name = self.file.clone().into_os_string();
        name.push(".");
        name.push(end);
        name.into()
    }
}

fn failed(verb: &str, e: &std::io::Error) -> Error {
    Error {
        message: format!("No se pudo {verb} la copia de deshacer (backup.json): {e}"),
        code: e.raw_os_error(),
    }
}

fn read(file: &Path) -> std::io::Result<Read> {
    let bytes = match retry(Duration::from_millis(500), || std::fs::read(file)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Read::Missing),
        Err(e) => return Err(e),
    };
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    Ok(serde_json::from_slice(text).map_or(Read::Damaged, Read::Good))
}

/// Only one program at a time changes the file. The lock goes away with the program, even if it fails.
fn lock(file: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true).share_mode(0);
    options.custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0);
    retry(Duration::from_secs(5), || options.open(file)).map_err(|e| failed("guardar", &e))
}

/// Another program, or an antivirus, may hold a file for a moment.
fn retry<T>(
    limit: Duration,
    mut attempt: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    const NOT_ALLOWED: i32 = 5; // what a file that is being deleted answers
    const IN_USE: i32 = 32;
    let start = std::time::Instant::now();
    loop {
        match attempt() {
            Err(e)
                if matches!(e.raw_os_error(), Some(NOT_ALLOWED | IN_USE))
                    && start.elapsed() < limit =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}
