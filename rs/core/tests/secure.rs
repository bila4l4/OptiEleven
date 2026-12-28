//! The folder of the undo copies. What needs an administrator runs only on GitHub runners.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use optieleven_core::fake::FakeSystem;
use optieleven_core::secure::{is_trusted, open_secure};
use optieleven_core::store::Backup;
use optieleven_core::system::{Kind, System};
use serde_json::json;

fn junction(link: &Path, target: &Path) {
    let made =
        Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
    assert!(made.status.success(), "{made:?}");
}

#[test]
fn trusts_only_windows_and_administrators() {
    assert!(is_trusted(Path::new(r"C:\Users")));
    let folder = tempfile::tempdir().unwrap();
    assert!(!is_trusted(&folder.path().join("missing")));
    // a link to something good is not good, and neither is what is inside
    let link = folder.path().join("link");
    junction(&link, Path::new(r"C:\Users"));
    assert!(!is_trusted(&link));
    assert!(!is_trusted(&link.join("Public")));
}

#[test]
fn does_not_trust_what_a_person_made() {
    // an administrator's files belong to Administrators, so this only means something without those rights
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    fs::write(&file, "x").unwrap();
    if fs::File::open(r"C:\Windows\System32\config\SAM").is_err_and(|e| e.raw_os_error() == Some(5))
    {
        assert!(!is_trusted(&file));
        assert!(!is_trusted(folder.path()));
    }
}

#[test]
fn a_mark_that_cannot_be_written_moves_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut sys = FakeSystem::default();
    sys.fail_on.insert(r"HKLM:\SOFTWARE\OptiEleven\SecureFolder".into());
    let path = folder.path().join("secure");
    assert!(open_secure(&mut sys, &path).is_err());
    assert!(!path.exists());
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
    fn path(&self) -> PathBuf {
        self.folder.path().join("OptiEleven.secure")
    }
    fn open(&mut self) -> optieleven_core::secure::SecureFolder {
        let path = self.path();
        open_secure(&mut self.sys, &path).unwrap()
    }
}

/// Gives a file to Users, as if another account had made it.
fn give_away(path: &Path) {
    let done =
        Command::new("icacls").arg(path).args(["/setowner", "*S-1-5-32-545"]).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn makes_it_protected() {
    let mut pc = Admin::new();
    let secure = pc.open();
    assert_eq!((secure.set_aside.as_ref(), secure.note.as_ref()), (None, None));
    assert!(is_trusted(&pc.path()));
    let list = Command::new("icacls").arg(pc.path()).output().unwrap();
    let list = String::from_utf8_lossy(&list.stdout).into_owned();
    // three, none of them inherited: administrators and SYSTEM all, users read
    assert_eq!(list.matches("(OI)(CI)").count(), 3, "{list}");
    assert_eq!((list.matches("(F)").count(), list.matches("(RX)").count()), (2, 1), "{list}");
    assert!(!list.contains("(I)"), "{list}");
    let mark = pc.sys.reg(r"HKLM:\SOFTWARE\OptiEleven", "SecureFolder").unwrap();
    assert_eq!(mark.value, json!(pc.path().to_str().unwrap()));
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn keeps_what_is_its_own() {
    let mut pc = Admin::new();
    pc.open().store().unwrap().save("a", &Backup::default()).unwrap();
    let again = pc.open();
    assert_eq!(again.set_aside, None);
    assert!(again.store().unwrap().has("a"));
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_folder_that_was_already_there_is_set_aside() {
    let mut pc = Admin::new();
    fs::create_dir(pc.path()).unwrap();
    fs::write(pc.path().join("backup.json"), r#"{"a":{}}"#).unwrap();
    let secure = pc.open();
    let aside = secure.set_aside.clone().unwrap();
    assert!(aside.join("backup.json").exists());
    assert!(secure.note.as_ref().unwrap().contains(".untrusted-"));
    assert!(!secure.store().unwrap().has("a"));
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_file_of_someone_else_sets_it_aside() {
    let mut pc = Admin::new();
    pc.open();
    fs::create_dir(pc.path().join("deeper")).unwrap();
    let file = pc.path().join("deeper").join("x");
    fs::write(&file, "x").unwrap();
    give_away(&file);
    assert!(pc.open().set_aside.is_some());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_link_inside_is_not_followed() {
    let mut pc = Admin::new();
    pc.open();
    let outside = pc.folder.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("x"), "x").unwrap();
    junction(&pc.path().join("link"), &outside);
    assert!(pc.open().set_aside.is_some());
    assert!(outside.join("x").exists());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn the_uninstaller_keeps_files_of_their_owners() {
    let mut pc = Admin::new();
    pc.open();
    let files = pc.path().join("uninstall").join("2026").join("files");
    fs::create_dir_all(&files).unwrap();
    fs::write(files.join("x"), "x").unwrap();
    give_away(&files.join("x"));
    assert_eq!(pc.open().set_aside, None);
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn copies_of_someone_else_are_not_read() {
    let mut pc = Admin::new();
    let secure = pc.open();
    let file = pc.path().join("backup.json");
    fs::write(&file, r#"{"a":{}}"#).unwrap();
    give_away(&file);
    assert!(secure.store().is_err());
    // the kind of the mark is the one of 2.9
    let mark = pc.sys.reg(r"HKLM:\SOFTWARE\OptiEleven", "SecureFolder").unwrap();
    assert_eq!(mark.kind, Some(Kind::String));
}
