//! The programs of the PC: to install them, to bring them up to date, and to take them away with what they leave behind.
//!
//! What is for everybody (`Side::Windows`) is done by the administrator program, and what is only of this person by the
//! window, without rights. Neither one does the part of the other: what the person can write is never believed by the one
//! that has the rights.

pub mod carry;
pub mod copies;
pub mod installed;
pub mod left;
pub mod limits;
pub mod list;
mod moving;
pub mod quiet;
pub mod run;
pub mod store;
pub mod winget;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::clean::Side;
use crate::system::{Error, Result};
use copies::{Back, Copy, Remover, Taken};
use installed::{Program, Root};
use left::{Facts, Left, Places};
use limits::Limits;
use run::{Ended, How};
use winget::Outcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Install,
    Upgrade,
}

const APP: &str = "winget|";
const COPY: &str = "copy|";

/// The id of a program of winget in what both programs say to each other.
pub fn app_id(id: &str) -> String {
    format!("{APP}{id}")
}

pub fn app_of(id: &str) -> Option<&str> {
    id.strip_prefix(APP)
}

pub fn copy_id(copy: &str) -> String {
    format!("{COPY}{copy}")
}

pub fn copy_of(id: &str) -> Option<&str> {
    id.strip_prefix(COPY)
}

/// What can be done with programs. A made-up one is in `fake`.
pub trait Programs: Send + Sync {
    fn change(&self, change: Change, id: &str) -> Outcome;
    fn read(&self, root: Root, key: &str) -> Option<Program>;
    /// Before it is taken away: later nobody knows.
    fn facts(&self, program: &Program) -> Facts;
    /// The file that takes it away is in a folder that only Windows and administrators can write.
    fn is_safe(&self, program: &Program, how: How) -> bool;
    /// There is something that takes it away like that.
    fn can(&self, program: &Program, how: How) -> bool;
    fn uninstall(&self, program: &Program, how: How) -> Result<Ended>;
    fn find(&self, program: &Program, facts: &Facts) -> Vec<Left>;
    /// `said` gets how many are done.
    fn take(&self, name: &str, all: &[Left], facts: &Facts, said: &mut dyn FnMut(usize)) -> Taken;
    fn put_back(&self, copy: &str) -> Result<Back>;
    fn forget(&self, copy: &str) -> Result<()>;
    fn copies(&self) -> Vec<Copy>;
}

/// Of this PC, on one side.
pub struct RealPrograms {
    pub side: Side,
    /// Where its copies are.
    pub copies: PathBuf,
}

impl RealPrograms {
    fn with<T>(&self, work: impl FnOnce(Remover) -> T) -> Result<T> {
        let limits = Limits::of_this_pc()
            .ok_or_else(|| Error::new("Windows no dice dónde están sus carpetas."))?;
        Ok(work(Remover { limits: &limits, side: self.side, root: &self.copies }))
    }
}

impl Programs for RealPrograms {
    fn change(&self, change: Change, id: &str) -> Outcome {
        match change {
            Change::Install => winget::install(id),
            Change::Upgrade => winget::upgrade(id),
        }
    }

    fn read(&self, root: Root, key: &str) -> Option<Program> {
        installed::read(root, key)
    }

    fn facts(&self, program: &Program) -> Facts {
        Limits::of_this_pc().map(|limits| left::facts_of(program, &limits)).unwrap_or_default()
    }

    fn is_safe(&self, program: &Program, how: How) -> bool {
        run::line(program, how).is_some_and(|line| limits::is_safe(line.file.as_ref()))
    }

    fn can(&self, program: &Program, how: How) -> bool {
        run::line(program, how).is_some()
    }

    fn uninstall(&self, program: &Program, how: How) -> Result<Ended> {
        run::uninstall(program, how)
    }

    fn find(&self, program: &Program, facts: &Facts) -> Vec<Left> {
        let find = |remover: Remover| {
            left::find(program, facts, self.side, remover.limits, &Places::of_this_pc())
        };
        self.with(find).unwrap_or_default()
    }

    fn take(&self, name: &str, all: &[Left], facts: &Facts, said: &mut dyn FnMut(usize)) -> Taken {
        self.with(|remover| remover.take(name, all, &facts.others, said)).unwrap_or_else(|e| {
            Taken {
                stay: (0..all.len()).map(|at| (at, e.message.clone())).collect(),
                ..Taken::default()
            }
        })
    }

    fn put_back(&self, copy: &str) -> Result<Back> {
        self.with(|remover| remover.put_back(copy))?
    }

    fn forget(&self, copy: &str) -> Result<()> {
        self.with(|remover| remover.forget(copy))?
    }

    fn copies(&self) -> Vec<Copy> {
        copies::all(&self.copies)
    }
}
