//! What moves and deletes files, and changes programs of Windows. Only on GitHub runners: a mistake here would be paid by
//! the folders of who runs it. The files are in made-up folders also there.

use std::path::{Path, PathBuf};
use std::process::Command;

use optieleven_core::clean::Side;
use optieleven_core::programs::copies::{self, Remover, is_copy};
use optieleven_core::programs::installed::{Root, all, is_there};
use optieleven_core::programs::left::{Kind, Left, Sure, What};
use optieleven_core::programs::limits::Limits;
use optieleven_core::programs::run::How;
use optieleven_core::programs::winget::{self, Outcome};
use optieleven_core::programs::{Programs, RealPrograms};
use optieleven_core::real::{RealSystem, service_key};
use optieleven_core::system::{Kind as RegKind, System};
use serde_json::json;

/// `--include-ignored` typed on a normal PC must not change it.
fn only_on_a_runner() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"), "changes Windows");
}

struct Made {
    _all: tempfile::TempDir,
    place: PathBuf,
    /// Its Windows and its person are made up too: nothing real is near.
    limits: Limits,
}

impl Made {
    fn new() -> Self {
        only_on_a_runner();
        let all = tempfile::tempdir().unwrap();
        let place = std::fs::canonicalize(all.path()).unwrap();
        let place = PathBuf::from(place.to_string_lossy().trim_start_matches(r"\\?\"));
        let (home, windows) = (place.join(r"Users\Ana"), place.join("Windows"));
        for folder in [home.join("Documents"), home.join(r"AppData\Notas\data"), windows.clone()] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::write(home.join(r"Documents\mine.txt"), "mine").unwrap();
        std::fs::write(home.join(r"AppData\Notas\data\a.txt"), "hello").unwrap();
        let stay = vec![home.clone(), home.join("Documents"), home.join("AppData")];
        Self {
            limits: Limits { whole: vec![windows.clone()], windows, home, stay },
            _all: all,
            place,
        }
    }

    fn remover<'a>(&'a self, root: &'a Path) -> Remover<'a> {
        Remover { limits: &self.limits, side: Side::Person, root }
    }

    fn app(&self) -> PathBuf {
        self.limits.home.join(r"AppData\Notas")
    }
}

fn left(kind: Kind, path: impl AsRef<Path>) -> Left {
    let path = path.as_ref().to_string_lossy().into_owned();
    Left { kind, path, name: None, sure: Sure::Its, what: What::Folder, bytes: 5 }
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn what_goes_can_be_put_back_as_it_was() {
    let made = Made::new();
    let root = made.place.join("copies");
    let remover = made.remover(&root);
    let app = made.app();
    let mut steps = Vec::new();
    let taken = remover.take("Notas", &[left(Kind::Folder, &app)], &[], &mut |n| steps.push(n));
    assert_eq!((taken.gone, taken.stay, steps), (vec![0], vec![], vec![0]));
    assert!(!app.exists());

    let copies = copies::all(&root);
    let id = taken.copy.unwrap();
    assert!(is_copy(&id));
    assert_eq!((copies.len(), copies[0].id.as_str(), copies[0].things), (1, id.as_str(), 1));
    assert_eq!((copies[0].program.as_str(), copies[0].bytes), ("Notas", 5));

    let back = remover.put_back(&id).unwrap();
    assert!(back.stay.is_empty() && !back.reboot, "{:?}", back.stay);
    assert_eq!(std::fs::read(app.join(r"data\a.txt")).unwrap(), b"hello");
    assert!(copies::all(&root).is_empty());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn nothing_is_written_over_when_it_is_put_back() {
    let made = Made::new();
    let root = made.place.join("copies");
    let remover = made.remover(&root);
    let file = made.app().join("notes.txt");
    std::fs::write(&file, "old").unwrap();
    let id = remover.take("Notas", &[left(Kind::File, &file)], &[], &mut |_| {}).copy.unwrap();
    std::fs::write(&file, "new").unwrap();
    assert_eq!(remover.put_back(&id).unwrap().stay.len(), 1);
    assert_eq!(std::fs::read(&file).unwrap(), b"new");
    // and the copy stays, until it is deleted for good
    assert_eq!(copies::all(&root).len(), 1);
    remover.forget(&id).unwrap();
    assert!(copies::all(&root).is_empty());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn what_is_protected_open_or_of_the_other_side_stays() {
    use std::os::windows::fs::OpenOptionsExt;
    let made = Made::new();
    let root = made.place.join("copies");
    let remover = made.remover(&root);
    let documents = made.limits.home.join("Documents");
    let open = made.app().join(r"data\a.txt");
    let _open = std::fs::OpenOptions::new().read(true).share_mode(1).open(&open).unwrap();
    let all = [&documents, &made.limits.windows, &made.place.join("Other"), &made.app()];
    let all = all.map(|path| left(Kind::Folder, path));
    let taken = remover.take("Notas", &all, &[], &mut |_| {});
    assert!(taken.gone.is_empty() && taken.copy.is_none(), "{taken:?}");
    assert_eq!(taken.stay.len(), 4);
    assert!(documents.join("mine.txt").exists() && open.exists());
    assert!(copies::all(&root).is_empty());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_link_to_another_place_never_moves() {
    let made = Made::new();
    let root = made.place.join("copies");
    let remover = made.remover(&root);
    let documents = made.limits.home.join("Documents");
    std::fs::create_dir(documents.join("inside")).unwrap();
    let link = made.app().join("link");
    let order = Command::new("cmd").args(["/c", "mklink", "/J"]).args([&link, &documents]).output();
    assert!(order.unwrap().status.success());
    for path in [link.clone(), link.join("inside"), link.join("mine.txt")] {
        let taken = remover.take("Notas", &[left(Kind::Folder, &path)], &[], &mut |_| {});
        assert!(taken.gone.is_empty(), "{}", path.display());
    }
    assert!(documents.join("mine.txt").exists() && documents.join("inside").exists());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn keys_values_services_and_tasks_go_and_come_back() {
    const KEY: &str = r"HKLM:\SOFTWARE\OptiElevenTest\Notas";
    const RUN: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    only_on_a_runner();
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    sys.set_reg(KEY, "Color", &json!("blue"), RegKind::String).unwrap();
    sys.set_reg(RUN, "OptiElevenTest", &json!(r"C:\Notas\a.exe"), RegKind::String).unwrap();
    let make = |program: &str, arguments: &[&str]| {
        assert!(Command::new(program).args(arguments).status().unwrap().success(), "{program}");
    };
    make("sc.exe", &["create", "OptiElevenTest", "binPath=", r"C:\Notas\service.exe"]);
    let when = ["/sc", "once", "/st", "23:59", "/f"];
    make(
        "schtasks.exe",
        &[&["/create", "/tn", r"\OptiElevenTest\Notas", "/tr", r"C:\Notas\a.exe"], &when[..]]
            .concat(),
    );
    let tasks = sys.tasks_with_programs();
    let task = tasks.iter().find(|(path, _)| path == r"\OptiElevenTest\Notas").expect("it is new");
    assert_eq!(task.1, r"C:\Notas\a.exe");

    // with its long name: the runner gives a short one, and a short one is taken for a link
    let copies = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(copies.path()).unwrap();
    let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
    let programs = RealPrograms { side: Side::Windows, copies: root };
    let value = Left { name: Some("OptiElevenTest".into()), ..left(Kind::Value, RUN) };
    let all = [
        left(Kind::Key, KEY),
        value,
        left(Kind::Service, "OptiElevenTest"),
        left(Kind::Task, r"\OptiElevenTest\Notas"),
    ];
    let taken = programs.take("Notas", &all, &Default::default(), &mut |_| {});
    assert_eq!((taken.gone.len(), taken.stay), (4, vec![]));
    let is_there = |sys: &RealSystem| {
        [
            sys.reg(KEY, "Color").unwrap().exists,
            sys.reg(RUN, "OptiElevenTest").unwrap().exists,
            sys.has_key(&service_key("OptiElevenTest")),
            sys.task_xml(r"\OptiElevenTest\Notas").unwrap().is_some(),
        ]
    };
    assert_eq!(is_there(&sys), [false; 4]);

    let back = programs.put_back(&taken.copy.unwrap()).unwrap();
    assert!(back.reboot && back.stay.is_empty(), "{:?}", back.stay);
    assert_eq!(is_there(&sys), [true; 4]);
    assert_eq!(sys.reg(KEY, "Color").unwrap().value, json!("blue"));
    assert!(programs.copies().is_empty());
}

/// A real one, small: it is installed, taken away without its window, and nothing of it is left.
#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn installs_a_program_and_takes_it_away() {
    const ID: &str = "voidtools.Everything";
    only_on_a_runner();
    if matches!(winget::updates(), Err(winget::Why::Missing)) {
        // some runners do not have it
        return println!("this Windows has no winget");
    }
    assert!(matches!(winget::install(ID), Outcome::Done | Outcome::Already | Outcome::Reboot));
    assert!(winget::installed().unwrap().iter().any(|id| id == ID));
    assert_eq!(winget::install("OptiEleven.DoesNotExist"), Outcome::Failed(winget::Why::NotFound));

    let program = all().into_iter().find(|one| one.name.starts_with("Everything")).unwrap();
    assert_ne!(program.root, Root::Person);
    let copies = tempfile::tempdir().unwrap();
    let programs = RealPrograms { side: Side::Windows, copies: copies.path().into() };
    let facts = programs.facts(&program);
    assert!(programs.is_safe(&program, How::Alone));
    let ended = programs.uninstall(&program, How::Alone).unwrap();
    assert!(ended.gone && !is_there(program.root, &program.key));
    println!("left: {:#?}", programs.find(&program, &facts));
}
