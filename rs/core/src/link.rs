//! What the window and the administrator program say to each other: one JSON object in each line.
//!
//! The window has no administrator rights, so what it says is not trusted: only these actions, with ids that are looked up
//! in the catalogue, the bare name of a program to give it priority, the name of one that opens with Windows, and the name
//! under which Windows has a program installed. There is no way to name a file, a command or a value: what a program leaves
//! behind is found by the administrator program, and the window only says the numbers.

use std::io::{BufRead, Error, ErrorKind, Read, Result, Write};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::CoCreateGuid;

use crate::check::facts::From;
use crate::check::rules::DefenderJob;
use crate::clean::Junk;
use crate::fps::Drawn;
use crate::fps::live::Rate;
use crate::fps::record::Stage;
use crate::network::dns::Dns;
use crate::programs::Change;
use crate::programs::installed::Root;
use crate::programs::left::Left;
use crate::programs::run::How;
use crate::repair::{Ending, Going, Repair};
use crate::session::Rest;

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
    /// With winget. To install, one of the list; to bring up to date, any that is already in the PC.
    Program {
        change: Change,
        id: String,
    },
    /// A program for everybody. `how: None`: only looks at what there is of it, because nothing takes it away.
    Uninstall {
        root: Root,
        key: String,
        how: Option<How>,
    },
    /// What is left of the last one, after the window took it away.
    LookForLeft,
    /// Of what was found, by its number.
    Remove {
        items: Vec<u32>,
    },
    PutBack {
        copy: String,
    },
    /// Deletes that copy for good.
    Forget {
        copy: String,
    },
    /// Windows repairs something of itself.
    Repair {
        repair: Repair,
    },
    /// The servers of names, of a closed list.
    Dns {
        to: Dns,
    },
    /// A restore point, because the person wants one.
    Point,
    /// Before playing.
    Pause {
        rests: Vec<Rest>,
        power: bool,
    },
    /// After playing.
    Resume,
    /// The images that the game draws.
    Measure,
    /// The images of each second for the meter, until it is stopped.
    Live,
    /// Ends the measure or the meter. It has no answer of its own.
    Stop,
    /// The newest version of OptiEleven, beside this one. It is the administrator program who looks for it.
    Update,
    /// When the window closes, it opens again with the new version.
    Restart,
    /// Windows asks each time, or only when it was installed.
    Ask {
        on: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// How far a repair is.
    Going {
        id: String,
        going: Going,
    },
    /// What it found. Its `Done` comes after.
    Repaired {
        id: String,
        ending: Ending,
    },
    /// How the measure goes: the seconds to go.
    /// What each program drew in the last second.
    Rates {
        all: Vec<Rate>,
    },
    Left {
        stage: Stage,
        seconds: u32,
    },
    Drew {
        all: Vec<Drawn>,
    },
    /// It has to be done without rights, and the window does it.
    AsPerson {
        id: String,
    },
    /// Something that a program left. They come in order: the first is the number 0.
    Found {
        id: String,
        left: Left,
    },
    /// The program is not in the list of Windows any more, or it still is.
    Uninstalled {
        id: String,
        gone: bool,
    },
    /// That one of what was found is gone, or why it stays.
    Took {
        id: String,
        item: u32,
        error: Option<String>,
    },
    Done {
        id: String,
        /// As it is now. `None`: it could not be read.
        state: Option<bool>,
        error: Option<String>,
        reboot: bool,
    },
    /// How much of the new version is here.
    Bringing {
        percent: u8,
    },
    /// It goes in when the window closes.
    Waits {
        version: String,
    },
    /// It is known: the window can close.
    Restarts,
    /// There is no new version.
    NoNews,
    NotBrought {
        why: String,
    },
    /// Windows asks each time.
    Asks {
        on: bool,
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
