use std::fs;

use optieleven_app::key::{Key, forget, load, save};

const TEXT: &str = "0123456789abcdef0123456789ABCDEF0123456789abcdef0123456789abcdef";

fn key() -> Key {
    Key::new(TEXT).unwrap()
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
    forget(&inside).unwrap();
    assert!(load(&inside).is_none());
    assert_eq!(fs::read_dir(&inside).unwrap().count(), 0);
    // twice is not a mistake
    forget(&inside).unwrap();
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
    assert_eq!(Key::new(&format!("  {TEXT}\r\n")), Some(key()));
    for wrong in ["", "abc", &TEXT[1..], &format!("{TEXT}0"), &TEXT.replace('0', "g")] {
        assert!(Key::new(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn a_key_is_never_written_by_mistake() {
    let text = format!("{:?} {:#?}", key(), Some(key()));
    assert!(!text.contains(&TEXT[..6]), "{text}");
}
