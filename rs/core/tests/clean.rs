//! Cleaning, in a folder of the test. Nothing of this PC is deleted.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use optieleven_core::clean::places::Places;
use optieleven_core::clean::remove::Root;
use optieleven_core::clean::{Junk, Side, clean, measure};
use tempfile::TempDir;

struct Pc {
    root: TempDir,
    places: Places,
}

fn pc() -> Pc {
    let root = tempfile::tempdir().unwrap();
    let at = |name: &str| root.path().join(name);
    let places = Places {
        temp: at("temp"),
        local: at("local"),
        roaming: at("roaming"),
        windows: at("windows"),
        shared: at("shared"),
        programs: at("programs"),
        never: vec![at("person")],
        ..Places::default()
    };
    std::fs::create_dir(&places.temp).unwrap();
    Pc { root, places }
}

/// `days`: how old it is, by both of its dates.
fn file(path: &Path, bytes: usize, days: u64) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![7; bytes]).unwrap();
    age(path, days);
    path.into()
}

fn age(path: &Path, days: u64) {
    use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
    const FOLDERS_TOO: u32 = 0x0200_0000;
    let time = SystemTime::now() - Duration::from_hours(24 * days);
    let times = std::fs::FileTimes::new().set_modified(time).set_created(time);
    let mut open = std::fs::OpenOptions::new();
    open.write(true).custom_flags(FOLDERS_TOO).open(path).unwrap().set_times(times).unwrap();
}

fn link(from: &Path, to: &Path) {
    let done = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(from).arg(to).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

impl Pc {
    fn measure(&self, junk: Junk) -> Option<u64> {
        measure(junk, Side::Person, &self.places)
    }
    fn clean(&self, junk: Junk) -> u64 {
        clean(junk, Side::Person, &self.places, &mut |_| {}).unwrap()
    }
}

#[test]
fn what_is_old_goes_and_what_is_new_stays_whole() {
    let pc = pc();
    let temp = &pc.places.temp;
    let old = file(&temp.join("old.tmp"), 100, 3);
    let new = file(&temp.join("new.tmp"), 1000, 0);
    let inside = file(&temp.join(r"set\deep\a.bin"), 10, 3);
    for folder in [r"set\deep", "set"] {
        age(&temp.join(folder), 3);
    }
    // something of an installer that is running: one new file keeps the others
    let half = file(&temp.join(r"half\old.bin"), 5000, 3);
    file(&temp.join(r"half\new.bin"), 5000, 0);
    age(&temp.join("half"), 3);
    assert_eq!(pc.measure(Junk::Temp), Some(110));
    let mut said = Vec::new();
    let freed = clean(Junk::Temp, Side::Person, &pc.places, &mut |all| said.push(all)).unwrap();
    assert_eq!((freed, said.last(), said.is_sorted()), (110, Some(&110), true));
    assert!(!old.exists() && !inside.exists() && !temp.join("set").exists());
    assert!(new.exists() && half.exists() && temp.exists());
    assert_eq!(pc.measure(Junk::Temp), Some(0));
}

#[test]
fn a_link_is_never_followed() {
    let pc = pc();
    let mine = file(&pc.root.path().join(r"documents\mine.txt"), 100, 9);
    let documents = mine.parent().unwrap();
    link(&pc.places.temp.join("link"), documents);
    file(&pc.places.temp.join(r"folder\a.txt"), 5, 9);
    link(&pc.places.temp.join(r"folder\link"), documents);
    age(&pc.places.temp.join("folder"), 9);
    // the link was made now, so what has it is new: without looking at the age, it is not followed either
    for junk in [Junk::Temp, Junk::Shaders] {
        let mut places = pc.places.clone();
        places.local = pc.root.path().into();
        if junk == Junk::Shaders {
            std::fs::rename(&pc.places.temp, pc.root.path().join("D3DSCache")).unwrap();
        }
        assert!(measure(junk, Side::Person, &places).unwrap() <= 5);
        clean(junk, Side::Person, &places, &mut |_| {}).unwrap();
        assert!(mine.exists(), "{junk:?}");
    }
    assert!(!pc.root.path().join(r"D3DSCache\folder\a.txt").exists());
}

/// Someone changes the folder for a link between looking and deleting.
#[test]
fn a_link_that_appears_later_is_not_followed_either() {
    let pc = pc();
    let mine = file(&pc.root.path().join(r"documents\a.txt"), 100, 9);
    let found = file(&pc.places.temp.join(r"folder\a.txt"), 5, 9);
    let root = Root::open(&pc.places.temp, &[]).unwrap();
    std::fs::rename(found.parent().unwrap(), pc.root.path().join("away")).unwrap();
    link(found.parent().unwrap(), mine.parent().unwrap());
    assert!(found.exists(), "the name takes to the other file");
    assert!(!root.remove(&found) && mine.exists());
    // nor out of the folder by its name
    assert!(!root.remove(&pc.places.temp.join(r"..\documents\a.txt")) && mine.exists());
    assert!(!root.remove(&pc.places.temp));
}

#[test]
fn some_folders_are_never_cleaned() {
    let pc = pc();
    std::fs::create_dir_all(pc.root.path().join("person")).unwrap();
    let never = [pc.root.path().join("person")];
    assert!(Root::open(pc.root.path(), &never).is_none(), "it has the person inside");
    assert!(Root::open(&never[0], &never).is_none());
    assert!(Root::open(Path::new(r"C:\"), &[]).is_none(), "a whole drive");
    let link_to = pc.root.path().join("link");
    link(&link_to, &pc.places.temp);
    assert!(Root::open(&link_to, &[]).is_none());
    assert!(Root::open(&pc.places.temp, &never).is_some());
}

#[test]
fn what_is_being_used_stays() {
    let pc = pc();
    let used = file(&pc.places.temp.join("used.txt"), 5, 9);
    let only_read = file(&pc.places.temp.join("only-read.txt"), 7, 9);
    let mut about = std::fs::metadata(&only_read).unwrap().permissions();
    about.set_readonly(true);
    std::fs::set_permissions(&only_read, about).unwrap();
    // a program that runs keeps its folder
    let program = pc.places.temp.join(r"app\wait.exe");
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    std::fs::create_dir(program.parent().unwrap()).unwrap();
    std::fs::copy(windows.join(r"System32\PING.EXE"), &program).unwrap();
    let its = file(&pc.places.temp.join(r"app\its.txt"), 3, 9);
    age(&program, 9);
    age(program.parent().unwrap(), 9);
    let mut running = Command::new(&program)
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let open = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().read(true).share_mode(1).open(&used).unwrap()
    };
    let freed = pc.clean(Junk::Temp);
    running.kill().unwrap();
    running.wait().unwrap();
    drop(open);
    assert_eq!(freed, 7);
    assert!(used.exists() && its.exists() && program.exists() && !only_read.exists());
}

#[test]
fn an_open_browser_is_left_alone() {
    let mut pc = pc();
    let of = |pc: &Pc, name: &str, bytes| {
        file(&pc.places.local.join(name).join(r"User Data\Default\Cache\Cache_Data\f"), bytes, 0)
    };
    let (chrome, edge) = (of(&pc, r"Google\Chrome", 10), of(&pc, r"Microsoft\Edge", 20));
    let history = file(&pc.places.local.join(r"Google\Chrome\User Data\Default\History"), 9, 0);
    let firefox = pc.places.local.join(r"Mozilla\Firefox\Profiles\x.default\cache2\entries\f");
    file(&firefox, 40, 0);
    pc.places.open = [String::from("msedge.exe")].into();
    assert_eq!(pc.measure(Junk::Browsers), Some(50));
    assert_eq!(pc.clean(Junk::Browsers), 50);
    assert!(!chrome.exists() && !firefox.exists() && edge.exists() && history.exists());
}

#[test]
fn only_the_thumbnails_of_their_folder() {
    let pc = pc();
    let folder = pc.places.local.join(r"Microsoft\Windows\Explorer");
    let thumbs = file(&folder.join("thumbcache_96.db"), 10, 0);
    let other = file(&folder.join("ExplorerStartupLog.etl"), 10, 0);
    assert_eq!((pc.measure(Junk::Thumbnails), pc.clean(Junk::Thumbnails)), (Some(10), 10));
    assert!(!thumbs.exists() && other.exists());
}

#[test]
fn each_one_has_its_side() {
    let pc = pc();
    for junk in Junk::ALL {
        assert_eq!(Junk::of(&junk.id()), Some(junk));
        assert!(junk.is_of(Side::Person) || junk.is_of(Side::Windows));
        // the administrator program never goes to the folders of the person, nor the window to the ones of Windows
        for (side, other) in [(Side::Windows, &pc.places.local), (Side::Person, &pc.places.windows)]
        {
            assert!(!pc.places.of(junk, side).iter().any(|p| p.folder().starts_with(other)));
        }
    }
    assert_eq!(measure(Junk::WindowsTemp, Side::Person, &pc.places), Some(0));
    // what is not there is empty
    assert_eq!(measure(Junk::Logs, Side::Windows, &pc.places), Some(0));
}

/// It only looks.
#[test]
fn measures_this_pc() {
    let places = Places::of_this_pc().unwrap();
    assert!(places.never.iter().all(|folder| folder.is_dir()));
    assert!(places.open.iter().any(|name| name == "explorer.exe" || name == "svchost.exe"));
    assert!(measure(Junk::Temp, Side::Person, &places).is_some());
    assert!(measure(Junk::Bin, Side::Person, &places).is_some());
}
