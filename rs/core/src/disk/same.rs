//! Files that are the same, byte by byte, and which one stays.

use std::collections::BTreeMap;
use std::fs::File as Open;
use std::io::{Read, Seek, SeekFrom};
use std::os::windows::fs::MetadataExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle};

use super::{File, Going, Tree, lower};
use crate::files::read::Hash;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Where it is in the tree.
    pub folder: u32,
    pub path: PathBuf,
    pub bytes: u64,
    pub length: u64,
    pub written: u64,
    pub made: u64,
}

impl Found {
    /// `None`: the folder is only a group.
    pub fn new(tree: &Tree, folder: u32, file: &File) -> Option<Self> {
        Some(Self {
            folder,
            path: tree.path(folder)?.join(&*file.name),
            bytes: file.bytes,
            length: file.length,
            written: file.written,
            made: file.made,
        })
    }

    /// It has not changed since it was looked at.
    pub fn is_still(&self) -> bool {
        let about = std::fs::symlink_metadata(&self.path);
        about.is_ok_and(|about| {
            about.is_file() && about.len() == self.length && about.last_write_time() == self.written
        })
    }
}

/// The largest first.
pub fn largest(tree: &Tree, most: usize) -> Vec<Found> {
    let mut all: Vec<(u64, u32, usize)> = Vec::new();
    for (index, folder) in tree.folders.iter().enumerate() {
        if tree.is_closed(index as u32) {
            continue;
        }
        let files = folder.files.iter().enumerate();
        let files = files.filter(|(_, file)| tree.file_can_go(index as u32, &file.name));
        all.extend(files.map(|(place, file)| (file.bytes, index as u32, place)));
    }
    all.sort_unstable_by_key(|(bytes, folder, place)| (std::cmp::Reverse(*bytes), *folder, *place));
    all.truncate(most);
    let found = all.into_iter().filter_map(|(_, folder, place)| {
        Found::new(tree, folder, &tree.folders[folder as usize].files[place])
    });
    found.collect()
}

/// How long nobody has touched a download that is forgotten: three months.
const FORGOTTEN: Duration = Duration::from_secs(91 * 24 * 60 * 60);

/// The downloads that came and were last changed long ago, the largest first. `now` and what the files say are times of
/// Windows.
pub fn forgotten(tree: &Tree, downloads: &Path, now: u64) -> Vec<Found> {
    let downloads = format!("{}\\", lower(downloads));
    let before = now.saturating_sub(FORGOTTEN.as_nanos() as u64 / 100);
    let mut all = largest(tree, usize::MAX);
    all.retain(|file| {
        // the date of the content can be the one of the server, years before it was downloaded
        lower(&file.path).starts_with(&downloads) && file.made.max(file.written) < before
    });
    all
}

/// A program or a game has the same file in two places because it needs both.
/// What the person chose to look at does not count: only what is under it.
fn is_of_a_program(tree: &Tree, folder: u32) -> bool {
    const FOLDERS: [&str; 10] = [
        "appdata",
        "steamapps",
        "epic games",
        "xboxgames",
        "riot games",
        "windowsapps",
        "gog galaxy",
        "node_modules",
        ".git",
        "$recycle.bin",
    ];
    let mut at = Some(folder);
    while let Some(index) = at {
        let folder = &tree.folders[index as usize];
        if FOLDERS.iter().any(|name| folder.name.eq_ignore_ascii_case(name)) {
            return true;
        }
        at = folder.parent;
    }
    false
}

/// Groups of files that are the same, the one that stays first, and the groups that free the most first. `None`: stopped.
/// `going.bytes` is what has been read.
pub fn same(tree: &Tree, downloads: &Path, going: &Going) -> Option<Vec<Vec<Found>>> {
    const MOST_GROUPS: usize = 200;
    let mut sizes: BTreeMap<u64, Vec<(u32, usize)>> = BTreeMap::new();
    for (index, folder) in tree.folders.iter().enumerate() {
        if tree.is_closed(index as u32) || is_of_a_program(tree, index as u32) {
            continue;
        }
        for (place, file) in folder.files.iter().enumerate() {
            sizes.entry(file.length).or_default().push((index as u32, place));
        }
    }
    let mut groups = Vec::new();
    for (_, all) in sizes.into_iter().rev().filter(|(_, all)| all.len() > 1) {
        let files = all.into_iter().filter_map(|(folder, place)| {
            Found::new(tree, folder, &tree.folders[folder as usize].files[place])
        });
        // first a little of each: almost all that are different end here
        for some in split(files.collect(), &|file| ends(&file.path, file.length), going)? {
            groups.extend(split(some, &|file| whole(file, going), going)?);
        }
        if groups.len() >= MOST_GROUPS {
            break;
        }
    }
    for group in &mut groups {
        first_the_one_that_stays(group, downloads);
    }
    groups.sort_by_key(|group| std::cmp::Reverse(group[0].bytes * (group.len() as u64 - 1)));
    Some(groups)
}

/// The ones that say the same, in groups of two or more. One that cannot be read is left out.
fn split(
    files: Vec<Found>,
    says: &dyn Fn(&Found) -> Option<String>,
    going: &Going,
) -> Option<Vec<Vec<Found>>> {
    let mut groups: BTreeMap<String, Vec<Found>> = BTreeMap::new();
    if files.len() > 1 {
        for file in files {
            if going.stop.load(Relaxed) {
                return None;
            }
            if let Some(said) = says(&file) {
                groups.entry(said).or_default().push(file);
            }
        }
    }
    Some(groups.into_values().filter(|group| group.len() > 1).collect())
}

/// The beginning and the end, and which file it is: two names of the same one do not take twice.
fn ends(path: &Path, bytes: u64) -> Option<String> {
    const PIECE: u64 = 64 * 1024;
    let mut file = Open::open(path).ok()?;
    if links(&file)? > 1 {
        return None;
    }
    let mut piece = vec![0; PIECE.min(bytes) as usize];
    let mut hash = Hash::new()?;
    file.read_exact(&mut piece).ok()?;
    hash.add(&piece)?;
    file.seek(SeekFrom::Start(bytes.saturating_sub(PIECE))).ok()?;
    file.read_exact(&mut piece).ok()?;
    hash.add(&piece)?;
    hash.end()
}

fn whole(found: &Found, going: &Going) -> Option<String> {
    let mut file = Open::open(&found.path).ok()?;
    let mut hash = Hash::new()?;
    let mut piece = vec![0; 1 << 20];
    let mut all = 0;
    loop {
        let read = file.read(&mut piece).ok()?;
        if read == 0 {
            break;
        }
        hash.add(&piece[..read])?;
        all += read as u64;
        going.bytes.fetch_add(read as u64, Relaxed);
        if going.stop.load(Relaxed) {
            return None;
        }
    }
    (all == found.length).then(|| hash.end())?
}

fn links(file: &Open) -> Option<u32> {
    let mut about = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file is open and the place for the answer lives through the call.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut about) }.ok()?;
    Some(about.nNumberOfLinks)
}

/// Not one that is called "(1)" or "copy", not one of Downloads, and the oldest.
pub fn first_the_one_that_stays(group: &mut [Found], downloads: &Path) {
    let downloads = format!("{}\\", lower(downloads));
    group.sort_by_cached_key(|file| {
        let name = file.path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
        (is_copy(&name), lower(&file.path).starts_with(&downloads), file.made, file.path.clone())
    });
}

fn is_copy(name: &str) -> bool {
    let number = name.strip_suffix(')').and_then(|name| name.rsplit_once('('));
    let has_number = number.is_some_and(|(_, number)| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    });
    let words = ["copia", "copy", "copie", "نسخة"];
    has_number || name.split(|c: char| !c.is_alphanumeric()).any(|word| words.contains(&word))
}

/// What can go of what the person chose. One of each group always stays, and it has to be there now.
pub fn can_go(
    chosen: &[Found],
    groups: &[Vec<Found>],
    is_still: &dyn Fn(&Found) -> bool,
) -> Vec<Found> {
    let mut go: Vec<Found> = chosen.to_vec();
    for group in groups {
        let is_going = |file: &Found, go: &[Found]| go.iter().any(|one| one.path == file.path);
        let stays = group.iter().any(|file| !is_going(file, &go) && is_still(file));
        if !stays && let Some(keep) = group.iter().find(|file| is_going(file, &go)) {
            let keep = keep.path.clone();
            go.retain(|file| file.path != keep);
        }
    }
    go
}
