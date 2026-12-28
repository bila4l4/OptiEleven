//! Where everything is, and what comes from older versions. What needs an administrator runs only on GitHub runners.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use optieleven_core::fake::FakeSystem;
use optieleven_core::folders::{Folders, open_data};
use optieleven_core::secure::{is_trusted, open_secure_from};

#[test]
fn the_folders_of_this_pc() {
    let folders = Folders::of_this_pc().unwrap();
    assert!(folders.secure.ends_with(r"ProgramData\OptiEleven.secure"), "{:?}", folders.secure);
    assert!(folders.data.ends_with(r"ProgramData\OptiEleven"), "{:?}", folders.data);
    assert!(folders.user.ends_with(r"AppData\Local\OptiEleven\data"), "{:?}", folders.user);
}

// ---------- as administrator

struct Admin {
    folder: tempfile::TempDir,
    sys: FakeSystem,
}

impl Admin {
    fn new() -> Self {
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"), "changes Windows");
        Self { folder: tempfile::tempdir().unwrap(), sys: FakeSystem::default() }
    }
    fn data(&self) -> PathBuf {
        self.folder.path().join("OptiEleven")
    }
    fn old(&self) -> PathBuf {
        self.data().join("secure")
    }
    fn secure(&self) -> PathBuf {
        self.folder.path().join("OptiEleven.secure")
    }
    /// As version 2.3 left it.
    fn with_old_copies() -> Self {
        let pc = Self::new();
        fs::create_dir_all(pc.old()).unwrap();
        fs::write(pc.old().join("backup.json"), r#"{"a":{}}"#).unwrap();
        pc
    }
    fn open(&mut self) -> optieleven_core::secure::SecureFolder {
        let (secure, old) = (self.secure(), self.old());
        open_secure_from(&mut self.sys, &secure, Some(&old)).unwrap()
    }
    fn aside(&self) -> Option<PathBuf> {
        let entries = fs::read_dir(self.folder.path()).unwrap().map(|e| e.unwrap().path());
        entries.into_iter().find(|p| p.to_string_lossy().contains("OptiEleven.untrusted-"))
    }
}

/// Gives it to Users, as if another account had made it.
fn give_away(path: &Path) {
    let done =
        Command::new("icacls").arg(path).args(["/setowner", "*S-1-5-32-545"]).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn old_copies_are_moved_whole() {
    let mut pc = Admin::with_old_copies();
    let secure = pc.open();
    assert_eq!((secure.note.as_ref(), secure.old.as_ref()), (None, None));
    assert!(secure.store().unwrap().has("a"));
    assert!(!pc.old().exists());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn copies_of_two_versions_are_not_mixed() {
    let mut pc = Admin::with_old_copies();
    fs::rename(pc.old(), pc.folder.path().join("later")).unwrap();
    pc.open();
    fs::write(pc.secure().join("backup.json"), r#"{"b":{}}"#).unwrap();
    fs::rename(pc.folder.path().join("later"), pc.old()).unwrap();
    let secure = pc.open();
    assert!(secure.old.as_ref().unwrap().contains("versión anterior"));
    let store = secure.store().unwrap();
    assert!(store.has("b") && !store.has("a"));
    assert_eq!(store.lost, secure.old);
    assert!(pc.old().join("backup.json").exists());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn old_copies_of_another_account_are_not_used() {
    let mut pc = Admin::with_old_copies();
    give_away(&pc.old());
    let secure = pc.open();
    assert!(secure.old.as_ref().unwrap().contains("no es de fiar"));
    assert!(!secure.store().unwrap().has("a"));
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn copies_of_the_first_versions_count_only_if_an_administrator_wrote_them() {
    for theirs in [false, true] {
        let mut pc = Admin::new();
        fs::create_dir(pc.data()).unwrap();
        let loose = pc.data().join("backup.json");
        fs::write(&loose, r#"{"a":{}}"#).unwrap();
        if theirs {
            give_away(&loose);
        }
        let secure = pc.open();
        assert_eq!(secure.store().unwrap().has("a"), !theirs);
        assert_eq!((secure.note.is_some(), loose.exists()), (theirs, theirs));
    }
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn the_data_folder_is_made_protected() {
    let pc = Admin::new();
    let data = open_data(&pc.data()).unwrap();
    assert_eq!((data.note, data.old), (None, None));
    assert!(is_trusted(&pc.data()));
    fs::write(pc.data().join("history.jsonl"), "x").unwrap();
    assert_eq!(open_data(&pc.data()).unwrap().note, None);
    assert!(pc.data().join("history.jsonl").exists());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_data_folder_of_another_account_starts_again_with_what_is_ours() {
    let pc = Admin::with_old_copies();
    fs::write(pc.data().join("lang.txt"), "fr").unwrap();
    fs::write(pc.data().join("other.exe"), "x").unwrap();
    give_away(&pc.data());
    let data = open_data(&pc.data()).unwrap();
    assert!(data.note.unwrap().contains(".untrusted-"));
    assert!(is_trusted(&pc.data()));
    assert_eq!(fs::read_to_string(pc.data().join("lang.txt")).unwrap(), "fr");
    assert!(!pc.data().join("other.exe").exists());
    assert!(pc.aside().unwrap().join("other.exe").exists());
    // its undo copies cannot be trusted either, and the next start still knows it
    assert!(data.old.as_ref().unwrap().contains("no es de fiar"));
    assert_eq!(open_data(&pc.data()).unwrap().old, data.old);
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_link_in_the_place_of_the_data_folder_is_not_followed() {
    let pc = Admin::new();
    let other = pc.folder.path().join("other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("lang.txt"), "fr").unwrap();
    let made = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(pc.data()).arg(&other).output();
    assert!(made.unwrap().status.success());
    assert!(open_data(&pc.data()).unwrap().note.is_some());
    assert!(is_trusted(&pc.data()));
    assert!(!pc.data().join("lang.txt").exists());
    assert_eq!(fs::read_to_string(other.join("lang.txt")).unwrap(), "fr");
}
