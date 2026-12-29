use std::fs;
use std::path::Path;

use std::process::Command;

use optieleven_app::key::{self, Key, Whose, forget, save};

use Whose::{Claude, VirusTotal};

const TEXT: &str = "0123456789abcdef0123456789ABCDEF0123456789abcdef0123456789abcdef";

fn key() -> Key {
    Key::new(VirusTotal, TEXT).unwrap()
}

fn load(folder: &Path) -> Option<Key> {
    key::load(folder, VirusTotal)
}

#[test]
fn a_key_comes_back_and_the_disk_does_not_show_it() {
    let folder = tempfile::tempdir().unwrap();
    let inside = folder.path().join("new");
    assert!(load(&inside).is_none());
    save(&inside, &key()).unwrap();
    assert_eq!(load(&inside), Some(key()));
    let files: Vec<_> = fs::read_dir(&inside).unwrap().flatten().collect();
    assert_eq!(files.len(), 1, "nothing is left beside it");
    let bytes = fs::read(files[0].path()).unwrap();
    let wide: Vec<u8> = TEXT.encode_utf16().flat_map(u16::to_le_bytes).collect();
    for part in [&TEXT.as_bytes()[..16], &wide[..32]] {
        assert!(!bytes.windows(part.len()).any(|found| found == part));
    }
    forget(&inside, VirusTotal).unwrap();
    assert!(load(&inside).is_none());
    assert_eq!(fs::read_dir(&inside).unwrap().count(), 0);
    // twice is not a mistake
    forget(&inside, VirusTotal).unwrap();
}

#[test]
fn a_damaged_file_is_no_key() {
    let folder = tempfile::tempdir().unwrap();
    save(folder.path(), &key()).unwrap();
    let file = fs::read_dir(folder.path()).unwrap().flatten().next().unwrap().path();
    let mut bytes = fs::read(&file).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    for wrong in [bytes, Vec::new(), TEXT.as_bytes().to_vec()] {
        fs::write(&file, wrong).unwrap();
        assert!(load(folder.path()).is_none());
    }
}

#[test]
fn only_what_looks_like_a_key_is_one() {
    // people copy it with a space or a new line
    assert_eq!(Key::new(VirusTotal, &format!("  {TEXT}\r\n")), Some(key()));
    for wrong in ["", "abc", &TEXT[1..], &format!("{TEXT}0"), &TEXT.replace('0', "g")] {
        assert!(Key::new(VirusTotal, wrong).is_none(), "{wrong}");
    }
}

#[test]
fn a_key_is_never_written_by_mistake() {
    let text = format!("{:?} {:#?}", key(), Some(key()));
    assert!(!text.contains(&TEXT[..6]), "{text}");
}

fn claude() -> String {
    format!("sk-ant-test-{}", "0".repeat(40))
}

#[test]
fn each_one_has_its_place() {
    let folder = tempfile::tempdir().unwrap();
    let own = Key::new(Claude, &claude()).unwrap();
    assert!(Key::new(Claude, TEXT).is_none() && Key::new(VirusTotal, &claude()).is_none());
    save(folder.path(), &own).unwrap();
    assert!(load(folder.path()).is_none());
    save(folder.path(), &key()).unwrap();
    assert_eq!(key::load(folder.path(), Claude), Some(own));
    forget(folder.path(), Claude).unwrap();
    assert_eq!((key::load(folder.path(), Claude), load(folder.path())), (None, Some(key())));
}

#[test]
fn the_key_of_2_9_goes_on_working() {
    let parent = tempfile::tempdir().unwrap();
    let (old, folder) = (parent.path().join("ai.key"), parent.path().join("Panel"));
    let order = format!(
        "ConvertFrom-SecureString (ConvertTo-SecureString '{}' -AsPlainText -Force)",
        claude()
    );
    // started from PowerShell 7, as on GitHub, it would look for its modules in the ones of 7
    let made = Command::new("powershell")
        .args(["-NoProfile", "-Command", &order])
        .env_remove("PSModulePath")
        .output()
        .unwrap();
    assert!(!made.stdout.is_empty(), "{}", String::from_utf8_lossy(&made.stderr));
    fs::write(&old, made.stdout).unwrap();
    assert_eq!(key::load(&folder, Claude), Key::new(Claude, &claude()));
    assert!(load(&folder).is_none());
    forget(&folder, Claude).unwrap();
    assert!(!old.exists() && key::load(&folder, Claude).is_none());
    for wrong in ["", "zz", "0", "00ff"] {
        fs::write(&old, wrong).unwrap();
        assert!(key::load(&folder, Claude).is_none(), "{wrong}");
    }
}
