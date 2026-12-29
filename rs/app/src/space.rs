//! The state of what takes the space: the large files, the ones that are twice, and the disk as blocks. One look at the
//! disk is enough for the three.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use optieleven_core::disk::same::{Found, can_go};
use optieleven_core::disk::{Drive, Tree};

use crate::hands::HandOrder;

/// How many forgotten downloads are shown.
const OLD: usize = 8;
/// How many large files are shown.
pub const LARGE: usize = 60;
/// How many things of a folder are shown.
pub const SHOWN: usize = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CleanTab {
    #[default]
    Junk,
    Large,
    Same,
    Disk,
}

impl CleanTab {
    pub const ALL: [Self; 4] = [Self::Junk, Self::Large, Self::Same, Self::Disk];

    /// In Spanish.
    pub fn name(self) -> &'static str {
        match self {
            Self::Junk => "Basura",
            Self::Large => "Archivos grandes",
            Self::Same => "Repetidos",
            Self::Disk => "Qué ocupa el disco",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// Downloads, Documents and the others of the person.
    Person,
    Drive(PathBuf),
}

/// Something that can go to the bin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Thing {
    File(Found),
    Folder { id: u32, path: PathBuf, bytes: u64 },
}

impl Thing {
    pub fn path(&self) -> &Path {
        match self {
            Self::File(found) => &found.path,
            Self::Folder { path, .. } => path,
        }
    }

    pub fn bytes(&self) -> u64 {
        match self {
            Self::File(found) => found.bytes,
            Self::Folder { bytes, .. } => *bytes,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpaceMessage {
    Tab(CleanTab),
    Drives(Vec<Drive>),
    Look(Where),
    Stop,
    /// How many files and bytes have been seen. `look`: which look it is, so that an old one does not count.
    Going {
        look: u32,
        files: u64,
        bytes: u64,
    },
    Looked {
        look: u32,
        tree: Arc<Tree>,
        large: Vec<Found>,
        /// The downloads that nobody touches.
        old: Vec<Found>,
    },
    SameGoing {
        look: u32,
        bytes: u64,
    },
    Same {
        look: u32,
        groups: Vec<Vec<Found>>,
    },
    Enter(u32),
    Pick(PathBuf, bool),
    /// All the copies, except the one of each group that stays.
    PickCopies,
    /// The folder of that file, in the Explorer.
    Show(PathBuf),
    /// To the bin: the ones that are chosen, or this one. The window asks first.
    Recycle,
    RecycleOne(Thing),
    Recycled(Thing, Option<String>),
    RecycleEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub files: u64,
    pub bytes: u64,
    /// What there is to see, when it is known.
    pub of: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Folder(u32),
    File(Found),
    /// All the others together.
    Rest {
        count: u64,
        bytes: u64,
    },
}

/// One line of a folder, or one block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub entry: Entry,
    pub name: String,
    pub bytes: u64,
    pub can_go: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Space {
    tab: CleanTab,
    drives: Option<Vec<Drive>>,
    place: Option<Where>,
    look: u32,
    going: Option<Progress>,
    tree: Option<Arc<Tree>>,
    at: u32,
    large: Vec<Found>,
    old: Vec<Found>,
    /// `None`: not looked for yet.
    groups: Option<Vec<Vec<Found>>>,
    /// How many bytes have been read to find the ones that are the same.
    reading: Option<u64>,
    picked: BTreeSet<PathBuf>,
    /// The ones that are on their way to the bin.
    leaving: BTreeSet<PathBuf>,
    problems: BTreeMap<PathBuf, String>,
    gone: u64,
}

impl Space {
    pub fn tab(&self) -> CleanTab {
        self.tab
    }

    pub fn drives(&self) -> &[Drive] {
        self.drives.as_deref().unwrap_or(&[])
    }

    pub fn place(&self) -> Option<&Where> {
        self.place.as_ref()
    }

    pub fn going(&self) -> Option<Progress> {
        self.going
    }

    pub fn tree(&self) -> Option<&Tree> {
        self.tree.as_deref()
    }

    pub fn large(&self) -> &[Found] {
        &self.large[..self.large.len().min(LARGE)]
    }

    /// The downloads that nobody touches.
    pub fn old(&self) -> &[Found] {
        &self.old[..self.old.len().min(OLD)]
    }

    pub fn groups(&self) -> Option<&[Vec<Found>]> {
        self.groups.as_deref()
    }

    pub fn reading(&self) -> Option<u64> {
        self.reading
    }

    /// What the copies take, all but one of each.
    pub fn copies(&self) -> u64 {
        let groups = self.groups.iter().flatten();
        groups.map(|group| group.iter().skip(1).map(|file| file.bytes).sum::<u64>()).sum()
    }

    pub fn is_picked(&self, path: &Path) -> bool {
        self.picked.contains(path)
    }

    pub fn is_leaving(&self, path: &Path) -> bool {
        self.leaving.contains(path)
    }

    pub fn is_working(&self) -> bool {
        !self.leaving.is_empty()
    }

    pub fn problem(&self, path: &Path) -> Option<&str> {
        self.problems.get(path).map(String::as_str)
    }

    /// The ones that are chosen, once each.
    pub fn picked(&self) -> Vec<Thing> {
        let mut all: BTreeMap<&Path, &Found> = BTreeMap::new();
        let files =
            self.large.iter().chain(&self.old).chain(self.groups.iter().flatten().flatten());
        for file in files.filter(|file| self.picked.contains(&file.path)) {
            all.insert(&file.path, file);
        }
        all.into_values().cloned().map(Thing::File).collect()
    }

    /// From the first folder to the one that is open.
    pub fn way(&self) -> Vec<(u32, String)> {
        let Some(tree) = &self.tree else { return Vec::new() };
        let mut way = Vec::new();
        let mut at = Some(self.at);
        while let Some(id) = at {
            let folder = &tree.folders[id as usize];
            way.push((id, folder.name.to_string()));
            at = folder.parent;
        }
        way.reverse();
        way
    }

    /// What is in the folder that is open, the largest first.
    pub fn pieces(&self) -> Vec<Piece> {
        let Some(tree) = &self.tree else { return Vec::new() };
        let here = &tree.folders[self.at as usize];
        let mut all: Vec<(u64, Entry)> = Vec::new();
        let folders = here.folders.iter().map(|id| (tree.folders[*id as usize].bytes, *id));
        all.extend(folders.map(|(bytes, id)| (bytes, Entry::Folder(id))));
        let files = here.files.iter().filter_map(|file| Found::new(tree, self.at, file));
        all.extend(files.map(|file| (file.bytes, Entry::File(file))));
        all.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
        let left = all.split_off(all.len().min(SHOWN));
        let count = |entry: &Entry| match entry {
            Entry::Folder(id) => tree.folders[*id as usize].count,
            _ => 1,
        };
        let rest = left.iter().map(|(_, entry)| count(entry)).sum::<u64>() + u64::from(here.small);
        let bytes = left.iter().map(|(bytes, _)| bytes).sum::<u64>() + here.small_bytes;
        let mut pieces: Vec<Piece> = all
            .into_iter()
            .map(|(bytes, entry)| {
                let (name, can_go) = match &entry {
                    Entry::Folder(id) => {
                        let name = tree.folders[*id as usize].name.to_string();
                        (name, tree.folder_can_go(*id))
                    }
                    Entry::File(file) => {
                        let name = file.path.file_name().unwrap_or_default();
                        let name = name.to_string_lossy().into_owned();
                        let can_go = tree.file_can_go(self.at, &name);
                        (name, can_go)
                    }
                    Entry::Rest { .. } => (String::new(), false),
                };
                Piece { entry, name, bytes, can_go }
            })
            .collect();
        if bytes > 0 {
            let entry = Entry::Rest { count: rest, bytes };
            pieces.push(Piece { entry, name: String::new(), bytes, can_go: false });
        }
        pieces
    }

    /// What goes to the bin with this piece.
    pub fn thing(&self, piece: &Piece) -> Option<Thing> {
        let tree = self.tree.as_ref()?;
        match &piece.entry {
            Entry::Folder(id) => {
                Some(Thing::Folder { id: *id, path: tree.path(*id)?, bytes: piece.bytes })
            }
            Entry::File(file) => Some(Thing::File(file.clone())),
            Entry::Rest { .. } => None,
        }
    }

    /// Nothing goes to the bin here: the window asks before `recycle`.
    pub fn update(&mut self, message: SpaceMessage) -> Vec<HandOrder> {
        match message {
            SpaceMessage::Tab(tab) => {
                self.tab = tab;
                if tab != CleanTab::Junk && self.drives.is_none() {
                    return vec![HandOrder::Drives];
                }
                return self.find_same();
            }
            SpaceMessage::Drives(drives) => self.drives = Some(drives),
            SpaceMessage::Look(place) => {
                if self.is_working() {
                    return Vec::new();
                }
                let drive = |drive: &&Drive| place == Where::Drive(drive.path.clone());
                let of = self.drives().iter().find(drive).map(|drive| drive.size - drive.free);
                *self = Self {
                    tab: self.tab,
                    drives: self.drives.take(),
                    place: Some(place.clone()),
                    look: self.look + 1,
                    going: Some(Progress { files: 0, bytes: 0, of }),
                    ..Self::default()
                };
                return vec![HandOrder::Look { look: self.look, place }];
            }
            SpaceMessage::Stop => {
                self.look += 1;
                if self.going.take().is_some() {
                    self.place = None;
                }
                if self.reading.take().is_some() {
                    self.tab = CleanTab::Large;
                }
                return vec![HandOrder::StopLook];
            }
            SpaceMessage::Going { look, files, bytes } => {
                if let Some(going) = self.going.as_mut().filter(|_| look == self.look) {
                    (going.files, going.bytes) = (files, bytes);
                }
            }
            SpaceMessage::Looked { look, tree, large, old } => {
                if look == self.look {
                    self.going = None;
                    self.at = first(&tree);
                    self.tree = Some(tree);
                    (self.large, self.old) = (large, old);
                    return self.find_same();
                }
            }
            SpaceMessage::SameGoing { look, bytes } => {
                if look == self.look && self.reading.is_some() {
                    self.reading = Some(bytes);
                }
            }
            SpaceMessage::Same { look, groups } => {
                if look == self.look {
                    self.reading = None;
                    self.groups = Some(groups);
                }
            }
            SpaceMessage::Enter(id) => {
                let tree = self.tree.as_ref();
                if tree.is_some_and(|tree| (id as usize) < tree.folders.len()) {
                    self.at = id;
                }
            }
            SpaceMessage::Pick(path, on) => {
                if on {
                    self.picked.insert(path);
                } else {
                    self.picked.remove(&path);
                }
            }
            SpaceMessage::PickCopies => {
                let copies = self.groups.iter().flatten().flat_map(|group| group.iter().skip(1));
                self.picked.extend(copies.map(|file| file.path.clone()));
            }
            SpaceMessage::Show(path) => return vec![HandOrder::Show(path)],
            SpaceMessage::Recycle | SpaceMessage::RecycleOne(_) => {}
            SpaceMessage::Recycled(thing, problem) => {
                let path = thing.path().to_path_buf();
                self.leaving.remove(&path);
                self.picked.remove(&path);
                match problem {
                    Some(why) => {
                        self.problems.insert(path, why);
                    }
                    None => self.forget(&thing),
                }
            }
            SpaceMessage::RecycleEnded => self.leaving.clear(),
        }
        Vec::new()
    }

    /// The ones that were in the bin since the person said yes. It starts again with each yes.
    pub fn gone(&self) -> u64 {
        self.gone
    }

    /// The person has said yes. One of each group of equal files stays, whatever was chosen.
    pub fn recycle(&mut self, things: Vec<Thing>) -> Vec<HandOrder> {
        if self.is_working() || things.is_empty() {
            return Vec::new();
        }
        self.gone = 0;
        self.problems.clear();
        self.leaving = things.iter().map(|thing| thing.path().to_path_buf()).collect();
        vec![HandOrder::Recycle { things, groups: self.groups.clone().unwrap_or_default() }]
    }

    fn find_same(&mut self) -> Vec<HandOrder> {
        let is_time = self.tab == CleanTab::Same && self.groups.is_none() && self.reading.is_none();
        match &self.tree {
            Some(tree) if is_time => {
                self.reading = Some(0);
                vec![HandOrder::Same { look: self.look, tree: tree.clone() }]
            }
            _ => Vec::new(),
        }
    }

    fn forget(&mut self, thing: &Thing) {
        self.gone += thing.bytes();
        let path = thing.path().to_path_buf();
        // the window is the only one that has it by now, so nothing is copied
        let Some(tree) = self.tree.as_mut().map(Arc::make_mut) else { return };
        match thing {
            Thing::File(file) => {
                let name = file.path.file_name().unwrap_or_default().to_string_lossy();
                tree.forget_file(file.folder, &name);
            }
            Thing::Folder { id, .. } => {
                if tree.folders[*id as usize].parent.is_some() {
                    tree.forget_folder(*id);
                }
            }
        }
        let stays = |file: &Found| !file.path.starts_with(&path);
        self.large.retain(stays);
        self.old.retain(stays);
        if let Some(groups) = &mut self.groups {
            groups.iter_mut().for_each(|group| group.retain(stays));
            groups.retain(|group| group.len() > 1);
        }
        self.picked.retain(|picked| !picked.starts_with(&path));
    }
}

/// A look at one drive starts inside it.
fn first(tree: &Tree) -> u32 {
    let top = &tree.folders[0];
    if top.name.is_empty() && top.folders.len() == 1 { top.folders[0] } else { 0 }
}

/// What really goes, and what stays because it is the last of its group or has changed since it was seen.
pub fn really(
    things: Vec<Thing>,
    groups: &[Vec<Found>],
    is_still: &dyn Fn(&Found) -> bool,
) -> (Vec<Thing>, Vec<(Thing, &'static str)>) {
    let files: Vec<Found> = things
        .iter()
        .filter_map(|thing| if let Thing::File(file) = thing { Some(file.clone()) } else { None })
        .collect();
    let files = can_go(&files, groups, is_still);
    let mut stay = Vec::new();
    let mut go = Vec::new();
    for thing in things {
        match &thing {
            Thing::File(file) if !is_still(file) => {
                stay.push((thing, "Ha cambiado desde que se miró."));
            }
            Thing::File(file) if !files.contains(file) => {
                stay.push((thing, "Es la última copia que queda."));
            }
            _ => go.push(thing),
        }
    }
    (go, stay)
}
