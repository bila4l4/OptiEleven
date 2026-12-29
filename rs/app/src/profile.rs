//! The tweaks that are on, in a file and back, and the restore point that the person asks for.

/// Windows asks for the file, and it can take as long as the person wants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileWork {
    Save(Vec<String>),
    Load,
    /// Where the copies and the history are.
    Folder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileMessage {
    Save,
    Load,
    Folder,
    /// The name of the file.
    Saved(Result<String, String>),
    Loaded(Result<Vec<String>, String>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Restore {
    #[default]
    None,
    Making,
    Made,
    Failed(String),
}
