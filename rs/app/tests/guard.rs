use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use optieleven_app::files::{Asked, FileMessage, FileOrder, Part, Signed};
use optieleven_app::guard::{Tools, start};
use optieleven_app::key::{Key, Whose};
use optieleven_app::state::Message;
use optieleven_core::files::answer::{Defender, Signature};
use optieleven_core::files::read::{ReadError, Seen};
use optieleven_core::files::virustotal::{Known, Trouble};

#[derive(Clone, Default)]
struct Fake {
    key: Arc<Mutex<Option<Key>>>,
    asked: Arc<Mutex<Vec<String>>>,
    stopped: Arc<Mutex<Vec<String>>>,
}

fn known() -> Known {
    Known { flagged: 0, asked: 60, days: None }
}

fn key() -> Key {
    Key::new(Whose::VirusTotal, &"0".repeat(64)).unwrap()
}

impl Tools for Fake {
    fn choose(&self) -> Option<PathBuf> {
        Some("chosen.exe".into())
    }

    fn target(&self, path: &Path) -> Option<PathBuf> {
        (path == Path::new("a.lnk")).then(|| "a.exe".into())
    }

    fn read(&self, path: &Path, stop: &dyn Fn() -> bool) -> Result<Seen, ReadError> {
        if path == Path::new("slow.exe") {
            while !stop() {
                std::thread::sleep(Duration::from_millis(1));
            }
            self.stopped.lock().unwrap().push("read".into());
            return Err(ReadError::Stopped);
        }
        if path == Path::new("missing.exe") {
            return Err(ReadError::Missing);
        }
        Ok(Seen { sha256: path.display().to_string(), size: 1, head: Vec::new() })
    }

    fn signed(&self, _: &Path) -> Signed {
        Signed { signature: Signature::None, origin: None }
    }

    fn scan(&self, _: &Path, _: &dyn Fn() -> bool) -> Defender {
        Defender::Clean
    }

    fn ask(&self, sha256: &str, _: &Key) -> Result<Option<Known>, Trouble> {
        self.asked.lock().unwrap().push(sha256.into());
        match sha256 {
            "new.exe" => Ok(None),
            "offline.exe" => Err(Trouble::Offline),
            _ => Ok(Some(known())),
        }
    }

    fn show(&self, _: &Path) {}

    fn browse(&self, _: &str) {}

    fn load_key(&self) -> Option<Key> {
        self.key.lock().unwrap().clone()
    }

    fn save_key(&self, key: Option<&Key>) -> std::io::Result<()> {
        *self.key.lock().unwrap() = key.cloned();
        Ok(())
    }
}

type Got = Receiver<FileMessage>;

fn running(fake: &Fake) -> (std::sync::mpsc::Sender<FileOrder>, Got) {
    let (say, got) = channel();
    let say = Mutex::new(say);
    let fake = fake.clone();
    let orders = start(
        move || fake,
        Arc::new(move |message| {
            if let Message::Files(message) = message {
                let _ = say.lock().unwrap().send(message);
            }
        }),
    );
    (orders, got)
}

/// The parts of one file until there are `count`.
fn parts(got: &Got, wanted: u64, count: usize) -> Vec<Part> {
    let mut parts = Vec::new();
    let end = Instant::now() + Duration::from_secs(10);
    while parts.len() < count {
        let left = end.saturating_duration_since(Instant::now());
        if let FileMessage::Part { number, part } = got.recv_timeout(left).expect("it answers")
            && number == wanted
        {
            parts.push(part);
        }
    }
    parts
}

fn check(number: u64, path: &str) -> FileOrder {
    FileOrder::Check { number, path: path.into() }
}

fn asked(parts: &[Part]) -> Option<Asked> {
    parts.iter().find_map(|part| if let Part::Asked(asked) = part { Some(*asked) } else { None })
}

#[test]
fn without_a_key_nothing_goes_out() {
    let fake = Fake::default();
    let (orders, got) = running(&fake);
    orders.send(check(1, "a.exe")).unwrap();
    assert_eq!(asked(&parts(&got, 1, 4)), Some(Asked::NoKey));
    assert!(fake.asked.lock().unwrap().is_empty());
}

#[test]
fn with_a_key_it_asks_for_the_fingerprint() {
    let fake = Fake::default();
    let (orders, got) = running(&fake);
    orders.send(FileOrder::SaveKey(key())).unwrap();
    let told = [(1, "a.exe", Asked::Known(known())), (2, "new.exe", Asked::Unknown)];
    for (number, name, answer) in told {
        orders.send(check(number, name)).unwrap();
        assert_eq!(asked(&parts(&got, number, 4)), Some(answer));
    }
    orders.send(check(3, "offline.exe")).unwrap();
    assert_eq!(asked(&parts(&got, 3, 4)), Some(Asked::Trouble(Trouble::Offline)));
    orders.send(FileOrder::Ask { number: 3, sha256: "again".into() }).unwrap();
    assert_eq!(asked(&parts(&got, 3, 1)), Some(Asked::Known(known())));
    assert_eq!(*fake.asked.lock().unwrap(), ["a.exe", "new.exe", "offline.exe", "again"]);
    // and it stops as soon as it is taken away
    orders.send(FileOrder::ForgetKey).unwrap();
    orders.send(check(4, "a.exe")).unwrap();
    assert_eq!(asked(&parts(&got, 4, 4)), Some(Asked::NoKey));
}

#[test]
fn it_says_whether_there_is_a_key() {
    let fake = Fake::default();
    let (orders, got) = running(&fake);
    let mut told = Vec::new();
    for order in [FileOrder::LookForKey, FileOrder::SaveKey(key()), FileOrder::ForgetKey] {
        orders.send(order).unwrap();
        match got.recv_timeout(Duration::from_secs(10)).unwrap() {
            FileMessage::KeyIs(is) => told.push(is),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(told, [Ok(false), Ok(true), Ok(false)]);
}

#[test]
fn a_new_file_stops_the_old_one() {
    let fake = Fake::default();
    let (orders, got) = running(&fake);
    orders.send(check(1, "slow.exe")).unwrap();
    orders.send(check(2, "a.exe")).unwrap();
    parts(&got, 2, 4);
    let end = Instant::now() + Duration::from_secs(10);
    while fake.stopped.lock().unwrap().is_empty() {
        assert!(Instant::now() < end, "it goes on reading");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn what_cannot_be_read_is_not_asked() {
    let fake = Fake::default();
    let (orders, got) = running(&fake);
    orders.send(FileOrder::SaveKey(key())).unwrap();
    orders.send(check(1, "missing.exe")).unwrap();
    assert!(parts(&got, 1, 3).contains(&Part::Seen(Err(ReadError::Missing))));
    assert!(fake.asked.lock().unwrap().is_empty());
}

#[test]
fn a_shortcut_is_followed() {
    let fake = Fake::default();
    let (orders, got) = running(&fake);
    orders.send(check(1, "a.lnk")).unwrap();
    let parts = parts(&got, 1, 5);
    assert_eq!(parts[0], Part::Really("a.exe".into()));
    assert!(parts.iter().any(|p| matches!(p, Part::Seen(Ok(seen)) if seen.sha256 == "a.exe")));
}

#[test]
fn a_file_can_be_chosen() {
    let (orders, got) = running(&Fake::default());
    orders.send(FileOrder::Choose).unwrap();
    let chosen = got.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(chosen, FileMessage::Picked(Some(path)) if path == Path::new("chosen.exe")));
}
