//! What the administrator program does with each request, on a made-up Windows.

use optieleven_admin::work::Work;
use optieleven_core::catalog;
use optieleven_core::check::facts::From;
use optieleven_core::check::fixes::is_on;
use optieleven_core::check::rules::DefenderJob;
use optieleven_core::clean::Junk;
use optieleven_core::fake::{FakePrograms, FakeSystem};
use optieleven_core::fps::Drawn;
use optieleven_core::fps::live::{LIVE, Rate};
use optieleven_core::fps::record::Stage;
use optieleven_core::history::History;
use optieleven_core::link::{Event, Request};
use optieleven_core::network::Adapter;
use optieleven_core::network::dns::Dns;
use optieleven_core::programs::Change;
use optieleven_core::programs::installed::{self, Program, Root};
use optieleven_core::programs::left::{Kind as LeftKind, Left, Sure, What};
use optieleven_core::programs::run::How;
use optieleven_core::programs::winget::{Outcome, Why};
use optieleven_core::repair::{Ending, Going, Repair};
use optieleven_core::session::Rest;
use optieleven_core::special::special;
use optieleven_core::store::Store;
use optieleven_core::system::{Kind, System};

const SEEN: (&str, &str) =
    (r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt");

struct Pc {
    work: Work<FakeSystem>,
    folder: tempfile::TempDir,
}

impl Pc {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let work = Work {
            sys: FakeSystem::default(),
            store: Store::open(&folder.path().join("backup.json")).unwrap(),
            history: History::open(&folder.path().join("history.jsonl"), &[]),
            catalog: catalog::built_in().tweaks,
            other_account: false,
            programs: Box::new(FakePrograms::default()),
            left: None,
            names: folder.path().join("dns.json"),
            session: folder.path().join("boost.json"),
            stop: Default::default(),
            specials: special,
            today: || "2026-12-28".into(),
            waiting: None,
            without_point: false,
        };
        Self { work, folder }
    }
    fn ask(&mut self, request: Request) -> Vec<Event> {
        let mut said = Vec::new();
        self.work.answer(request, &mut |event| said.push(event));
        said
    }
    fn apply(&mut self, ids: &[&str]) -> Vec<Event> {
        self.ask(Request::Apply { ids: list(ids) })
    }
    fn undo(&mut self, ids: &[&str]) -> Vec<Event> {
        self.ask(Request::Undo { ids: list(ids) })
    }
    fn untouched(&self) -> bool {
        self.work.sys.reg.is_empty() && !self.folder.path().join("history.jsonl").exists()
    }
}

fn list(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn step(id: &str) -> Event {
    Event::Step { id: id.into() }
}

fn done(id: &str, state: bool) -> Event {
    Event::Done { id: id.into(), state: Some(state), error: None, reboot: false }
}

fn error_of(event: &Event) -> &str {
    let Event::Done { error: Some(error), .. } = event else { panic!("no error: {event:?}") };
    error
}

#[test]
fn applies_and_undoes() {
    let mut pc = Pc::new();
    assert_eq!(
        pc.apply(&["ui-ext"]),
        [Event::Point, step("ui-ext"), done("ui-ext", true), Event::End]
    );
    // the point is only for the first one of the day, and undoing does not need it
    assert_eq!(pc.undo(&["ui-ext"]), [step("ui-ext"), done("ui-ext", false), Event::End]);
    assert_eq!(pc.work.sys.restore_points, 1);
}

#[test]
fn one_that_fails_does_not_stop_the_rest() {
    let mut pc = Pc::new();
    pc.work.sys.fail_on.insert(format!(r"{}\{}", SEEN.0, SEEN.1));
    let said = pc.apply(&["ui-ext", "ui-endtask"]);
    assert!(error_of(&said[2]).contains("acceso denegado"), "{said:?}");
    assert_eq!(said[3..], [step("ui-endtask"), done("ui-endtask", true), Event::End]);
}

#[test]
fn only_what_is_in_the_catalogue() {
    let mut pc = Pc::new();
    let retired = pc.work.catalog.iter().find(|t| t.retired).unwrap().id.clone();
    for id in ["none", r"..\x", "", &retired] {
        let said = pc.apply(&[id]);
        assert!(!error_of(&said[0]).is_empty());
        assert_eq!(said.len(), 2, "{said:?}");
    }
    assert!(pc.untouched());
    assert_eq!(pc.work.sys.restore_points, 0, "nothing to protect");
}

#[test]
fn one_that_was_retired_can_be_undone() {
    let mut pc = Pc::new();
    let retired = pc.work.catalog.iter().find(|t| t.retired && t.reversible).unwrap().id.clone();
    let said = pc.undo(&[&retired]);
    assert!(matches!(&said[1], Event::Done { error: None, .. }), "{said:?}");
}

#[test]
fn without_a_restore_point_it_asks_first() {
    let mut pc = Pc::new();
    pc.work.sys.fail_on.insert("restore point".into());
    let said = pc.apply(&["ui-ext"]);
    assert!(matches!(&said[..], [Event::Point, Event::NoPoint { why }] if !why.is_empty()));
    assert!(pc.untouched());
    assert_eq!(
        pc.ask(Request::GoOnWithoutPoint),
        [step("ui-ext"), done("ui-ext", true), Event::End]
    );
    // the answer is for this time that the window is open, and what waited is done only once
    assert_eq!(pc.ask(Request::GoOnWithoutPoint), [Event::End]);
    assert_eq!(
        pc.apply(&["ui-endtask"]),
        [step("ui-endtask"), done("ui-endtask", true), Event::End]
    );
}

#[test]
fn a_new_request_replaces_the_one_that_waited() {
    let mut pc = Pc::new();
    pc.work.sys.fail_on.insert("restore point".into());
    pc.apply(&["ui-ext"]);
    pc.undo(&["ui-endtask"]);
    assert_eq!(pc.ask(Request::GoOnWithoutPoint), [Event::End]);
    assert!(!pc.work.sys.reg.keys().any(|(_, name)| name == "hidefileext"));
}

#[test]
fn another_account_cannot_change_what_is_of_the_person() {
    let mut pc = Pc::new();
    pc.work.other_account = true;
    let said = pc.apply(&["ui-ext"]);
    assert!(!error_of(&said[2]).is_empty());
    assert!(pc.work.sys.reg.keys().all(|(path, _)| path.starts_with("hklm")));
}

fn priority(program: &str, on: bool) -> Request {
    Request::Priority { program: program.into(), on }
}

#[test]
fn gives_a_game_high_priority_and_takes_it_back() {
    let mut pc = Pc::new();
    let id = "game-priority|witcher3.exe";
    let key = r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\witcher3.exe\PerfOptions";
    // no restore point: it is one value, and it has its own undo copy
    assert_eq!(pc.ask(priority("witcher3.exe", true)), [step(id), done(id, true), Event::End]);
    assert_eq!(pc.work.sys.reg(key, "CpuPriorityClass").unwrap().value, 3);
    assert_eq!(pc.work.sys.restore_points, 0);
    assert_eq!(pc.ask(priority("Witcher3.exe", false)), [step(id), done(id, false), Event::End]);
    assert!(!pc.work.sys.reg(key, "CpuPriorityClass").unwrap().exists);
    let entries = pc.work.history.all();
    assert_eq!(entries.iter().map(|e| e.action.as_str()).collect::<Vec<_>>(), ["apply", "revert"]);
}

#[test]
fn does_not_give_priority_to_anything_else() {
    let mut pc = Pc::new();
    for wrong in [r"..\a.exe", "*.exe", "game", "", "lsass.exe", "SVCHOST.exe", "explorer.exe"] {
        let said = pc.ask(priority(wrong, true));
        assert_eq!(said.len(), 2, "{wrong}");
        assert!(!error_of(&said[0]).is_empty());
    }
    // and the id of the other requests does not reach it
    let said = pc.apply(&["game-priority|witcher3.exe"]);
    assert!(!error_of(&said[0]).is_empty());
    assert!(pc.untouched());
}

#[test]
fn asks_defender() {
    let mut pc = Pc::new();
    let ask = |job| Request::Defender { job };
    let said = pc.ask(ask(DefenderJob::Scan));
    assert_eq!(said, [step("defender|scan"), done("defender|scan", true), Event::End]);
    assert_eq!(pc.work.sys.defender, [DefenderJob::Scan]);
    pc.work.sys.fail_on.insert("defender".into());
    let said = pc.ask(ask(DefenderJob::On));
    assert!(
        !error_of(&said[1]).is_empty()
            && matches!(&said[1], Event::Done { state: Some(false), .. })
    );
    assert!(pc.untouched(), "nothing to undo");
}

const RUN: &str = r"HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str =
    r"HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn starts(pc: &mut Pc, name: &str, command: &str) {
    pc.work.sys.set_reg(RUN, name, &command.into(), Kind::String).unwrap();
}

fn turn(name: &str, off: bool) -> Request {
    Request::Startup { from: From::User, name: name.into(), off }
}

#[test]
fn a_program_that_is_gone_does_not_open_any_more() {
    let mut pc = Pc::new();
    starts(&mut pc, "Example", r#""C:\OptiEleven no existe\a.exe" -min"#);
    let id = "startup|user|Example";
    assert_eq!(pc.ask(turn("Example", true)), [step(id), done(id, true), Event::End]);
    let state = pc.work.sys.reg(APPROVED, "Example").unwrap();
    assert_eq!((state.kind, &state.value[0]), (Some(Kind::Binary), &3.into()));
    // the command stays where it was
    assert!(pc.work.sys.reg(RUN, "Example").unwrap().exists);
    assert_eq!(pc.ask(turn("Example", false)), [step(id), done(id, false), Event::End]);
    assert!(!pc.work.sys.reg(APPROVED, "Example").unwrap().exists);
    assert_eq!(pc.work.history.all().len(), 2);
}

/// The window could be lying.
#[test]
fn only_what_opens_with_windows_is_turned_off() {
    let mut pc = Pc::new();
    let program = pc.folder.path().join("a.exe");
    std::fs::write(&program, "x").unwrap();
    starts(&mut pc, "There", program.to_str().unwrap());
    let id = "startup|user|There";
    assert_eq!(pc.ask(turn("There", true)), [step(id), done(id, true), Event::End]);
    for name in ["Nobody", "", r"..\There"] {
        let said = pc.ask(turn(name, true));
        assert!(!error_of(&said[0]).is_empty() && said.len() == 2, "{name}: {said:?}");
        assert!(!pc.work.sys.reg(APPROVED, name).unwrap().exists);
    }
    for name in ["a.lnk", "", r"..\..\a.lnk", r"C:\Windows\notepad.exe", ".."] {
        let folder = Request::Startup { from: From::UserFolder, name: name.into(), off: true };
        assert!(!error_of(&pc.ask(folder)[0]).is_empty(), "{name}");
    }
}

/// It has no undo copy of ours.
#[test]
fn one_that_the_task_manager_turned_off_opens_again() {
    let mut pc = Pc::new();
    starts(&mut pc, "Example", r"C:\a.exe");
    let off = serde_json::json!([3, 0, 0, 0, 9, 8, 7, 6, 5, 4, 3, 2]);
    pc.work.sys.set_reg(APPROVED, "Example", &off, Kind::Binary).unwrap();
    assert!(!is_on(&pc.work.sys, From::User, "Example"));
    let id = "startup|user|Example";
    assert_eq!(pc.ask(turn("Example", false)), [step(id), done(id, false), Event::End]);
    assert!(is_on(&pc.work.sys, From::User, "Example"));
}

#[test]
fn cleans_only_what_is_of_windows() {
    let mut pc = Pc::new();
    pc.work.sys.junk = [(Junk::Logs, 10), (Junk::Dumps, 20), (Junk::Bin, 1000)].into();
    pc.work.sys.fail_on.insert(Junk::Logs.id());
    // the bin is of the person: the window empties it
    let said = pc.ask(Request::Clean { junk: vec![Junk::Bin, Junk::Dumps, Junk::Logs] });
    let (dumps, logs) = (Junk::Dumps.id(), Junk::Logs.id());
    assert_eq!(said[0], step(&dumps));
    assert_eq!(
        said[said.len() - 4..said.len() - 2],
        [
            Event::Done { id: dumps.clone(), state: Some(true), error: None, reboot: false },
            step(&logs),
        ]
    );
    assert!(said.contains(&Event::Freed { id: dumps, bytes: 20 }));
    assert!(!error_of(&said[said.len() - 2]).is_empty());
    assert_eq!(pc.work.sys.junk, [(Junk::Logs, 10), (Junk::Bin, 1000)].into());
    assert!(pc.untouched(), "nothing to undo");
}

// ---------- programs

fn installed(root: Root, key: &str) -> Program {
    installed::of(root, key, &|name| (name == "DisplayName").then(|| key.into())).unwrap().0
}

fn thing(path: &str) -> Left {
    let path = path.into();
    Left { kind: LeftKind::Folder, path, name: None, sure: Sure::Its, what: What::Folder, bytes: 8 }
}

fn with_programs(change: impl FnOnce(&mut FakePrograms)) -> Pc {
    let mut pc = Pc::new();
    let mut programs = FakePrograms {
        all: vec![installed(Root::Machine, "Notas"), installed(Root::Person, "Mia")],
        ..FakePrograms::default()
    };
    let left = vec![thing(r"C:\Notas"), thing(r"C:\ProgramData\Notas"), thing(r"C:\Otra")];
    programs.left.insert("program|machine|Notas".into(), left);
    change(&mut programs);
    pc.work.programs = Box::new(programs);
    pc
}

fn ended(id: &str, state: bool, error: Option<&str>) -> Event {
    Event::Done { id: id.into(), state: Some(state), error: error.map(Into::into), reboot: false }
}

#[test]
fn installs_only_what_is_in_the_list() {
    let mut pc = with_programs(|_| {});
    let said = pc.ask(Request::Program { change: Change::Install, id: "Valve.Steam".into() });
    let id = "winget|Valve.Steam";
    assert_eq!(said, [step(id), ended(id, true, None), Event::End]);
    assert_eq!(pc.work.history.all()[0].text, "Steam");
    let said = pc.ask(Request::Program { change: Change::Install, id: "Another.Thing".into() });
    assert!(matches!(&said[0], Event::Done { state: None, error: Some(_), .. }));
    // what is in the PC and has a newer version can be any, but never an order
    let said = pc.ask(Request::Program { change: Change::Upgrade, id: "Another.Thing".into() });
    assert_eq!(said[1], ended("winget|Another.Thing", true, None));
    let said = pc.ask(Request::Program { change: Change::Upgrade, id: "--all".into() });
    assert!(matches!(&said[0], Event::Done { state: None, error: Some(_), .. }));
}

#[test]
fn says_why_a_program_was_not_installed_and_who_has_to_do_it() {
    let mut pc = with_programs(|programs| {
        programs.outcomes.insert("Valve.Steam".into(), Outcome::Failed(Why::Disk));
        programs.outcomes.insert("Spotify.Spotify".into(), Outcome::AsPerson);
    });
    let said = pc.ask(Request::Program { change: Change::Install, id: "Valve.Steam".into() });
    assert_eq!(said[1], ended("winget|Valve.Steam", false, Some("No queda espacio en el disco.")));
    let as_person = Event::AsPerson { id: "winget|Spotify.Spotify".into() };
    let said = pc.ask(Request::Program { change: Change::Install, id: "Spotify.Spotify".into() });
    assert_eq!(said[1], as_person);
    pc.work.other_account = true;
    let said = pc.ask(Request::Program { change: Change::Install, id: "Valve.Steam".into() });
    assert_eq!(said[1], Event::AsPerson { id: "winget|Valve.Steam".into() });
}

#[test]
fn takes_a_program_away_and_only_what_it_found_itself() {
    let mut pc = with_programs(|programs| {
        programs.busy.insert(r"C:\ProgramData\Notas".into());
    });
    let id = "program|machine|Notas";
    let how = Some(How::Alone);
    let said = pc.ask(Request::Uninstall { root: Root::Machine, key: "Notas".into(), how });
    assert_eq!(said[..2], [step(id), Event::Uninstalled { id: id.into(), gone: true }]);
    assert_eq!(said[2], Event::Found { id: id.into(), left: thing(r"C:\Notas") });
    assert_eq!(said[5..], [ended(id, true, None), Event::End]);

    // the number 9 was never found, and the 1 is open
    let said = pc.ask(Request::Remove { items: vec![1, 0, 0, 9] });
    let took = |item, error: Option<&str>| {
        let error = error.map(Into::into);
        Event::Took { id: id.into(), item, error }
    };
    let wanted = [step(id), took(0, None), took(1, Some("Está en uso.")), ended(id, true, None)];
    assert_eq!(said[..4], wanted);
    let copy = pc.work.programs.copies().remove(0);
    assert_eq!((copy.program.as_str(), copy.things), ("Notas", 1));

    let said = pc.ask(Request::PutBack { copy: copy.id.clone() });
    assert_eq!(said[1], ended(&format!("copy|{}", copy.id), true, None));
    assert!(pc.work.programs.copies().is_empty());
    let actions: Vec<_> = pc.work.history.all().into_iter().map(|entry| entry.action).collect();
    assert_eq!(actions, ["uninstall", "leftovers", "restore"]);
}

#[test]
fn does_not_look_for_what_is_left_while_the_program_stays() {
    let mut pc = with_programs(|programs| {
        programs.stays.insert("program|machine|Notas".into());
    });
    let how = Some(How::ItsWindow);
    let said = pc.ask(Request::Uninstall { root: Root::Machine, key: "Notas".into(), how });
    let id = "program|machine|Notas";
    let stays = Event::Uninstalled { id: id.into(), gone: false };
    assert_eq!(said, [step(id), stays, ended(id, false, None), Event::End]);
    assert!(pc.work.history.all().is_empty());
    // by force: only what there is of it
    let said = pc.ask(Request::Uninstall { root: Root::Machine, key: "Notas".into(), how: None });
    assert_eq!(said.iter().filter(|event| matches!(event, Event::Found { .. })).count(), 3);
}

#[test]
fn never_runs_with_rights_what_the_person_can_write() {
    let mut pc = with_programs(|programs| {
        programs.not_safe.insert("program|machine|Notas".into());
    });
    let how = Some(How::Alone);
    let ask = |root, key: &str| Request::Uninstall { root, key: key.into(), how };
    let id = "program|machine|Notas";
    let said = pc.ask(ask(Root::Machine, "Notas"));
    assert_eq!(said, [step(id), Event::AsPerson { id: id.into() }, Event::End]);
    // the window did it, and this one looks for what is left
    let said = pc.ask(Request::LookForLeft);
    assert_eq!(said.len(), 5);
    let said = pc.ask(ask(Root::Person, "Mia"));
    assert!(matches!(&said[0], Event::Done { state: None, error: Some(_), .. }));
    // and then there is nothing to look for, nor to take away
    assert_eq!(pc.ask(Request::LookForLeft), [Event::End]);
    assert_eq!(pc.ask(Request::Remove { items: vec![0] }), [Event::End]);
}

#[test]
fn repairs_and_says_how_it_goes() {
    let mut pc = Pc::new();
    pc.work.sys.endings.insert(Repair::Network, Ending::Restart);
    pc.work.sys.fail_on.insert(Repair::Disk.id());
    let ask = |repair| Request::Repair { repair };
    let id = Repair::Network.id();
    let going = Event::Going { id: id.clone(), going: Going { step: 1, steps: 1, percent: 50 } };
    let ended = Event::Done { id: id.clone(), state: Some(true), error: None, reboot: true };
    let repaired = Event::Repaired { id: id.clone(), ending: Ending::Restart };
    assert_eq!(pc.ask(ask(Repair::Network)), [step(&id), going, repaired, ended, Event::End]);
    assert!(error_of(&pc.ask(ask(Repair::Disk))[1]).contains("denegado"));
    // of the person: the window does it
    assert!(matches!(&pc.ask(ask(Repair::Icons))[0], Event::Done { error: Some(_), .. }));
    assert_eq!(pc.work.sys.repaired, [Repair::Network]);
    let all = pc.work.history.all();
    let all: Vec<_> = all.iter().map(|entry| (entry.source.as_str(), entry.ok)).collect();
    assert_eq!(all, [("repair", true), ("repair", false)]);
}

#[test]
fn changes_the_dns_and_can_give_back_the_ones_of_the_person() {
    let mut pc = Pc::new();
    let own = ["192.168.1.5".parse().unwrap()];
    let adapter = |guid: &str, own: &[std::net::IpAddr]| Adapter {
        guid: guid.into(),
        name: guid.into(),
        about: String::new(),
        wifi: false,
        speed: 0,
        gateway: None,
        dns: Vec::new(),
        own: own.into(),
    };
    pc.work.sys.adapters = vec![adapter("Cable", &own), adapter("Wi-Fi", &[])];
    let ask = |to| Request::Dns { to };
    let now =
        |pc: &Pc| pc.work.sys.adapters.iter().map(|one| Dns::known(&one.own)).collect::<Vec<_>>();
    assert_eq!(pc.ask(ask(Dns::Google))[1], done("dns|google", true));
    assert_eq!(now(&pc), [Some(Dns::Google); 2]);
    pc.ask(ask(Dns::Quad9));
    pc.ask(ask(Dns::Own));
    assert_eq!(pc.work.sys.adapters[0].own, own);
    // that one had none of its own: it stays
    assert_eq!(now(&pc), [None, Some(Dns::Quad9)]);
    pc.work.sys.fail_on.insert("Wi-Fi".into());
    let said = pc.ask(ask(Dns::Auto));
    assert!(error_of(&said[1]).starts_with("Wi-Fi: "));
    assert_eq!(now(&pc), [Some(Dns::Auto), Some(Dns::Quad9)]);
    let first = pc.work.history.all().remove(0);
    let changes: Vec<_> = first.changes.iter().map(|one| one.before.as_str()).collect();
    assert_eq!(changes, ["192.168.1.5", "automático"]);
}

#[test]
fn a_game_session_gives_back_everything() {
    let mut pc = Pc::new();
    let sys = &mut pc.work.sys;
    for name in ["wuauserv", "BITS", "DiagTrack", "Spooler", "Other"] {
        sys.add_service(name, 3, false);
        sys.running.insert(name.to_lowercase());
    }
    // it stops with the other, and has to come back too
    sys.needing.insert("DiagTrack".into(), list(&["Other"]));
    sys.mode = "00000000-0000-0000-0000-000000000000".into();
    let before = (sys.running.clone(), sys.mode.clone());
    let rests = vec![Rest::Updates, Rest::Telemetry];
    let ask = Request::Pause { rests, power: true };
    assert_eq!(pc.ask(ask.clone())[1], done("session|start", true));
    assert_eq!(pc.work.sys.running.iter().collect::<Vec<_>>(), ["spooler"]);
    assert_ne!(pc.work.sys.mode, before.1);
    // one session at a time: the second would forget how it was
    assert!(error_of(&pc.ask(ask)[1]).contains("en marcha"));
    assert_eq!(pc.ask(Request::Resume)[1], done("session|end", true));
    assert_eq!((pc.work.sys.running.clone(), pc.work.sys.mode.clone()), before);
    // nothing to give back is fine
    assert_eq!(pc.ask(Request::Resume)[1], done("session|end", true));
}

#[test]
fn what_a_session_could_not_give_back_is_tried_again() {
    let mut pc = Pc::new();
    // as 2.9 left it, with one that the person has turned off since, and one that no session pauses
    let old = r#"{"Inicio":"2026-12-20T20:00:00","Apps":[],"Servicios":["DiagTrack","BITS","DoSvc","WinDefend"],"Overlay":null}"#;
    std::fs::write(&pc.work.session, format!("\u{feff}{old}")).unwrap();
    for (name, start) in [("DiagTrack", 4), ("BITS", 3), ("DoSvc", 2), ("WinDefend", 2)] {
        pc.work.sys.add_service(name, start, false);
    }
    pc.work.sys.fail_on.insert("BITS".into());
    assert!(error_of(&pc.ask(Request::Resume)[1]).starts_with("BITS: "));
    assert_eq!(pc.work.sys.running.iter().collect::<Vec<_>>(), ["dosvc"]);
    pc.work.sys.fail_on.clear();
    assert_eq!(pc.ask(Request::Resume)[1], done("session|end", true));
    assert!(pc.work.sys.running.contains("bits") && !pc.work.session.exists());
}

#[test]
fn measures_what_is_drawn_and_can_be_stopped() {
    let mut pc = Pc::new();
    pc.work.sys.drawn = vec![Drawn { program: "juego.exe".into(), ..Drawn::default() }];
    let all = pc.work.sys.drawn.clone();
    let left = |stage| Event::Left { stage, seconds: 1 };
    let said = [left(Stage::Wait), left(Stage::Record), Event::Drew { all }];
    assert_eq!(pc.ask(Request::Measure)[1..4], said);
    pc.work.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(pc.ask(Request::Measure)[1], Event::Drew { all: vec![] });
    assert_eq!(pc.ask(Request::Stop), []);
}

#[test]
fn the_meter_is_told_until_it_is_stopped() {
    let mut pc = Pc::new();
    pc.work.sys.drawn =
        vec![Drawn { program: "juego.exe".into(), process: 7, fps: 90.0, ..Drawn::default() }];
    let stop = pc.work.stop.clone();
    let mut said = Vec::new();
    pc.work.answer(Request::Live, &mut |event| {
        said.push(event);
        stop.store(said.len() == 3, std::sync::atomic::Ordering::Relaxed);
    });
    let rates = Event::Rates { all: vec![Rate { process: 7, fps: 90.0 }] };
    assert_eq!(said[..3], [rates.clone(), rates.clone(), rates]);
    let done = Event::Done { id: LIVE.into(), state: None, error: None, reboot: false };
    assert_eq!(said[3], done);
}

#[test]
fn a_restore_point_when_the_person_asks_for_it() {
    let mut pc = Pc::new();
    assert_eq!(pc.ask(Request::Point), [step("point"), done("point", true), Event::End]);
    // it is also the one of the day
    assert_eq!(pc.apply(&["ui-ext"])[0], step("ui-ext"));
    assert_eq!(pc.work.sys.restore_points, 1);
    // and another one can be asked for
    pc.work.sys.fail_on.insert("restore point".into());
    let said = pc.ask(Request::Point);
    assert!(!error_of(&said[1]).is_empty());
}
