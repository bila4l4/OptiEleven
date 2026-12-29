//! What the window and the administrator program say to each other: one JSON object in each line.
//!
//! The window has no administrator rights, so what it says is not trusted: only these actions, with ids that are looked up
//! in the catalogue, the bare name of a program to give it priority, and the name of one that opens with Windows. There is no
//! way to name a file, a command or a value.

use std::io::{BufRead, Error, ErrorKind, Read, Result, Write};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::CoCreateGuid;

use crate::check::facts::From;
use crate::check::rules::DefenderJob;
use crate::clean::Junk;

const LONGEST_LINE: u64 = 64 * 1024;
const NAME: &str = "OptiEleven-";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", deny_unknown_fields)]
pub enum Request {
    Apply {
        ids: Vec<String>,
    },
    Undo {
        ids: Vec<String>,
    },
    /// The person has read why there is no restore point, and wants the changes that are waiting.
    GoOnWithoutPoint,
    /// The high priority of a game, by the name of its program: `game.exe`.
    Priority {
        program: String,
        on: bool,
    },
    Defender {
        job: DefenderJob,
    },
    /// A program that opens with Windows: turned off, or as it was.
    Startup {
        from: From,
        name: String,
        off: bool,
    },
    /// Deletes what is of Windows and can be made again.
    Clean {
        junk: Vec<Junk>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "camelCase")]
pub enum Event {
    Ready {
        version: String,
        /// What the person should know about the folder of the undo copies.
        note: Option<String>,
    },
    /// It cannot keep undo copies, so it will not change anything. It ends after this.
    CannotStart {
        why: String,
    },
    /// The restore point is being made.
    Point,
    /// There is no restore point, and nothing has changed. The administrator program waits for `GoOnWithoutPoint`.
    NoPoint {
        why: String,
    },
    Step {
        id: String,
    },
    /// How many bytes are gone, since its step began.
    Freed {
        id: String,
        bytes: u64,
    },
    Done {
        id: String,
        /// As it is now. `None`: it could not be read.
        state: Option<bool>,
        error: Option<String>,
        reboot: bool,
    },
    /// Nothing more about the last request.
    End,
}

pub fn send(to: &mut impl Write, message: &impl Serialize) -> Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    // whole, in one call: with several, the other side could see half a line when this program ends
    to.write_all(&line)?;
    to.flush()
}

/// The next message, or `None` when the other side has closed.
pub fn receive<T: DeserializeOwned>(from: &mut impl BufRead) -> Result<Option<T>> {
    let mut line = Vec::new();
    from.take(LONGEST_LINE).read_until(b'\n', &mut line)?;
    if line.is_empty() {
        return Ok(None);
    }
    if line.last() != Some(&b'\n') {
        return Err(Error::new(ErrorKind::InvalidData, "a line too long, or cut"));
    }
    serde_json::from_slice(&line).map(Some).map_err(|e| Error::new(ErrorKind::InvalidData, e))
}

/// Nobody can guess it, so nobody can be there before.
pub fn new_pipe_name() -> String {
    // SAFETY: no arguments; it only fails without a network card and a random source.
    let id = unsafe { CoCreateGuid() }.expect("Windows makes identifiers");
    format!("{NAME}{:032x}", id.to_u128())
}

pub fn is_pipe_name(name: &str) -> bool {
    name.strip_prefix(NAME).is_some_and(|id| {
        id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}
