//! The door to Windows. The engine only goes through here, so tests can use a fake one.

use serde::{Deserialize, Serialize};

/// The kinds of registry values, with the names that .NET gives them: the undo copies have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    DWord,
    QWord,
    String,
    ExpandString,
    MultiString,
    Binary,
}
