use optieleven_core::files::answer::*;
use optieleven_core::files::defender;
use optieleven_core::files::links::*;
use optieleven_core::files::name::{Kind, Trick, kind, trick};
use optieleven_core::files::virustotal::{self, Known};

const DAY: u64 = 24 * 60 * 60;

fn known(flagged: u32) -> Engines {
    Engines::Known(Known { flagged, asked: 70, days: Some(900) })
}

fn signed() -> Signature {
    Signature::Valid("Example".into())
}

/// A program that everybody knows, signed, from a page of the Internet.
fn good() -> Facts {
    Facts {
        kind: Kind::Program,
        trick: None,
        from_internet: true,
        signature: signed(),
        defender: Defender::Clean,
        engines: known(0),
    }
}

fn points(facts: Facts) -> u8 {
    answer(&facts).points
}

#[test]
fn each_line_of_the_table() {
    let none = Signature::None;
    let clean = |days| Engines::Known(Known { flagged: 0, asked: 70, days });
    let threat = Defender::Threat(None);
    assert_eq!(points(good()), 97);
    assert_eq!(points(Facts { defender: threat.clone(), ..good() }), 2);
    assert_eq!(points(Facts { engines: known(5), ..good() }), 19);
    assert_eq!(points(Facts { engines: known(48), ..good() }), 8);
    assert_eq!(points(Facts { engines: known(300), ..good() }), 1);
    assert_eq!(points(Facts { trick: Some(Trick::Double), ..good() }), 10);
    assert_eq!(points(Facts { signature: Signature::Withdrawn, ..good() }), 15);
    assert_eq!(points(Facts { signature: Signature::Changed, ..good() }), 30);
    assert_eq!(points(Facts { engines: known(3), ..good() }), 41);
    assert_eq!(points(Facts { engines: known(4), ..good() }), 41);
    assert_eq!(points(Facts { engines: known(1), signature: none.clone(), ..good() }), 50);
    assert_eq!(points(Facts { engines: known(2), ..good() }), 62);
    assert_eq!(points(Facts { engines: clean(Some(6)), ..good() }), 74);
    assert_eq!(points(Facts { engines: clean(Some(7)), ..good() }), 97);
    assert_eq!(points(Facts { kind: Kind::Other, signature: none.clone(), ..good() }), 94);
    assert_eq!(points(Facts { signature: none.clone(), ..good() }), 87);
    let alone = |engines: Engines| Facts { engines, ..good() };
    for engines in [Engines::Unknown, Engines::NotAsked] {
        assert_eq!(points(alone(engines.clone())), 74);
        let unsigned = Facts { signature: none.clone(), ..alone(engines.clone()) };
        assert_eq!(points(unsigned.clone()), 45);
        assert_eq!(points(Facts { kind: Kind::Package, ..unsigned.clone() }), 55);
        let own = Facts { kind: Kind::Package, from_internet: false, ..unsigned.clone() };
        assert_eq!(points(own), 70);
        assert_eq!(points(Facts { kind: Kind::Other, ..unsigned.clone() }), 70);
        // nobody has looked at it
        for defender in [Defender::Off, Defender::Failed] {
            let less = Facts { defender, ..unsigned.clone() };
            assert_eq!(points(less.clone()), 30);
            assert_eq!(points(Facts { signature: signed(), ..less }), 59);
        }
    }
}

#[test]
fn the_worst_thing_decides_whatever_the_rest_says() {
    let all = Facts {
        defender: Defender::Threat(Some("Virus:X/Y".into())),
        engines: known(60),
        trick: Some(Trick::Turned),
        signature: Signature::Changed,
        ..good()
    };
    assert_eq!(answer(&all).word, Word::Dangerous);
    assert_eq!(answer(&all).why, Why::Defender);
    // the antivirus programs do not know it, and Defender does
    let new = Facts { engines: Engines::Unknown, ..all };
    assert_eq!(answer(&new).word, Word::Dangerous);
}

#[test]
fn a_file_that_nobody_knows_is_never_safe() {
    for kind in [Kind::Program, Kind::Package, Kind::Other] {
        for signature in [signed(), Signature::None, Signature::Unknown] {
            for engines in [Engines::Unknown, Engines::NotAsked] {
                let facts = Facts { kind, signature: signature.clone(), engines, ..good() };
                assert_ne!(answer(&facts).word, Word::Safe, "{facts:?}");
            }
        }
    }
}

#[test]
fn few_engines_are_as_none() {
    // half of the engines did not answer: that is not a clean file
    let few = Engines::Known(Known { flagged: 0, asked: 39, days: Some(900) });
    assert_eq!(answer(&Facts { engines: few, ..good() }).word, Word::ProbablySafe);
    // but what they flag counts
    let bad = Engines::Known(Known { flagged: 5, asked: 20, days: Some(900) });
    assert_eq!(answer(&Facts { engines: bad, ..good() }).word, Word::Dangerous);
}

#[test]
fn the_words_start_where_the_table_says() {
    let words = [(100, Word::Safe), (85, Word::Safe), (84, Word::ProbablySafe)];
    for (points, word) in words {
        assert_eq!(Word::of(points), word);
    }
    assert_eq!(Word::of(60), Word::ProbablySafe);
    assert_eq!(Word::of(59), Word::Suspicious);
    assert_eq!(Word::of(25), Word::Suspicious);
    assert_eq!(Word::of(24), Word::Dangerous);
}

// ---------- the name

#[test]
fn a_name_that_hides_what_it_is() {
    let program = b"MZ\x90\x00";
    assert_eq!(trick("invoice.pdf.exe", program, true), Some(Trick::Double));
    assert_eq!(trick("PHOTO.JPG.SCR", program, true), Some(Trick::Double));
    assert_eq!(trick("song.mp3.js", b"var a", true), Some(Trick::Double));
    assert_eq!(trick("photo.jpg", program, true), Some(Trick::Content));
    assert_eq!(trick("letter.txt", b"\x7fELF", true), None);
    assert_eq!(trick("cod\u{202e}fdp.exe", program, true), Some(Trick::Turned));
    assert_eq!(trick("photo.jpg           .exe", program, true), Some(Trick::Spaces));
}

#[test]
fn an_honest_name_is_not_a_trick() {
    let program = b"MZ\x90\x00";
    for name in ["setup.exe", "setup.v1.2.exe", "node-v26.13.0.x64.exe", "my game.exe", "x.dll"] {
        assert_eq!(trick(name, program, true), None, "{name}");
    }
    for name in ["archive.tar.gz", "photo.jpg", "notes.txt.bak", "backup.pdf.zip", "MZ.txt"] {
        assert_eq!(trick(name, b"abcd", true), None, "{name}");
    }
    // a text can start with these two letters
    assert_eq!(trick("list.txt", b"MZ is a code", true), None);
    // it has no ending, so its name says nothing
    assert_eq!(trick("setup", program, true), None);
}

#[test]
fn what_kind_of_file_it_is() {
    assert_eq!(kind("a.EXE", b""), Kind::Program);
    assert_eq!(kind("a.lnk", b""), Kind::Program);
    assert_eq!(kind("no ending", b"MZ\x90\x00"), Kind::Program);
    assert_eq!(kind("a.zip", b"PK"), Kind::Package);
    assert_eq!(kind("a.docm", b"PK"), Kind::Package);
    assert_eq!(kind("a.docx", b"PK"), Kind::Other);
    assert_eq!(kind("a", b""), Kind::Other);
}

/// Windows calls the shortcut to a photo `photo.jpg.lnk`.
#[test]
fn a_shortcut_made_here_is_not_a_trick() {
    assert_eq!(trick("photo.jpg.lnk", b"L\0\0\0", false), None);
    assert_eq!(trick("photo.jpg.lnk", b"L\0\0\0", true), Some(Trick::Double));
    assert_eq!(trick("photo.jpg.exe", b"MZ\x90\x00", false), Some(Trick::Double));
}

// ---------- Defender: the same answers as 2.9

#[test]
fn what_defender_says() {
    let read = defender::read;
    assert_eq!(read(Some(0), "found no threats."), Defender::Clean);
    let found = "Scanning C:\\a.com found 1 threats.\r\n\r\n<===LIST===>\r\nThreat                  : Virus:DOS/EICAR_Test_File\r\n";
    let name = Some("Virus:DOS/EICAR_Test_File".to_string());
    assert_eq!(read(Some(2), found), Defender::Threat(name.clone()));
    // the word is in the language of Windows, and the name is not
    let german = "Bedrohung  : Virus:DOS/EICAR_Test_File\r\n";
    assert_eq!(read(Some(2), german), Defender::Threat(name));
    assert_eq!(read(Some(2), ""), Defender::Threat(None));
    assert_eq!(read(Some(2), "CmdTool: Failed with hr = 0x80070002."), Defender::Failed);
    assert_eq!(read(Some(5), ""), Defender::Failed);
    assert_eq!(read(None, ""), Defender::Failed);
}

#[test]
fn defender_only_works_when_it_is_the_one_in_charge() {
    assert!(defender::is_active(true, "Normal"));
    assert!(defender::is_active(true, ""));
    assert!(!defender::is_active(false, "Normal"));
    for mode in ["Passive Mode", "EDR Block Mode", "SxS Passive Mode", "Not running"] {
        assert!(!defender::is_active(true, mode), "{mode}");
    }
}

// ---------- VirusTotal

const NOW: u64 = 1_800_000_000;

#[test]
fn reads_the_answer_of_virustotal() {
    let stats = r#"{"confirmed-timeout":1,"failure":2,"harmless":3,"malicious":4,"suspicious":1,"timeout":5,"type-unsupported":6,"undetected":60}"#;
    let first = NOW - 10 * DAY - 5;
    let text = format!(
        r#"{{"data":{{"attributes":{{"last_analysis_stats":{stats},"first_submission_date":{first}}}}}}}"#
    );
    // the ones that did not answer do not count
    assert_eq!(virustotal::read(&text, NOW), Some(Known { flagged: 5, asked: 68, days: Some(10) }));
    let few = r#"{"data":{"attributes":{"last_analysis_stats":{"malicious":2,"undetected":50}}}}"#;
    assert_eq!(virustotal::read(few, NOW), Some(Known { flagged: 2, asked: 52, days: None }));
    // a clock that is behind
    let later = r#"{"data":{"attributes":{"last_analysis_stats":{"undetected":50},"first_submission_date":1900000000}}}"#;
    assert_eq!(virustotal::read(later, NOW).unwrap().days, Some(0));
    for bad in ["", "{}", "[]", "<html>", r#"{"data":{"attributes":{}}}"#] {
        assert_eq!(virustotal::read(bad, NOW), None, "{bad}");
    }
}

#[test]
fn an_answer_without_engines_is_not_a_clean_file() {
    let none = r#"{"data":{"attributes":{"last_analysis_stats":{"undetected":0}}}}"#;
    let known = virustotal::read(none, NOW).unwrap();
    let facts = Facts { engines: Engines::Known(known), ..good() };
    assert_eq!(answer(&facts).word, Word::ProbablySafe);
}

#[test]
fn a_key_has_64_digits() {
    let key = "0123456789abcdefABCDEF".repeat(3)[..64].to_string();
    assert!(virustotal::is_key(&key));
    assert!(!virustotal::is_key(&key[1..]));
    assert!(!virustotal::is_key(&format!("{}g", &key[1..])));
    assert!(!virustotal::is_key(&format!("{}\r\nHost: x", &key[..55])));
    assert!(!virustotal::is_key(""));
}

#[test]
fn addresses_of_virustotal() {
    let sha = "AB".repeat(32);
    let low = "ab".repeat(32);
    assert_eq!(api_url(&sha).unwrap(), format!("https://www.virustotal.com/api/v3/files/{low}"));
    assert_eq!(page_url(&sha).unwrap(), format!("https://www.virustotal.com/gui/file/{low}"));
    assert_eq!(page_url("../x"), None);
    assert_eq!(page_url(&format!("{sha}\n")), None);
}

#[test]
fn looks_for_a_link_like_2_9() {
    let begin = "https://www.virustotal.com/gui/search/";
    assert_eq!(search_url(" example.com ").unwrap(), format!("{begin}example.com"));
    // what goes after # never reaches a web server, and can be private
    assert_eq!(
        search_url("https://a.b/c?d=1&e=ñ#secret").unwrap(),
        format!("{begin}https%3A%2F%2Fa.b%2Fc%3Fd%3D1%26e%3D%C3%B1")
    );
    for bad in ["", "   ", "#only", "two words", "a\tb"] {
        assert!(search_url(bad).is_none(), "{bad}");
    }
    assert!(search_url(&"a".repeat(2048)).is_some());
    assert!(search_url(&"a".repeat(2049)).is_none());
}

#[test]
fn what_virustotal_answers() {
    use optieleven_core::files::virustotal::{Trouble, reply};
    let error = |code: &str| format!(r#"{{"error":{{"code":"{code}","message":"x"}}}}"#);
    let good = r#"{"data":{"attributes":{"last_analysis_stats":{"undetected":60}}}}"#;
    let known = Known { flagged: 0, asked: 60, days: None };
    assert_eq!(reply(200, good, NOW), Ok(Some(known)));
    assert_eq!(reply(404, &error("NotFoundError"), NOW), Ok(None));
    for code in ["WrongCredentialsError", "AuthenticationRequiredError", "UserNotActiveError"] {
        assert_eq!(reply(401, &error(code), NOW), Err(Trouble::Key), "{code}");
    }
    assert_eq!(reply(403, &error("ForbiddenError"), NOW), Err(Trouble::Key));
    for code in ["QuotaExceededError", "TooManyRequestsError"] {
        assert_eq!(reply(429, &error(code), NOW), Err(Trouble::Limit), "{code}");
    }
    assert_eq!(reply(429, "", NOW), Err(Trouble::Limit));
    assert_eq!(reply(503, &error("TransientError"), NOW), Err(Trouble::Down));
    assert_eq!(reply(502, "<html>", NOW), Err(Trouble::Down));
    assert_eq!(reply(407, "", NOW), Err(Trouble::Proxy));
    // the page of a hotel or of a company is not "VirusTotal does not know it", nor a wrong key
    for status in [200, 302, 401, 403, 404] {
        assert_eq!(reply(status, "<html>Welcome</html>", NOW), Err(Trouble::Strange), "{status}");
    }
}
