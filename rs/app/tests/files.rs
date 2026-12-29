use std::path::{Path, PathBuf};

use optieleven_app::files::{Asked, FileMessage as M, FileOrder as O, Files, Part, Signed};
use optieleven_app::key::{Key, Whose};
use optieleven_core::files::answer::{Defender, Signature, Why, Word};
use optieleven_core::files::read::{Origin, ReadError, Seen};
use optieleven_core::files::virustotal::{Known, Trouble};

const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn path(name: &str) -> PathBuf {
    Path::new(r"C:\Users\me\Downloads").join(name)
}

fn seen() -> Part {
    let head = b"MZ\x90\0".to_vec();
    Part::Seen(Ok(Seen { sha256: "a".repeat(64), size: 4, head }))
}

fn signed() -> Part {
    let origin = Some(Origin { zone: 3, host: Some("example.com".into()) });
    Part::Signed(Signed { signature: Signature::Valid("Example".into()), origin })
}

fn known(flagged: u32) -> Part {
    Part::Asked(Asked::Known(Known { flagged, asked: 70, days: Some(900) }))
}

/// One with a file that is being checked, and its number.
fn checking(name: &str) -> (Files, u64) {
    let mut files = Files::default();
    let orders = files.update(M::Dropped(vec![path(name)]));
    let [O::Check { number, path: asked }] = &orders[..] else { panic!("{orders:?}") };
    assert_eq!(*asked, path(name));
    (files, *number)
}

fn give(files: &mut Files, number: u64, parts: Vec<Part>) {
    for part in parts {
        assert_eq!(files.update(M::Part { number, part }), []);
    }
}

#[test]
fn the_answer_waits_for_all_the_parts_in_any_order() {
    let parts = || vec![seen(), signed(), Part::Scanned(Defender::Clean), known(0)];
    for first in 0..4 {
        let (mut files, number) = checking("setup.exe");
        let mut parts = parts();
        parts.rotate_left(first);
        for part in parts {
            assert!(files.checked().unwrap().answer().is_none());
            give(&mut files, number, vec![part]);
        }
        let answer = files.checked().unwrap().answer().unwrap();
        assert_eq!((answer.points, answer.word, answer.why), (97, Word::Safe, Why::CleanSigned));
        assert_eq!(files.checked().unwrap().name, "setup.exe");
    }
}

#[test]
fn a_threat_does_not_wait() {
    let (mut files, number) = checking("setup.exe");
    give(&mut files, number, vec![Part::Scanned(Defender::Threat(None))]);
    let answer = files.checked().unwrap().answer().unwrap();
    assert_eq!((answer.word, answer.why), (Word::Dangerous, Why::Defender));
}

#[test]
fn a_file_that_windows_does_not_let_open_because_of_a_virus_is_a_threat() {
    let (mut files, number) = checking("setup.exe");
    give(&mut files, number, vec![Part::Seen(Err(ReadError::Virus))]);
    assert_eq!(files.checked().unwrap().answer().unwrap().word, Word::Dangerous);
    assert!(files.problem().is_none());
    // Defender knows its name, and nothing takes the threat away
    give(&mut files, number, vec![Part::Scanned(Defender::Failed), signed()]);
    assert_eq!(files.checked().unwrap().answer().unwrap().word, Word::Dangerous);
    // nobody will ask the antivirus programs: without reading it there is no fingerprint
    assert_eq!(files.checked().unwrap().asked, Some(Asked::NoKey));
    assert_eq!(files.update(M::AskAgain), []);
}

#[test]
fn the_answers_of_the_old_file_do_not_show_up_on_the_new_one() {
    let (mut files, old) = checking("old.exe");
    let orders = files.update(M::Dropped(vec![path("new.exe")]));
    let [O::Check { number, .. }] = &orders[..] else { panic!("{orders:?}") };
    assert_ne!(*number, old);
    give(&mut files, old, vec![Part::Scanned(Defender::Threat(None)), seen(), signed(), known(9)]);
    give(&mut files, old, vec![Part::Seen(Err(ReadError::Missing))]);
    let checked = files.checked().unwrap();
    assert_eq!(checked.name, "new.exe");
    assert!(checked.answer().is_none() && checked.asked.is_none() && files.problem().is_none());
}

#[test]
fn says_why_a_file_cannot_be_checked() {
    let mut texts = Vec::new();
    for error in [
        ReadError::Missing,
        ReadError::Busy,
        ReadError::Denied,
        ReadError::Folder,
        ReadError::Other,
    ] {
        let (mut files, number) = checking("setup.exe");
        give(&mut files, number, vec![Part::Seen(Err(error)), signed()]);
        assert!(files.checked().is_none());
        texts.push(files.problem().unwrap());
        // the next one starts clean
        files.update(M::Dropped(vec![path("b.exe")]));
        assert!(files.problem().is_none() && files.checked().is_some());
    }
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), 5);
}

#[test]
fn a_shortcut_is_changed_for_what_it_opens() {
    let (mut files, number) = checking("Game.lnk");
    give(&mut files, number, vec![Part::Really(PathBuf::from(r"D:\Games\game.exe"))]);
    let checked = files.checked().unwrap();
    assert_eq!(
        (checked.name.as_str(), &*checked.path),
        ("game.exe", Path::new(r"D:\Games\game.exe"))
    );
}

#[test]
fn nothing_dropped_or_nothing_chosen_changes_nothing() {
    let (mut files, _) = checking("setup.exe");
    assert_eq!(files.update(M::Dropped(Vec::new())), []);
    assert_eq!(files.update(M::Picked(None)), []);
    assert_eq!(files.checked().unwrap().name, "setup.exe");
    assert_eq!(files.update(M::Choose), [O::Choose]);
    assert!(matches!(&files.update(M::Picked(Some(path("b"))))[..], [O::Check { .. }]));
}

#[test]
fn a_name_that_is_written_backwards_is_shown_as_it_is() {
    let (files, _) = checking("factura\u{202e}fdp.exe");
    assert_eq!(files.checked().unwrap().shown(), "facturafdp.exe");
}

#[test]
fn only_one_at_a_time() {
    let mut files = Files::default();
    let orders = files.update(M::Dropped(vec![path("a"), path("b")]));
    assert!(matches!(&orders[..], [O::Check { path: only, .. }] if *only == path("a")));
    assert!(files.only_first());
    files.update(M::Dropped(vec![path("b")]));
    assert!(!files.only_first());
}

#[test]
fn what_is_opened_is_the_file_that_is_on_the_screen() {
    let mut files = Files::default();
    assert_eq!(files.update(M::ShowInFolder), []);
    assert_eq!(files.update(M::SeeInVirusTotal), []);
    let (mut files, number) = checking("a.exe");
    assert_eq!(files.update(M::ShowInFolder), [O::Show(path("a.exe"))]);
    assert_eq!(files.update(M::SeeInVirusTotal), []);
    give(&mut files, number, vec![seen()]);
    let page = format!("https://www.virustotal.com/gui/file/{}", "a".repeat(64));
    assert_eq!(files.update(M::SeeInVirusTotal), [O::Browse(page)]);
}

// ---------- the key

#[test]
fn without_a_key_the_rest_answers() {
    let (mut files, number) = checking("setup.exe");
    let parts = vec![seen(), signed(), Part::Scanned(Defender::Clean), Part::Asked(Asked::NoKey)];
    give(&mut files, number, parts);
    assert_eq!(files.checked().unwrap().answer().unwrap().word, Word::ProbablySafe);
    // until the thread has looked, nobody knows whether there is one
    assert_eq!(files.has_key(), None);
    files.update(M::KeyIs(Ok(false)));
    assert_eq!(files.has_key(), Some(false));
}

#[test]
fn a_new_key_asks_for_the_file_that_is_open() {
    let (mut files, number) = checking("setup.exe");
    let parts = vec![seen(), signed(), Part::Scanned(Defender::Clean), Part::Asked(Asked::NoKey)];
    give(&mut files, number, parts);
    files.update(M::KeyIs(Ok(false)));
    files.update(M::Typed(format!(" {KEY} ").into()));
    assert_eq!(files.update(M::SaveKey), [O::SaveKey(Key::new(Whose::VirusTotal, KEY).unwrap())]);
    let sha256 = "a".repeat(64);
    assert_eq!(files.update(M::KeyIs(Ok(true))), [O::Ask { number, sha256 }]);
    assert!(files.checked().unwrap().answer().is_none(), "it is being asked");
    give(&mut files, number, vec![known(0)]);
    assert_eq!(files.checked().unwrap().answer().unwrap().word, Word::Safe);
}

#[test]
fn what_is_not_a_key_is_said_and_not_saved() {
    let mut files = Files::default();
    files.update(M::Typed("hello".to_string().into()));
    assert_eq!(files.update(M::SaveKey), []);
    assert!(files.key_problem().is_some());
    files.update(M::Typed("hello2".to_string().into()));
    assert!(files.key_problem().is_none(), "it goes away when it is written again");
    files.update(M::KeyIs(Err(())));
    assert!(files.key_problem().is_some());
}

#[test]
fn a_question_that_failed_can_be_asked_again() {
    let (mut files, number) = checking("setup.exe");
    let trouble = Part::Asked(Asked::Trouble(Trouble::Offline));
    give(&mut files, number, vec![seen(), signed(), Part::Scanned(Defender::Clean), trouble]);
    assert_eq!(files.checked().unwrap().answer().unwrap().points, 74);
    let sha256 = "a".repeat(64);
    assert_eq!(files.update(M::AskAgain), [O::Ask { number, sha256 }]);
    assert!(files.checked().unwrap().answer().is_none());
    // twice does not ask twice
    assert_eq!(files.update(M::AskAgain), []);
}

#[test]
fn each_trouble_has_its_words() {
    use Trouble::*;
    let mut all: Vec<_> = [Key, Limit, Offline, Slow, Proxy, Down, Strange]
        .map(optieleven_app::files::trouble)
        .into();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 7);
}

#[test]
fn the_key_never_shows_up_by_mistake() {
    let mut files = Files::default();
    let typed = M::Typed(KEY.to_string().into());
    let first = format!("{typed:?}");
    files.update(typed);
    let orders = files.update(M::SaveKey);
    let text = format!("{first} {files:?} {orders:?}");
    assert!(!text.contains(&KEY[..8]), "{text}");
}

// ---------- links

#[test]
fn a_link_is_looked_for_in_the_browser() {
    let mut files = Files::default();
    files.update(M::Link("https://a.com/x?token=1".into()));
    assert!(files.link_is_private(), "it warns before it goes out");
    let url = "https://www.virustotal.com/gui/search/https%3A%2F%2Fa.com%2Fx%3Ftoken%3D1";
    assert_eq!(files.update(M::SearchLink), [O::Browse(url.into())]);
    files.update(M::Link("two words".into()));
    assert!(!files.link_is_private());
    assert_eq!(files.update(M::SearchLink), []);
    assert!(files.link_problem());
    files.update(M::Link(String::new()));
    assert!(!files.link_problem());
}

// ---------- what is said

/// A file with all its parts, and the sentence of its answer with the holes filled.
fn said(name: &str, parts: Vec<Part>) -> String {
    let (mut files, number) = checking(name);
    give(&mut files, number, parts);
    let checked = files.checked().unwrap();
    let (text, inside) = checked.reason(checked.answer().unwrap());
    let fill =
        |text: String, (i, value): (usize, &String)| text.replace(&format!("{{{i}}}"), value);
    let text = inside.iter().enumerate().fold(text.to_string(), fill);
    assert!(!text.contains('{'), "{text}");
    text
}

#[test]
fn the_reason_says_what_decided() {
    let clean = || Part::Scanned(Defender::Clean);
    let unsigned = || Part::Signed(Signed { signature: Signature::None, origin: None });
    let all = [
        said("a.exe", vec![seen(), signed(), clean(), known(0)]),
        said("a.exe", vec![seen(), unsigned(), clean(), known(0)]),
        said("a.exe", vec![seen(), unsigned(), clean(), known(1)]),
        said("a.exe", vec![seen(), unsigned(), clean(), known(3)]),
        said("a.exe", vec![seen(), signed(), clean(), known(2)]),
        said("a.exe", vec![seen(), signed(), clean(), known(41)]),
        said("a.exe", vec![seen(), signed(), clean(), Part::Asked(Asked::Unknown)]),
        said("a.exe", vec![seen(), unsigned(), clean(), Part::Asked(Asked::NoKey)]),
        said("a.pdf.exe", vec![seen(), unsigned(), clean(), Part::Asked(Asked::NoKey)]),
        said("a.exe", vec![Part::Scanned(Defender::Threat(None))]),
    ];
    assert!(all[0].contains("Example"), "{}", all[0]);
    assert!(
        all[2].contains("1 de 70") && all[3].contains("3 de 70") && all[5].contains("41 de 70")
    );
    for (i, one) in all.iter().enumerate() {
        assert!(all[..i].iter().all(|other| other != one), "{one}");
    }
}

#[test]
fn a_key_that_is_refused_can_be_changed() {
    let (mut files, number) = checking("a.exe");
    files.update(M::KeyIs(Ok(true)));
    assert!(!files.wants_key());
    give(&mut files, number, vec![seen(), Part::Asked(Asked::Trouble(Trouble::Key))]);
    assert!(files.wants_key());
    files.update(M::KeyIs(Ok(true)));
    assert!(!files.wants_key(), "it is asked again with the new one");
}
