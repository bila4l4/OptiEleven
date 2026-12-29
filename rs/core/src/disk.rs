//! What takes the space of a disk or of some folders. It only looks.

pub mod bin;
pub mod kinds;
pub mod same;

use std::collections::BTreeSet;
use std::fs::DirEntry;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};

use windows::Win32::Foundation::{GetLastError, NO_ERROR, SetLastError};
use windows::Win32::Storage::FileSystem::{GetCompressedFileSizeW, GetDiskFreeSpaceExW};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_ProgramData,
    FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Videos, FOLDERID_Windows,
};
use windows::core::HSTRING;

use crate::folders::known;
use kinds::Kind;

/// The files with less than this are counted together.
pub const SMALL: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: Box<str>,
    /// What it takes in the disk.
    pub bytes: u64,
    /// How long it is: another number, when Windows has it compressed.
    pub length: u64,
    /// As Windows counts it: 100 nanoseconds since 1601.
    pub written: u64,
    pub made: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    /// The whole path, for the first ones.
    pub name: Box<str>,
    pub parent: Option<u32>,
    pub folders: Vec<u32>,
    pub files: Vec<File>,
    pub small_bytes: u64,
    pub small: u32,
    /// With all that is inside.
    pub bytes: u64,
    pub count: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    /// The first one has the others inside. One that is after another can be in it, but never before.
    pub folders: Vec<Folder>,
    pub kinds: [u64; Kind::ALL.len()],
    /// Windows did not let this account look into some folder.
    pub hidden: bool,
    /// Of Windows and of the programs, with all that they have inside: the person deletes nothing there.
    closed: BTreeSet<u32>,
    /// The person's own folders, like Documents, and the ones that have them inside: only what they have can go.
    kept: BTreeSet<u32>,
}

impl Tree {
    fn find(&self, path: &str) -> Option<u32> {
        let tops = if self.folders[0].name.is_empty() { &*self.folders[0].folders } else { &[0] };
        tops.iter().find_map(|top| {
            let name = lower(Path::new(&*self.folders[*top as usize].name));
            let rest = path.strip_prefix(&name)?;
            let mut at = *top;
            if !rest.is_empty() && !rest.starts_with('\\') {
                return None;
            }
            for part in rest.split('\\').filter(|part| !part.is_empty()) {
                let inside = &self.folders[at as usize].folders;
                let is = |id: &&u32| self.folders[**id as usize].name.to_lowercase() == part;
                at = *inside.iter().find(is)?;
            }
            Some(at)
        })
    }

    /// What the person cannot delete from here.
    pub fn guard(&mut self, closed: &[PathBuf], kept: &[PathBuf]) {
        self.closed = closed.iter().filter_map(|path| self.find(&lower(path))).collect();
        let mut all: BTreeSet<u32> =
            kept.iter().filter_map(|path| self.find(&lower(path))).collect();
        all.extend(&self.closed);
        all.extend((0..self.folders.len() as u32).filter(|id| {
            let parent = self.folders[*id as usize].parent;
            parent.is_none() || self.folders[0].name.is_empty() && parent == Some(0)
        }));
        for id in all {
            let mut at = Some(id);
            while let Some(id) = at.filter(|id| self.kept.insert(*id)) {
                at = self.folders[id as usize].parent;
            }
        }
    }

    /// It is of Windows or of a program.
    pub fn is_closed(&self, folder: u32) -> bool {
        let mut at = Some(folder);
        while let Some(id) = at {
            if self.closed.contains(&id) {
                return true;
            }
            at = self.folders[id as usize].parent;
        }
        false
    }

    pub fn folder_can_go(&self, folder: u32) -> bool {
        !self.kept.contains(&folder) && !self.is_closed(folder)
    }

    pub fn file_can_go(&self, folder: u32, name: &str) -> bool {
        !self.is_closed(folder) && !OF_WINDOWS.iter().any(|one| one.eq_ignore_ascii_case(name))
    }

    /// The folders with little are counted with the small files of the one that has them. It is most of them.
    fn without_small(&mut self) {
        let mut places = vec![None; self.folders.len()];
        let mut left: Vec<Folder> = Vec::new();
        for (index, mut folder) in std::mem::take(&mut self.folders).into_iter().enumerate() {
            // the one that has it is before, so it already has its place
            let parent = folder.parent.map(|parent| places[parent as usize]);
            match parent {
                Some(None) => continue,
                Some(Some(parent)) if folder.bytes < SMALL => {
                    let parent: &mut Folder = &mut left[parent as usize];
                    parent.small_bytes += folder.bytes;
                    parent.small += folder.count as u32;
                    continue;
                }
                Some(Some(parent)) => {
                    let id = left.len() as u32;
                    left[parent as usize].folders.push(id);
                }
                None => {}
            }
            places[index] = Some(left.len() as u32);
            folder.parent = parent.flatten();
            folder.folders = Vec::new();
            left.push(folder);
        }
        self.folders = left;
    }

    /// `None`: the first one, when it is only a group.
    pub fn path(&self, folder: u32) -> Option<PathBuf> {
        let mut names = Vec::new();
        let mut at = Some(folder);
        while let Some(index) = at {
            let folder = &self.folders[index as usize];
            names.push(&*folder.name);
            at = folder.parent;
        }
        let path: PathBuf = names.into_iter().rev().filter(|name| !name.is_empty()).collect();
        (!path.as_os_str().is_empty()).then_some(path)
    }

    /// It is not there any more. The ones that have it inside get smaller.
    pub fn forget_file(&mut self, folder: u32, name: &str) {
        let files = &mut self.folders[folder as usize].files;
        let Some(place) = files.iter().position(|file| &*file.name == name) else { return };
        let gone = files.remove(place);
        self.less(Some(folder), gone.bytes, 1);
    }

    pub fn forget_folder(&mut self, folder: u32) {
        let Some(parent) = self.folders[folder as usize].parent else { return };
        self.folders[parent as usize].folders.retain(|one| *one != folder);
        let gone = &self.folders[folder as usize];
        self.less(Some(parent), gone.bytes, gone.count);
    }

    fn less(&mut self, mut at: Option<u32>, bytes: u64, count: u64) {
        while let Some(index) = at {
            let folder = &mut self.folders[index as usize];
            folder.bytes = folder.bytes.saturating_sub(bytes);
            folder.count = folder.count.saturating_sub(count);
            at = folder.parent;
        }
    }
}

/// In the first folder of a disk, and open while Windows runs.
const OF_WINDOWS: [&str; 6] =
    ["pagefile.sys", "hiberfil.sys", "swapfile.sys", "bootmgr", "BOOTNXT", "DumpStack.log.tmp"];

/// How it goes, for who waits. `stop`: the person does not want it any more.
#[derive(Debug, Default)]
pub struct Going {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub stop: AtomicBool,
}

struct Queue {
    left: Vec<(u32, PathBuf)>,
    /// The ones that someone is looking into: they can bring more.
    open: usize,
}

/// `None`: the person stopped it.
pub fn scan(roots: &[PathBuf], going: &Going) -> Option<Tree> {
    let threads = std::thread::available_parallelism().map_or(4, |all| all.get().clamp(2, 8));
    let several = roots.len() != 1;
    let next = AtomicU32::new(roots.len() as u32 + u32::from(several));
    let first = u32::from(several);
    let queue = Queue {
        left: roots.iter().zip(first..).map(|(root, id)| (id, root.clone())).collect(),
        open: 0,
    };
    let (queue, more) = (Mutex::new(queue), Condvar::new());
    let hidden = AtomicBool::new(false);
    let look = || {
        let mut found = Vec::new();
        let mut kinds = [0; Kind::ALL.len()];
        while let Some((id, path)) = take(&queue, &more) {
            let mut folder = Folder::default();
            let mut inside = Vec::new();
            if going.stop.load(Relaxed) {
                give(&queue, &more, Vec::new());
                continue;
            }
            match std::fs::read_dir(&path) {
                Ok(entries) => {
                    for entry in entries.flatten() {
                        if let Some(name) = add(&entry, &mut folder, &mut kinds, going) {
                            let id = next.fetch_add(1, Relaxed);
                            folder.folders.push(id);
                            inside.push((id, entry.path(), name));
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    hidden.store(true, Relaxed);
                }
                Err(_) => {}
            }
            let names = inside.iter().map(|(id, _, name)| (*id, name.clone())).collect::<Vec<_>>();
            give(&queue, &more, inside.into_iter().map(|(id, path, _)| (id, path)).collect());
            found.push((id, folder, names));
        }
        (found, kinds)
    };
    let parts: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(look)).collect();
        threads.into_iter().map(|thread| thread.join().expect("it does not panic")).collect()
    });
    if going.stop.load(Relaxed) {
        return None;
    }

    let mut tree = Tree {
        folders: vec![Folder::default(); next.load(Relaxed) as usize],
        hidden: hidden.load(Relaxed),
        ..Tree::default()
    };
    let mut names = vec![Box::<str>::default(); tree.folders.len()];
    for (root, id) in roots.iter().zip(first..) {
        names[id as usize] = root.to_string_lossy().into();
    }
    let mut parents = vec![several.then_some(0); tree.folders.len()];
    parents[0] = None;
    for (found, kinds) in parts {
        for (sum, bytes) in tree.kinds.iter_mut().zip(kinds) {
            *sum += bytes;
        }
        for (id, folder, inside) in found {
            for (child, name) in inside {
                names[child as usize] = name;
                parents[child as usize] = Some(id);
            }
            tree.folders[id as usize] = folder;
        }
    }
    if several {
        tree.folders[0].folders = (first..first + roots.len() as u32).collect();
    }
    for ((folder, name), parent) in tree.folders.iter_mut().zip(names).zip(parents) {
        folder.name = name;
        folder.parent = parent;
    }
    // what is inside always comes after, so from the last one each folder is whole when it is added
    for index in (0..tree.folders.len()).rev() {
        let folder = &mut tree.folders[index];
        folder.bytes +=
            folder.small_bytes + folder.files.iter().map(|file| file.bytes).sum::<u64>();
        folder.count += u64::from(folder.small) + folder.files.len() as u64;
        folder.files.shrink_to_fit();
        let (bytes, count) = (folder.bytes, folder.count);
        if let Some(parent) = folder.parent {
            let parent = &mut tree.folders[parent as usize];
            parent.bytes += bytes;
            parent.count += count;
        }
    }
    tree.without_small();
    Some(tree)
}

/// Waits while the others can still bring more.
fn take(queue: &Mutex<Queue>, more: &Condvar) -> Option<(u32, PathBuf)> {
    let mut now = queue.lock().expect("nobody panics with it");
    loop {
        if let Some(one) = now.left.pop() {
            now.open += 1;
            return Some(one);
        }
        if now.open == 0 {
            return None;
        }
        now = more.wait(now).expect("nobody panics with it");
    }
}

fn give(queue: &Mutex<Queue>, more: &Condvar, new: Vec<(u32, PathBuf)>) {
    let mut now = queue.lock().expect("nobody panics with it");
    now.open -= 1;
    now.left.extend(new);
    more.notify_all();
}

/// Counts a file. The name, if it is a folder to look into.
fn add(entry: &DirEntry, to: &mut Folder, kinds: &mut [u64], going: &Going) -> Option<Box<str>> {
    // from the list of the folder: it does not follow links
    let about = entry.metadata().ok()?;
    let name = || entry.file_name().to_string_lossy().into();
    if about.is_dir() {
        return (!crate::clean::walk::is_link(&about)).then(name);
    }
    let bytes = on_disk(entry, about.file_attributes(), about.len());
    going.files.fetch_add(1, Relaxed);
    going.bytes.fetch_add(bytes, Relaxed);
    let name: Box<str> = name();
    kinds[Kind::of(&name) as usize] += bytes;
    if bytes < SMALL {
        to.small += 1;
        to.small_bytes += bytes;
    } else {
        to.files.push(File {
            name,
            bytes,
            length: about.len(),
            written: about.last_write_time(),
            made: about.creation_time(),
        });
    }
    None
}

/// What it really takes: one that is only in the cloud takes nothing.
fn on_disk(entry: &DirEntry, attributes: u32, length: u64) -> u64 {
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    const SPARSE_OR_COMPRESSED: u32 = 0x200 | 0x800;
    if attributes & (OFFLINE | RECALL_ON_DATA_ACCESS) != 0 {
        return 0;
    }
    if attributes & SPARSE_OR_COMPRESSED == 0 {
        return length;
    }
    let path = entry.path();
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut high = 0;
    // SAFETY: the name ends in zero and the place for the number lives through the call.
    unsafe {
        SetLastError(NO_ERROR);
        let low = GetCompressedFileSizeW(&HSTRING::from(path.as_path()), Some(&mut high));
        if low == u32::MAX && GetLastError() != NO_ERROR {
            return length;
        }
        u64::from(high) << 32 | u64::from(low)
    }
}

pub fn lower(path: &Path) -> String {
    path.to_string_lossy().trim_end_matches('\\').to_lowercase()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drive {
    /// `C:\`.
    pub path: PathBuf,
    pub size: u64,
    pub free: u64,
}

/// The ones that are inside the PC, and the ones by USB.
pub fn drives() -> Vec<Drive> {
    ('A'..='Z')
        .filter_map(|letter| {
            let path = format!("{letter}:\\");
            let (mut size, mut free) = (0, 0);
            is_disk(&path).then(|| {
                // SAFETY: the places for the numbers live through the call.
                unsafe {
                    GetDiskFreeSpaceExW(
                        &HSTRING::from(&path),
                        None,
                        Some(&mut size),
                        Some(&mut free),
                    )
                }
                .ok()?;
                Some(Drive { path: path.into(), size, free })
            })?
        })
        .collect()
}

fn is_disk(path: &str) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    // SAFETY: the name lives through the call.
    matches!(unsafe { GetDriveTypeW(&HSTRING::from(path)) }, REMOVABLE | FIXED)
}

/// The folders where a person keeps their things. They may have moved them.
pub fn of_the_person() -> Vec<PathBuf> {
    let ids = [
        FOLDERID_Downloads,
        FOLDERID_Desktop,
        FOLDERID_Documents,
        FOLDERID_Pictures,
        FOLDERID_Videos,
        FOLDERID_Music,
    ];
    let mut all: Vec<PathBuf> = Vec::new();
    for folder in ids.iter().filter_map(|id| known(id).ok()).filter(|folder| folder.is_dir()) {
        // one can be inside another
        if !all.iter().any(|other| folder.starts_with(other)) {
            all.retain(|other| !other.starts_with(&folder));
            all.push(folder);
        }
    }
    all
}

pub fn downloads() -> Option<PathBuf> {
    known(&FOLDERID_Downloads).ok()
}

/// Where nobody keeps their own files, and deleting one breaks something.
pub fn of_programs() -> Vec<PathBuf> {
    let ids = [
        FOLDERID_Windows,
        FOLDERID_ProgramFiles,
        FOLDERID_ProgramFilesX86,
        FOLDERID_ProgramData,
        FOLDERID_LocalAppData,
    ];
    let mut all: Vec<PathBuf> = ids.iter().filter_map(|id| known(id).ok()).collect();
    if let Some(roaming) = known(&FOLDERID_LocalAppData).ok().and_then(|p| Some(p.parent()?.into()))
    {
        all.push(roaming);
    }
    all.extend(drives().into_iter().map(|drive| drive.path.join("$Recycle.Bin")));
    all
}

/// The person's own, and the ones of all the disks that Windows makes.
pub fn of_every_pc() -> Vec<PathBuf> {
    let mut all = of_the_person();
    let person = known(&FOLDERID_Profile).ok();
    all.extend(person.iter().filter_map(|folder| Some(folder.parent()?.join("Public"))));
    all.extend(person);
    for drive in drives() {
        let names = ["System Volume Information", "Recovery", "Boot", "EFI", "$WinREAgent"];
        all.extend(names.map(|name| drive.path.join(name)));
    }
    all
}

/// Windows needs it to work, or keeps something of all in it: OptiEleven does not send it to the bin.
pub fn is_protected(path: &Path) -> bool {
    let path = lower(path);
    let programs = of_programs().into_iter().map(|folder| lower(&folder));
    let mut whole: Vec<String> = programs.collect();
    let person = known(&FOLDERID_Profile).ok();
    let windows = known(&FOLDERID_Windows).ok();
    // what is inside of Windows, always. The others, only themselves: a game of Program Files is of the person.
    let in_windows = windows.as_ref().map(|folder| lower(folder));
    if in_windows.is_some_and(|w| path == w || path.starts_with(&format!("{w}\\"))) {
        return true;
    }
    whole.extend(person.iter().map(|folder| lower(folder)));
    whole.extend(person.iter().filter_map(|folder| folder.parent()).map(lower));
    whole.extend(of_the_person().iter().map(|folder| lower(folder)));
    for drive in drives() {
        let of_drive = ["System Volume Information", "Recovery", "Boot", "EFI", "$WinREAgent"];
        let inside = of_drive.iter().chain(&OF_WINDOWS).map(|name| lower(&drive.path.join(name)));
        whole.extend(inside);
        whole.push(lower(&drive.path));
    }
    // one of them, or something that has one of them inside
    whole.iter().any(|folder| *folder == path || folder.starts_with(&format!("{path}\\")))
        || path.contains("\\$recycle.bin")
}
