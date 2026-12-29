//! The rules of installing and updating that touch nothing of Windows. The same cases as `tests/Update.Tests.ps1`.

use std::io::{Cursor, Write};
use std::path::Path;

use optieleven_core::fake::FakeSystem;
use optieleven_core::files::answer::Signature;
use optieleven_core::install::folders::{PROGRAMS, is_accepted, stage};
use optieleven_core::install::place::{self, Links};
use optieleven_core::install::release::{Release, hash_of, tag_of};
use optieleven_core::install::update::{
    Source, download, go_in, install, newer, prepare, skipped, waiting,
};
use optieleven_core::install::{Checks, Paths, Version, installed_app, task, unpack};
use optieleven_core::programs::run::target;
use optieleven_core::real::RealSystem;
use optieleven_core::system::{Error, Kind, Result, System};

#[test]
fn reads_versions_and_nothing_else() {
    let read = |text| Version::parse(text).map(|version| version.to_string());
    assert_eq!(read("v3.0.1"), Some("3.0.1".into()));
    assert_eq!(read("2.3"), Some("2.3.0".into()));
    assert_eq!(read("v3.0.0.4"), Some("3.0.0.4".into()));
    for text in [
        "",
        "v",
        "3",
        "V3.0.1",
        "v3.0.1-beta",
        "v3..1",
        "v3.0.1.2.3",
        "v3.0.1 ",
        "../3.0",
        "v123456.0",
    ] {
        assert_eq!(read(text), None, "{text:?}");
    }
}

#[test]
fn compares_numbers_and_not_texts() {
    let version = |text| Version::parse(text).unwrap();
    assert!(version("v3.0.10") > version("v3.0.9"));
    assert!(version("v3.0") == version("3.0.0"));
    assert!(version("v2.10.0") < version("v3.0.0"));
}

#[test]
fn the_version_of_a_folder_is_in_its_file() {
    let folder = tempfile::tempdir().unwrap();
    assert_eq!(Version::at(folder.path()), None);
    std::fs::write(folder.path().join("version.txt"), "v3.0.1\r\n").unwrap();
    assert_eq!(Version::at(folder.path()), Version::parse("3.0.1"));
}

#[test]
fn only_the_page_of_our_releases_names_a_version() {
    let tag = |place: &str| tag_of(place);
    let ours = "https://github.com/bila4l4/OptiEleven/releases/tag/";
    assert_eq!(tag(&format!("{ours}v3.0.1")), Some("v3.0.1".into()));
    for place in [
        "",
        "https://github.com/bila4l4/OptiEleven/releases",
        "https://github.com/other/OptiEleven/releases/tag/v3.0.1",
        "http://github.com/bila4l4/OptiEleven/releases/tag/v3.0.1",
        "https://github.com/bila4l4/OptiEleven/releases/tag/v3.0.1/..",
        "https://github.com/bila4l4/OptiEleven/releases/tag/v3.0.1?a=b",
        "https://github.com/bila4l4/OptiEleven/releases/tag/beta",
    ] {
        assert_eq!(tag(place), None, "{place}");
    }
}

#[test]
fn a_release_is_in_our_page_with_its_own_name() {
    let release = Release::of("v3.0.1").unwrap();
    let base = "https://github.com/bila4l4/OptiEleven/releases/download/v3.0.1";
    assert_eq!(release.zip, format!("{base}/OptiEleven.zip"));
    assert_eq!(release.setup, format!("{base}/OptiEleven-Setup.exe"));
    assert_eq!(release.sums, format!("{base}/SHA256SUMS.txt"));
    assert!(Release::of("v3.0.1/../../evil").is_none());
}

#[test]
fn takes_the_hash_of_one_file_and_only_if_there_is_one() {
    let (a, b) = ("a".repeat(64), "B".repeat(64));
    let sums = format!("{a}  OptiEleven.zip\r\n{b} *OptiEleven-Setup.exe\n");
    assert_eq!(hash_of(&sums, "OptiEleven.zip"), Some(a.clone()));
    assert_eq!(hash_of(&sums, "OptiEleven-Setup.exe"), Some(b.to_lowercase()));
    assert_eq!(hash_of(&sums, "Setup.exe"), None);
    assert_eq!(
        hash_of(&format!("{a}  OptiEleven.zip\n{b}  OptiEleven.zip"), "OptiEleven.zip"),
        None
    );
    // the same line twice says one thing
    assert_eq!(
        hash_of(&format!("{a}  OptiEleven.zip\n{a}  OptiEleven.zip"), "OptiEleven.zip"),
        Some(a.clone())
    );
    assert_eq!(hash_of(&format!("{}  OptiEleven.zip", &a[1..]), "OptiEleven.zip"), None);
    assert_eq!(hash_of("", "OptiEleven.zip"), None);
}

#[test]
fn the_folders_are_beside_the_app_as_in_2_9() {
    let paths = Paths::of(Path::new(r"C:\Program Files\OptiEleven\app\")).unwrap();
    assert_eq!(paths.next, Path::new(r"C:\Program Files\OptiEleven\app.next"));
    assert_eq!(paths.previous, Path::new(r"C:\Program Files\OptiEleven\app.prev"));
    assert_eq!(paths.failed, Path::new(r"C:\Program Files\OptiEleven\app.failed"));
    assert_eq!(paths.trial(), Path::new(r"C:\Program Files\OptiEleven\app\.update-trial"));
    assert_eq!(paths.skip(), Path::new(r"C:\Program Files\OptiEleven\app\.update-skip"));
    assert!(Paths::of(Path::new(r"C:\")).is_none());
}

/// 2026-12-29T12:00:00Z
const NOON: u64 = 1_798_545_600;

#[test]
fn looks_for_a_version_once_a_day() {
    let day = 24 * 3600;
    let last = |text: &str| Checks { enabled: true, last: text.into() };
    assert!(last("").is_due(NOON), "never looked");
    assert!(last("nonsense").is_due(NOON));
    assert!(!last("2026-12-29T11:00:00.0000000Z").is_due(NOON), "as 2.9 writes it");
    assert!(last("2026-12-28T11:59:00Z").is_due(NOON));
    assert!(last("2026-12-30T11:00:00Z").is_due(NOON), "the clock went back");
    let mut checks = last("");
    checks.done(NOON);
    assert!(!checks.is_due(NOON + day - 60) && checks.is_due(NOON + day));
    checks.failed(NOON);
    assert!(!checks.is_due(NOON + 3500) && checks.is_due(NOON + 3700), "in an hour, not in a day");
}

#[test]
fn keeps_what_the_person_chose_in_2_9() {
    let folder = tempfile::tempdir().unwrap();
    assert!(Checks::load(folder.path()).enabled, "by itself, if nobody said otherwise");
    let file = folder.path().join("update.json");
    std::fs::write(
        &file,
        "\u{feff}{ \"Enabled\": false, \"LastCheck\": \"2026-12-29T11:00:00.0000000Z\" }",
    )
    .unwrap();
    let checks = Checks::load(folder.path());
    assert!(!checks.enabled && !checks.is_due(NOON));
    // a damaged one may have said no
    std::fs::write(&file, "{ \"Enab").unwrap();
    assert!(!Checks::load(folder.path()).enabled);
    let checks = Checks { enabled: true, last: String::new() };
    checks.save(folder.path()).unwrap();
    assert_eq!(Checks::load(folder.path()), checks);
}

/// A zip in memory with those files.
fn zip_of(files: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let packed = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        zip.start_file(*name, packed).unwrap();
        zip.write_all(bytes).unwrap();
    }
    let mut zip = zip.finish().unwrap();
    zip.set_position(0);
    zip
}

#[test]
fn unpacks_a_release_without_its_first_folder() {
    let to = tempfile::tempdir().unwrap();
    let zip = zip_of(&[
        ("OptiEleven/", b""),
        ("OptiEleven/version.txt", b"v3.0.1"),
        ("OptiEleven/en-us/a.mui", b"words"),
        // as Windows PowerShell can write it
        (r"OptiEleven\es\b.mui", b"palabras"),
    ]);
    unpack(zip, to.path()).unwrap();
    let read = |name: &str| std::fs::read_to_string(to.path().join(name)).unwrap();
    assert_eq!(read("version.txt"), "v3.0.1");
    assert_eq!((read(r"en-us\a.mui"), read(r"es\b.mui")), ("words".into(), "palabras".into()));
}

#[test]
fn nothing_of_a_zip_goes_outside() {
    for name in [
        "outside.txt",
        "OptiEleven/../outside.txt",
        "OptiEleven//outside.txt",
        "OptiEleven/a/../../outside.txt",
        r"OptiEleven\..\outside.txt",
        "OptiEleven/C:/outside.txt",
        "OptiEleven/a.exe:hidden",
        "OptiEleven/a. ",
        "/OptiEleven/a",
        "Other/a",
    ] {
        let to = tempfile::tempdir().unwrap();
        let inside = to.path().join("in");
        std::fs::create_dir(&inside).unwrap();
        assert!(unpack(zip_of(&[(name, b"x")]), &inside).is_err(), "{name}");
        assert!(!to.path().join("outside.txt").exists(), "{name}");
    }
    let to = tempfile::tempdir().unwrap();
    assert!(unpack(Cursor::new(b"not a zip".to_vec()), to.path()).is_err());
}

#[test]
fn a_signed_copy_only_takes_its_own_signer() {
    let by = |who: &str| Signature::Valid(who.into());
    let (ours, other) = (by("OptiEleven"), by("Other"));
    let all = |one: &Signature| vec![one.clone(); 4];
    assert!(is_accepted(Some(&ours), &all(&ours)));
    assert!(!is_accepted(Some(&ours), &all(&other)));
    assert!(!is_accepted(Some(&ours), &all(&Signature::None)));
    // the first signed one comes to a copy that is not
    assert!(is_accepted(Some(&Signature::None), &all(&ours)));
    assert!(is_accepted(Some(&Signature::None), &all(&Signature::None)));
    assert!(is_accepted(None, &all(&ours)), "a new PC");
    // one program that is not like the others
    assert!(!is_accepted(None, &[ours.clone(), ours.clone(), Signature::None, ours.clone()]));
    assert!(!is_accepted(None, &[ours.clone(), other]));
    assert!(!is_accepted(None, &all(&Signature::Changed)));
    assert!(!is_accepted(None, &[]));
}

fn sha256(bytes: &[u8]) -> String {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    optieleven_core::files::read::fingerprint(file.path(), &|| false).unwrap().sha256
}

/// Releases in memory.
struct Shelf {
    newest: &'static str,
    zip: Vec<u8>,
    sums: String,
}

impl Source for Shelf {
    fn latest(&self) -> Result<String> {
        Ok(format!("https://github.com/bila4l4/OptiEleven/releases/tag/{}", self.newest))
    }

    fn read(&self, url: &str, got: &mut dyn FnMut(Option<u64>, &[u8]) -> bool) -> Result<()> {
        let bytes = if url.ends_with(".txt") { self.sums.as_bytes() } else { &self.zip };
        for part in bytes.chunks(100) {
            if !got(Some(bytes.len() as u64), part) {
                return Err(Error::new("stopped"));
            }
        }
        Ok(())
    }
}

#[test]
fn a_download_has_to_have_the_hash_of_the_release() {
    let zip = b"a zip".repeat(100);
    let right = "d2b5a4a1c5d3a4ed9f4c5c2a3d0f7c6a".repeat(2);
    let release = Release::of("v3.0.1").unwrap();
    let mut said = Vec::new();
    let mut get = |sums: String| {
        let shelf = Shelf { newest: "v3.0.1", zip: zip.clone(), sums };
        let mut to = Cursor::new(Vec::new());
        let done = download(&shelf, &release.sums, &release.zip, &mut to, &mut |percent| {
            said.push(percent)
        });
        done.map(|()| to.into_inner())
    };
    assert!(get(format!("{right}  OptiEleven.zip")).is_err(), "another file");
    assert!(get(String::new()).is_err(), "it does not say");
    let hash = sha256(&zip);
    assert_eq!(get(format!("{hash}  OptiEleven.zip")).unwrap(), zip);
    assert!(said.ends_with(&[60, 80, 100]), "{said:?}");
}

#[test]
fn only_a_newer_version_that_did_not_fail_here_is_news() {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::of(&home.path().join("app")).unwrap();
    std::fs::create_dir(&paths.app).unwrap();
    std::fs::write(paths.app.join("version.txt"), "v3.0.1").unwrap();
    let news = |newest| {
        let shelf = Shelf { newest, zip: Vec::new(), sums: String::new() };
        newer(&shelf, &paths).unwrap().map(|release| release.version.to_string())
    };
    assert_eq!(news("v3.0.1"), None);
    assert_eq!(news("v3.0.0"), None, "it never goes down");
    assert_eq!(news("v3.0.2"), Some("3.0.2".into()));
    // as 2.9 writes it
    std::fs::write(paths.skip(), "{\"Version\":\"v3.0.2\",\"Noticed\":true}").unwrap();
    assert_eq!(news("v3.0.2"), None);
    assert_eq!(news("v3.0.3"), Some("3.0.3".into()));
}

#[test]
fn the_task_is_the_one_of_2_9() {
    let app = Path::new(r"C:\Program Files\OptiEleven\app");
    let person = "S-1-5-21-1-2-3-1001";
    let xml = task::xml(person, app);
    assert_eq!(task::path(person), r"\OptiEleven\Panel S-1-5-21-1-2-3-1001");
    assert!(xml.contains("<Arguments>-FromTask $(Arg0)</Arguments>"));
    assert!(xml.contains(&format!("<UserId>{person}</UserId>")));
    assert!(task::is_right(&xml, app));
    assert!(!task::is_right(&xml, Path::new(r"C:\Other\app")));
    assert!(!task::is_right(&xml.replace("-FromTask", "--swap"), app));
    assert!(!task::is_right(&xml.replace("HighestAvailable", "LeastPrivilege"), app));
    assert!(!task::is_right("", app));
}

#[test]
fn whoever_wants_to_be_asked_is_asked() {
    let mut sys = FakeSystem::default();
    assert!(!task::asks(&sys, "S-1") && !task::windows_always_asks(&sys));
    task::set_asks(&mut sys, "S-1", true).unwrap();
    assert!(task::asks(&sys, "S-1") && !task::asks(&sys, "S-2"));
    task::set_asks(&mut sys, "S-1", false).unwrap();
    assert!(!task::asks(&sys, "S-1"));
    let policy = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System";
    sys.set_reg(policy, "ConsentPromptBehaviorAdmin", &2.into(), Kind::DWord).unwrap();
    assert!(task::windows_always_asks(&sys));
}

#[test]
fn settings_apps_gets_its_entry_and_keeps_the_day() {
    let app = tempfile::tempdir().unwrap();
    let mut sys = FakeSystem::default();
    let entry = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven";
    place::register(&mut sys, app.path()).unwrap();
    assert!(!sys.reg(entry, "DisplayName").unwrap().exists, "it is not a version");
    std::fs::write(app.path().join("version.txt"), "v3.0.1").unwrap();
    sys.set_reg(entry, "InstallDate", &"20260301".into(), Kind::String).unwrap();
    sys.set_reg(entry, "DisplayVersion", &"2.9.0".into(), Kind::String).unwrap();
    place::register(&mut sys, app.path()).unwrap();
    let is = |name: &str| sys.reg(entry, name).unwrap().value;
    assert_eq!((is("DisplayVersion"), is("InstallDate")), ("3.0.1".into(), "20260301".into()));
    let program = app.path().join("OptiEleven.exe").to_string_lossy().into_owned();
    assert_eq!(is("UninstallString"), format!("\"{program}\" -Uninstall"));
    assert_eq!(is("QuietUninstallString"), format!("\"{program}\" -Uninstall -Quiet"));
    let run = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\OptiEleven.exe";
    assert_eq!(sys.reg(run, "").unwrap().value, program);
}

// ---------- from here on they move folders: only on a machine of GitHub

fn only_on_a_runner() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"), "moves folders");
}

/// A release that is only its names.
fn release(version: &str, more: &[(&str, &str)]) -> Cursor<Vec<u8>> {
    let mut files: Vec<(String, String)> = PROGRAMS.map(|p| (p.into(), version.into())).into();
    files.push(("version.txt".into(), version.into()));
    files.extend(more.iter().map(|(name, text)| (name.to_string(), text.to_string())));
    let names: Vec<_> = files.iter().map(|(name, _)| name.replace('/', "\\")).collect();
    files.push(("files.txt".into(), format!("{}\r\nfiles.txt\r\n", names.join("\r\n"))));
    let files: Vec<_> = files.iter().map(|(n, t)| (format!("OptiEleven/{n}"), t)).collect();
    let files: Vec<_> = files.iter().map(|(n, t)| (n.as_str(), t.as_bytes())).collect();
    zip_of(&files)
}

fn made_up() -> (tempfile::TempDir, Paths) {
    // with its long name: a shortcut gives back that one, and the machines of GitHub have the short one
    let temp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let temp = temp.to_string_lossy().trim_start_matches(r"\\?\").to_owned();
    let home = tempfile::tempdir_in(temp).unwrap();
    let paths = Paths::of(&home.path().join("app")).unwrap();
    (home, paths)
}

fn text(path: std::path::PathBuf) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[test]
#[ignore = "moves folders: only on a machine of GitHub"]
fn installs_updates_and_keeps_the_files_of_the_person() {
    only_on_a_runner();
    let (_home, paths) = made_up();
    install(release("v3.0.0", &[("es/old.mui", "old")]), &paths).unwrap();
    assert_eq!(Version::at(&paths.app), Version::parse("3.0.0"));
    std::fs::write(paths.app.join("notes.txt"), "mine").unwrap();
    std::fs::create_dir(paths.app.join("mine")).unwrap();
    std::fs::write(paths.app.join(r"mine\a.txt"), "mine too").unwrap();
    install(release("v3.0.1", &[]), &paths).unwrap();
    assert_eq!(text(paths.app.join("OptiEleven.exe")), "v3.0.1");
    assert_eq!(text(paths.app.join("notes.txt")), "mine");
    assert_eq!(text(paths.app.join(r"mine\a.txt")), "mine too");
    assert!(!paths.app.join(r"es\old.mui").exists(), "what the new one does not have goes");
    assert!(!paths.next.exists() && !paths.previous.exists());
    // never down
    assert!(install(release("v3.0.0", &[]), &paths).is_err());
    assert_eq!(Version::at(&paths.app), Version::parse("3.0.1"));
    assert!(!paths.next.exists());
}

#[test]
#[ignore = "moves folders: only on a machine of GitHub"]
fn a_release_that_is_not_whole_changes_nothing() {
    only_on_a_runner();
    let (home, paths) = made_up();
    install(release("v3.0.0", &[]), &paths).unwrap();
    let missing = zip_of(&[
        ("OptiEleven/version.txt", b"v3.0.1"),
        ("OptiEleven/files.txt", b"version.txt\r\nfiles.txt"),
    ]);
    assert!(install(missing, &paths).is_err());
    let other =
        stage(release("v3.0.2", &[]), &paths, Version::parse("3.0.1"), None, false, &|_| true);
    assert!(other.is_err(), "not the one that was asked for");
    assert_eq!(text(paths.app.join("OptiEleven.exe")), "v3.0.0");
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 1, "nothing is left");
}

#[test]
#[ignore = "moves folders: only on a machine of GitHub"]
fn with_a_file_in_use_all_stays_as_it_was() {
    use std::os::windows::fs::OpenOptionsExt;
    only_on_a_runner();
    let (_home, paths) = made_up();
    install(release("v3.0.0", &[]), &paths).unwrap();
    let file = paths.app.join("OptiEleven.exe");
    let used = std::fs::File::options().read(true).share_mode(1).open(&file).unwrap();
    assert!(install(release("v3.0.1", &[]), &paths).is_err());
    drop(used);
    assert_eq!(text(file), "v3.0.0");
    // and another day it goes in
    install(release("v3.0.1", &[]), &paths).unwrap();
    assert_eq!(Version::at(&paths.app), Version::parse("3.0.1"));
}

#[test]
#[ignore = "moves folders: only on a machine of GitHub"]
fn a_folder_of_somebody_else_is_not_touched() {
    only_on_a_runner();
    let (_home, paths) = made_up();
    install(release("v3.0.0", &[]), &paths).unwrap();
    std::fs::create_dir(&paths.previous).unwrap();
    std::fs::write(paths.previous.join("photo.jpg"), "photo").unwrap();
    assert!(install(release("v3.0.1", &[]), &paths).is_err());
    assert_eq!(text(paths.previous.join("photo.jpg")), "photo");
    assert_eq!(text(paths.app.join("OptiEleven.exe")), "v3.0.0");
}

#[test]
#[ignore = "moves folders: only on a machine of GitHub"]
fn a_new_version_that_does_not_open_is_not_tried_again() {
    only_on_a_runner();
    let (_home, paths) = made_up();
    install(release("v3.0.0", &[]), &paths).unwrap();
    let zip = release("v3.0.1", &[]).into_inner();
    let hash = sha256(&zip);
    let shelf = Shelf { newest: "v3.0.1", zip, sums: format!("{hash}  OptiEleven.zip") };
    let try_it = |opens: bool| {
        let tries = |folder: &Path| {
            assert!(folder.join("OptiEleven.exe").is_file());
            assert_eq!(waiting(&paths), None, "it does not wait until it was tried");
            opens
        };
        prepare(&shelf, &paths, &tries, &mut |_| {})
    };
    assert!(try_it(false).is_err());
    assert!(!paths.next.exists());
    assert_eq!(skipped(&paths), Version::parse("3.0.1"));
    assert_eq!(try_it(true).unwrap(), None, "not again");
    std::fs::remove_file(paths.skip()).unwrap();
    assert_eq!(try_it(true).unwrap(), Version::parse("3.0.1"));
    assert_eq!(waiting(&paths), Version::parse("3.0.1"));
    assert!(go_in(&paths, false));
    assert_eq!(text(paths.app.join("OptiEleven.exe")), "v3.0.1");
    assert!(!paths.previous.exists());
}

#[test]
#[ignore = "makes shortcuts: only on a machine of GitHub"]
fn the_shortcut_is_put_once_and_follows_the_app() {
    only_on_a_runner();
    let (home, paths) = made_up();
    install(release("v3.0.0", &[]), &paths).unwrap();
    let folder = |name: &str| home.path().join(name);
    let links =
        Links { programs: folder("menu"), others: vec![folder("desk")], data: folder("data") };
    links.put(&paths.app).unwrap();
    let link = folder("menu").join("OptiEleven.lnk");
    assert_eq!(target(&link), Some(paths.app.join("OptiEleven.exe")));
    std::fs::create_dir(folder("menu").join("Games")).unwrap();
    let moved = folder("menu").join(r"Games\OptiEleven.lnk");
    std::fs::rename(&link, &moved).unwrap();
    links.put(&paths.app).unwrap();
    assert!(!link.exists(), "the person moved it");
    let other = Paths::of(&folder("other").join("app")).unwrap();
    install(release("v3.0.0", &[]), &other).unwrap();
    links.move_to(&paths.app, &other.app);
    assert_eq!(target(&moved), Some(other.app.join("OptiEleven.exe")));
    std::fs::remove_file(&moved).unwrap();
    links.put(&other.app).unwrap();
    assert!(!link.exists(), "the person deleted it");
}

#[test]
#[ignore = "makes shortcuts: only on a machine of GitHub"]
fn the_icon_opens_with_windows_until_the_person_says_no() {
    only_on_a_runner();
    let (home, paths) = made_up();
    install(release("v3.0.0", &[]), &paths).unwrap();
    let folder = |name: &str| home.path().join(name);
    let links = Links { programs: folder("menu"), others: Vec::new(), data: folder("data") };
    let startup = folder("startup");
    std::fs::create_dir(&startup).unwrap();
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    links.start_once(&mut sys, &startup, &paths.app).unwrap();
    let link = startup.join("OptiEleven Boost.lnk");
    assert_eq!(target(&link), Some(paths.app.join("OptiEleven-Tray.exe")));
    std::fs::remove_file(&link).unwrap();
    links.start_once(&mut sys, &startup, &paths.app).unwrap();
    assert!(!link.exists(), "the person turned it off");
}

#[test]
#[ignore = "makes a task: only on a machine of GitHub"]
fn only_an_installed_copy_has_the_task() {
    only_on_a_runner();
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    let person = optieleven_core::pipe::this_account().unwrap();
    let app = installed_app().unwrap();
    let (_home, paths) = made_up();
    assert!(!task::sync(&mut sys, &paths.app, &person, true).unwrap());
    assert!(!task::run(&paths.app, &person, "x"));
    let there = |sys: &RealSystem| sys.task_xml(&task::path(&person)).unwrap();
    assert!(task::sync(&mut sys, &app, &person, true).unwrap());
    assert!(task::is_right(&there(&sys).unwrap(), &app));
    assert!(task::sync(&mut sys, &app, &person, true).unwrap(), "twice is the same");
    assert!(!task::sync(&mut sys, &app, &person, false).unwrap(), "the password of another");
    assert_eq!(there(&sys), None);
    task::set_asks(&mut sys, &person, true).unwrap();
    assert!(!task::sync(&mut sys, &app, &person, true).unwrap());
    task::set_asks(&mut sys, &person, false).unwrap();
}
