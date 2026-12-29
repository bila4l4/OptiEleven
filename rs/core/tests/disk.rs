//! What takes the space, in a folder of the test.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

use optieleven_core::disk::kinds::Kind;
use optieleven_core::disk::same::{
    Found, can_go, first_the_one_that_stays, forgotten, largest, same,
};
use optieleven_core::disk::{Going, Tree, drives, is_protected, of_the_person, scan};

const MB: usize = 1 << 20;

fn file(root: &Path, name: &str, bytes: usize, with: u8) -> PathBuf {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut all = vec![0; bytes];
    if let Some(middle) = all.get_mut(bytes / 2) {
        *middle = with;
    }
    std::fs::write(&path, all).unwrap();
    path
}

fn find(tree: &Tree, path: &Path) -> u32 {
    let all = 0..tree.folders.len() as u32;
    all.into_iter().find(|id| tree.path(*id).as_deref() == Some(path)).unwrap()
}

#[test]
fn each_folder_has_what_is_inside() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().to_path_buf();
    file(&root, r"a\film.mkv", 3 * MB, 1);
    file(&root, r"a\deep\deeper\photo.JPG", 2 * MB, 1);
    file(&root, r"a\deep\note.txt", 10, 1);
    file(&root, r"empty\little.txt", 7, 1);
    let going = Going::default();
    let mut tree = scan(std::slice::from_ref(&root), &going).unwrap();
    let all = (5 * MB + 17) as u64;
    assert_eq!((tree.folders[0].bytes, tree.folders[0].count), (all, 4));
    assert_eq!((going.bytes.load(Relaxed), going.files.load(Relaxed)), (all, 4));
    assert_eq!(tree.path(0).as_deref(), Some(&*root));
    let deep = find(&tree, &root.join(r"a\deep"));
    let of_deep = &tree.folders[deep as usize];
    assert_eq!((of_deep.bytes, of_deep.small, of_deep.small_bytes), ((2 * MB + 10) as u64, 1, 10));
    assert_eq!(tree.kinds[Kind::Videos as usize], 3 * MB as u64);
    assert_eq!(tree.kinds[Kind::Pictures as usize], 2 * MB as u64);
    assert_eq!(tree.kinds.iter().sum::<u64>(), all);

    let a = find(&tree, &root.join("a"));
    tree.forget_file(a, "film.mkv");
    assert_eq!((tree.folders[0].bytes, tree.folders[0].count), ((2 * MB + 17) as u64, 3));
    tree.forget_folder(deep);
    assert_eq!((tree.folders[0].bytes, tree.folders[a as usize].count), (7, 0));
    assert!(
        tree.folders.iter().all(|folder| &*folder.name != "empty"),
        "it is with the small ones"
    );
}

#[test]
fn several_places_at_once_and_links_are_not_followed() {
    let folder = tempfile::tempdir().unwrap();
    let (one, two) = (folder.path().join("one"), folder.path().join("two"));
    file(&one, "a.bin", 2 * MB, 1);
    file(&two, "b.bin", 3 * MB, 1);
    let link = one.join("link");
    let mut mklink = std::process::Command::new("cmd");
    let made = mklink.args(["/c", "mklink", "/J"]).arg(&link).arg(&two).output().unwrap();
    assert!(made.status.success());
    let tree = scan(&[one.clone(), two.clone()], &Going::default()).unwrap();
    assert_eq!(tree.folders[0].bytes, 5 * MB as u64);
    assert_eq!((tree.path(0), tree.path(1), tree.path(2)), (None, Some(one), Some(two)));
    let names: Vec<_> = largest(&tree, 1).into_iter().map(|file| file.path).collect();
    assert_eq!(names, [folder.path().join(r"two\b.bin")]);
}

#[test]
fn it_can_be_stopped() {
    let folder = tempfile::tempdir().unwrap();
    file(folder.path(), "a.bin", 2 * MB, 1);
    let going = Going::default();
    going.stop.store(true, Relaxed);
    assert!(scan(&[folder.path().into()], &going).is_none());
}

#[test]
fn only_the_ones_that_are_really_the_same() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let first = file(root, r"photos\beach.jpg", 2 * MB, 7);
    let copy = file(root, r"downloads\beach.jpg", 2 * MB, 7);
    let other = file(root, r"photos\beach (1).jpg", 2 * MB, 7);
    // the same size, start and end, and another thing in the middle
    file(root, "almost.jpg", 2 * MB, 8);
    // a game needs both
    file(root, r"steamapps\a.pak", 2 * MB, 7);
    // another name of the same file does not take twice
    let linked = file(root, "linked.bin", 4 * MB, 9);
    std::fs::hard_link(&linked, root.join("linked-too.bin")).unwrap();
    let going = Going::default();
    let tree = scan(&[root.into()], &going).unwrap();
    let groups = same(&tree, &root.join("downloads"), &Going::default()).unwrap();
    let paths: Vec<Vec<_>> =
        groups.iter().map(|group| group.iter().map(|file| file.path.clone()).collect()).collect();
    assert_eq!(paths, [[first, copy, other]]);
}

#[test]
fn which_one_stays() {
    let found = |path: &str, made| Found {
        folder: 0,
        path: path.into(),
        bytes: 1,
        length: 1,
        written: 0,
        made,
    };
    let mut group = [
        found(r"C:\Down\a.zip", 1),
        found(r"C:\Docs\a (2).zip", 1),
        found(r"C:\Docs\a - copia.zip", 0),
        found(r"C:\Docs\new\a.zip", 9),
        found(r"C:\Docs\a.zip", 5),
        found(r"C:\Docs\photocopy(x).zip", 7),
    ];
    first_the_one_that_stays(&mut group, Path::new(r"C:\Down"));
    let names: Vec<_> = group.iter().map(|file| file.path.to_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            r"C:\Docs\a.zip",
            r"C:\Docs\photocopy(x).zip",
            r"C:\Docs\new\a.zip",
            r"C:\Down\a.zip",
            r"C:\Docs\a - copia.zip",
            r"C:\Docs\a (2).zip",
        ]
    );
}

#[test]
fn one_of_each_group_always_stays() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["a.bin", "b.bin", "c.bin"] {
        file(folder.path(), name, 2 * MB, 7);
    }
    let tree = scan(&[folder.path().into()], &Going::default()).unwrap();
    let groups = same(&tree, Path::new(r"C:\x"), &Going::default()).unwrap();
    let group = groups[0].clone();
    assert_eq!(can_go(&group[1..], &groups, &Found::is_still), group[1..]);
    assert_eq!(can_go(&group, &groups, &Found::is_still), group[1..], "all were chosen");
    // the one that stayed has changed since then
    std::fs::write(&group[0].path, "x").unwrap();
    assert!(!group[0].is_still());
    assert_eq!(can_go(&group[1..], &groups, &Found::is_still), group[2..]);
}

#[test]
fn what_windows_needs_is_not_touched() {
    for path in [
        r"C:\",
        r"C:\Windows",
        r"c:\windows\System32\a.dll",
        r"C:\Users",
        r"C:\Program Files",
        r"C:\pagefile.sys",
        r"C:\$Recycle.Bin\S-1-5-18\a",
    ] {
        assert!(is_protected(Path::new(path)), "{path}");
    }
    for path in [r"C:\Program Files\Game\a.pak", r"C:\Games", r"C:\Windows.old"] {
        assert!(!is_protected(Path::new(path)), "{path}");
    }
    for mine in of_the_person() {
        assert!(is_protected(&mine) && !is_protected(&mine.join("a.zip")), "{mine:?}");
    }
}

#[test]
fn the_drives_of_this_pc() {
    let all = drives();
    assert!(all.iter().any(|drive| drive.path == Path::new(r"C:\") && drive.free < drive.size));
}

/// The person can delete what is theirs, and nothing of Windows or of a program.
#[test]
fn what_can_go() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().to_path_buf();
    for name in
        [r"Win\deep\a.bin", r"Me\Docs\b.bin", r"Me\mine\c.bin", r"other\d.bin", "pagefile.sys"]
    {
        file(&root, name, 2 * MB, 1);
    }
    let mut tree = scan(std::slice::from_ref(&root), &Going::default()).unwrap();
    tree.guard(&[root.join("WIN"), root.join("not there")], &[root.join(r"me\docs")]);
    let can = |name: &str| tree.folder_can_go(find(&tree, &root.join(name)));
    let all = ["Win", r"Win\deep", "Me", r"Me\Docs", r"Me\mine", "other"].map(can);
    assert_eq!(all, [false, false, false, false, true, true]);
    assert!(!tree.folder_can_go(0));
    let docs = find(&tree, &root.join(r"Me\Docs"));
    assert!(tree.file_can_go(docs, "b.bin") && !tree.file_can_go(0, "PageFile.sys"));
    assert!(!tree.file_can_go(find(&tree, &root.join(r"Win\deep")), "a.bin"));
    let mut names: Vec<_> =
        largest(&tree, 9).iter().map(|f| f.path.file_name().unwrap().to_owned()).collect();
    names.sort();
    assert_eq!(names, ["b.bin", "c.bin", "d.bin"]);
}

#[test]
fn the_downloads_that_nobody_touches() {
    const DAY: u64 = 24 * 60 * 60 * 10_000_000;
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let old = file(root, r"Downloads\old.zip", 2 * MB, 1);
    let larger = file(root, r"Downloads\in\larger.zip", 3 * MB, 1);
    file(root, r"Downloads2\other.zip", 2 * MB, 1);
    file(root, "beside.zip", 2 * MB, 1);
    let tree = scan(&[root.into()], &Going::default()).unwrap();
    let now = largest(&tree, 1)[0].made;
    let downloads = root.join("Downloads");
    let names = |now: u64| -> Vec<PathBuf> {
        forgotten(&tree, &downloads, now).into_iter().map(|file| file.path).collect()
    };
    assert_eq!(names(now + 80 * DAY), Vec::<PathBuf>::new());
    assert_eq!(names(now + 100 * DAY), [larger, old]);
    let shouted = PathBuf::from(downloads.to_string_lossy().to_uppercase());
    assert_eq!(
        forgotten(&tree, &shouted, now + 100 * DAY).len(),
        2,
        "Windows does not tell them apart"
    );
}
