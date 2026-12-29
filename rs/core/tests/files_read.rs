//! They read files of their own and two of Windows, and change nothing of the PC.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use optieleven_core::files::answer::{Defender, Signature};
use optieleven_core::files::read::*;
use optieleven_core::files::signature::signature;

const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const MILLION: &str = "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0";

fn go() -> bool {
    false
}

fn system(name: &str) -> PathBuf {
    Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32").join(name)
}

#[test]
fn the_fingerprint_of_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("ñ 文 a.bin");
    let million = "a".repeat(1_000_000);
    for (text, sha) in [("", EMPTY), ("abc", ABC), (&million, MILLION)] {
        fs::write(&file, text).unwrap();
        let seen = fingerprint(&file, &go).unwrap();
        assert_eq!((seen.sha256.as_str(), seen.size), (sha, text.len() as u64));
        assert!(text.as_bytes().starts_with(&seen.head));
        assert!(seen.head.len() >= text.len().min(64));
    }
}

#[test]
fn why_a_file_cannot_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let why = |path: &Path| fingerprint(path, &go).unwrap_err();
    assert_eq!(why(folder.path()), ReadError::Folder);
    assert_eq!(why(&folder.path().join("no")), ReadError::Missing);
    assert_eq!(why(&folder.path().join("no/no")), ReadError::Missing);
    let file = folder.path().join("a");
    let mut mine = OpenOptions::new();
    let mine = mine.write(true).create(true).truncate(true).share_mode(0).open(&file).unwrap();
    assert_eq!(why(&file), ReadError::Busy);
    drop(mine);
    assert_eq!(fingerprint(&file, &|| true).unwrap_err(), ReadError::Stopped);
    assert!(fingerprint(&file, &go).is_ok());
}

#[test]
fn what_windows_says_when_defender_stops_a_file() {
    assert_eq!(ReadError::of(225), ReadError::Virus);
    assert_eq!(ReadError::of(226), ReadError::Virus);
    assert_eq!(ReadError::of(5), ReadError::Denied);
    assert_eq!(ReadError::of(33), ReadError::Busy);
    assert_eq!(ReadError::of(1117), ReadError::Other);
}

#[test]
fn a_file_that_is_being_written_can_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a");
    fs::write(&file, "abc").unwrap();
    let _writing = OpenOptions::new().append(true).open(&file).unwrap();
    assert_eq!(fingerprint(&file, &go).unwrap().sha256, ABC);
}

// ---------- the signature

#[test]
fn who_signed_a_program() {
    // one has it inside, and the other in a catalogue of Windows
    for name in ["kernel32.dll", "notepad.exe"] {
        match signature(&system(name)) {
            Signature::Valid(who) => assert!(who.contains("Microsoft"), "{name}: {who}"),
            other => panic!("{name}: {other:?}"),
        }
    }
}

#[test]
fn a_file_without_a_signature() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["a.txt", "a.exe", "a.msi", "a.ps1", "a"] {
        let file = folder.path().join(name);
        for text in ["", "abc", "MZ"] {
            fs::write(&file, text).unwrap();
            assert_eq!(signature(&file), Signature::None, "{name} {text}");
        }
    }
    assert_eq!(signature(&folder.path().join("no")), Signature::None);
}

#[test]
fn a_program_that_was_changed_after_it_was_signed() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a.dll");
    let mut bytes = fs::read(system("kernel32.dll")).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    fs::write(&file, bytes).unwrap();
    assert_eq!(signature(&file), Signature::Changed);
}

// ---------- where it comes from

#[test]
fn where_a_file_was_downloaded_from() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a.zip");
    fs::write(&file, "abc").unwrap();
    assert_eq!(origin(&file), None);
    let mark = folder.path().join("a.zip:Zone.Identifier");
    fs::write(&mark, "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://a.example.com/x.zip\r\n")
        .unwrap();
    let from = |host: Option<&str>| Some(Origin { zone: 3, host: host.map(String::from) });
    assert_eq!(origin(&file), from(Some("a.example.com")));
    fs::write(&mark, "[ZoneTransfer]\nZoneId=3\n").unwrap();
    assert_eq!(origin(&file), from(None));
}

#[test]
fn reads_the_mark_of_a_download() {
    let host = |text: &str| read_mark(&format!("[ZoneTransfer]\nZoneId=3\n{text}")).unwrap().host;
    let some = |text: &str| Some(text.to_string());
    assert_eq!(host("HostUrl=https://me:secret@a.com:8080/x?y=1#z"), some("a.com"));
    assert_eq!(host("ReferrerUrl=https://page.com/\nHostUrl=about:internet"), some("page.com"));
    assert_eq!(host("ReferrerUrl=https://page.com/\nHostUrl=https://cdn.com/a"), some("cdn.com"));
    assert_eq!(host("HostUrl=file:///C:/a"), None);
    assert_eq!(host("HostUrl=https:///a"), None);
    assert_eq!(host("HostUrl=blob:https://a.com/1"), None);
    // what is not a name of a computer is not shown
    assert_eq!(host("HostUrl=https://a\u{202e}b.com/"), None);
    assert_eq!(read_mark(""), None);
    assert_eq!(read_mark("ZoneId=x"), None);
    assert!(!read_mark("ZoneId=2").unwrap().is_internet());
    assert!(read_mark("ZoneId=3").unwrap().is_internet());
    assert!(read_mark("ZoneId=4").unwrap().is_internet());
}

// ---------- Defender

#[test]
fn defender_looks_at_a_clean_file() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a ñ & b.txt");
    fs::write(&file, "a clean file").unwrap();
    let found = scan(&file, &go);
    // a PC can have another antivirus
    assert!(matches!(found, Defender::Clean | Defender::Off), "{found:?}");
    assert!(file.exists());
}

#[test]
#[ignore = "only on GitHub: it writes the test file of the antivirus programs"]
fn defender_finds_a_threat_and_leaves_it_there() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a.com");
    // in pieces, so that this file is not one
    let text = [r"X5O!P%@AP[4\PZX54(P^)7CC)7}", "$EICAR-STANDARD-", "ANTIVIRUS-TEST-FILE!$H+H*"];
    fs::write(&file, text.concat()).unwrap();
    let read = fingerprint(&file, &go);
    let found = scan(&file, &go);
    eprintln!("read: {read:?}; found: {found:?}");
    assert!(matches!(found, Defender::Threat(_) | Defender::Off), "{found:?}");
}
