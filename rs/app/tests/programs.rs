//! The page of the programs, with the made-up PC doing what both programs do.
#![cfg(feature = "demo")]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use optieleven_app::demo::Demo;
use optieleven_app::demo_hands::{self, DemoHands};
use optieleven_app::hands::{HandOrder, of_programs};
use optieleven_app::programs::{
    ProgramMessage, ProgramTab, ProgramWork, Programs, Progress, Removal, Sort, Step, logo,
};
use optieleven_app::state::{Dialog, Message, Order, Page, Settings, State};
use optieleven_app::worker::Place;
use optieleven_core::catalog::built_in;
use optieleven_core::fake::FakePrograms;
use optieleven_core::link::{Event, Request};
use optieleven_core::programs::copies::Copy;
use optieleven_core::programs::list;
use optieleven_core::programs::run::How;
use optieleven_core::programs::winget::{Outcome, Update, Why};

struct Pc {
    state: State,
    admin: Demo,
    hands: DemoHands,
    /// What was asked to the administrator program.
    asked: Vec<Request>,
}

impl Pc {
    fn new(change: impl FnOnce(&mut FakePrograms)) -> Self {
        let mut windows = demo_hands::programs(Duration::ZERO, false);
        change(&mut windows);
        let windows = Arc::new(windows);
        let state = State::new(built_in().tweaks, Settings::default(), "es-ES");
        let admin = Demo::new(Duration::ZERO, windows.clone());
        let hands = DemoHands::new(Duration::ZERO, windows);
        let mut pc = Self { state, admin, hands, asked: Vec::new() };
        pc.does(Message::Go(Page::Programs));
        pc
    }

    /// Until there is nothing else to do.
    fn does(&mut self, message: Message) {
        let mut orders = self.state.update(message);
        while !orders.is_empty() {
            let heard = Arc::new(Mutex::new(Vec::new()));
            for order in orders {
                let heard = heard.clone();
                match order {
                    Order::Send(request) => {
                        self.asked.push(request.clone());
                        let say = move |message| heard.lock().unwrap().push(message);
                        self.admin.send(request, &(Arc::new(say) as _));
                    }
                    Order::Hand(HandOrder::Program(work)) => {
                        let put = |message| heard.lock().unwrap().push(Message::Programs(message));
                        let last = of_programs(&self.hands, work, &put);
                        last.into_iter().for_each(put);
                    }
                    _ => {}
                }
            }
            let heard: Vec<_> = heard.lock().unwrap().drain(..).collect();
            orders = heard.into_iter().flat_map(|message| self.state.update(message)).collect();
        }
    }

    fn page(&mut self, message: ProgramMessage) {
        self.does(Message::Programs(message));
    }

    fn uninstall(&mut self, id: &str) {
        self.page(ProgramMessage::Tab(ProgramTab::Remove));
        self.page(ProgramMessage::Uninstall(id.into()));
        assert!(matches!(self.state.dialog(), Some(Dialog::Uninstall { .. })), "{id}");
        self.does(Message::Yes);
    }

    fn programs(&self) -> &Programs {
        self.state.programs()
    }

    fn removal(&self) -> &Removal {
        self.programs().removal().expect("one is going")
    }

    fn steps(&self) -> (Step, Vec<&str>) {
        let paths = self.removal().items.iter().map(|item| item.left.path.as_str()).collect();
        (self.removal().step, paths)
    }

    fn has(&self, name: &str) -> bool {
        self.programs().installed().unwrap().iter().any(|one| one.name == name)
    }
}

const VLC: &str = "program|machine|VLC media player";

#[test]
fn installs_what_was_picked_one_after_another() {
    let mut pc = Pc::new(|programs| {
        programs.outcomes.insert("Mozilla.Firefox".into(), Outcome::Failed(Why::Disk));
        programs.outcomes.insert("Spotify.Spotify".into(), Outcome::AsPerson);
    });
    assert_eq!(pc.programs().has("Valve.Steam"), Some(true));
    for id in ["Spotify.Spotify", "Mozilla.Firefox", "Playnite.Playnite"] {
        pc.page(ProgramMessage::Pick(id.into(), true));
    }
    assert_eq!(pc.programs().picked(), 3);
    pc.page(ProgramMessage::InstallPicked);
    assert_eq!((pc.programs().picked(), pc.programs().left(), pc.asked.len()), (0, 0, 3));
    let how = |id: &str| pc.programs().going(id).unwrap().progress.clone();
    assert_eq!(how("Playnite.Playnite"), Progress::Done);
    assert_eq!(how("Mozilla.Firefox"), Progress::Failed("No queda espacio en el disco.".into()));
    // the installer did not want an administrator, and the window did it
    assert_eq!(how("Spotify.Spotify"), Progress::Done);
    assert_eq!(pc.programs().has("Playnite.Playnite"), Some(true));
    assert_eq!(pc.programs().has("Mozilla.Firefox"), Some(false));
}

#[test]
fn makes_an_installer_for_another_pc_also_with_what_this_one_has() {
    let mut pc = Pc::new(|_| {});
    let mine = pc.programs().mine().count();
    assert!(mine > 0);
    pc.page(ProgramMessage::PickMine);
    assert_eq!((pc.programs().picked(), pc.programs().to_install()), (mine, 0));
    // nothing of that is installed again here
    pc.page(ProgramMessage::Pick("Playnite.Playnite".into(), true));
    assert_eq!(pc.programs().to_install(), 1);
    let orders = pc.state.update(Message::Programs(ProgramMessage::Carry));
    let [Order::Hand(HandOrder::Program(ProgramWork::Carry(ids)))] = orders.as_slice() else {
        panic!("{orders:?}")
    };
    assert_eq!(ids.len(), mine + 1);
    // while Windows asks where to put it, not another one
    assert!(pc.state.update(Message::Programs(ProgramMessage::Carry)).is_empty());
    let done = ProgramMessage::Carried(Some(Ok("OptiEleven-Apps.exe".into())));
    pc.page(done);
    assert!(pc.state.notice().unwrap().text.contains("OptiEleven-Apps.exe"));
    assert!(!pc.programs().is_carrying());
    pc.page(ProgramMessage::InstallPicked);
    assert_eq!((pc.asked.len(), pc.programs().picked()), (1, 0));
}

#[test]
fn if_windows_does_not_give_permission_each_one_says_it() {
    let mut pc = Pc::new(|_| {});
    let mut start = |id: &str| {
        pc.state.update(Message::Programs(ProgramMessage::Pick(id.into(), true)));
    };
    start("Playnite.Playnite");
    start("Mozilla.Firefox");
    let orders = pc.state.update(Message::Programs(ProgramMessage::InstallPicked));
    assert_eq!(orders.len(), 1, "one at a time: {orders:?}");
    let no = optieleven_app::state::Gone::Refused;
    pc.state.update(Message::AdminGone(no));
    let how = |id: &str| pc.programs().going(id).unwrap().progress.clone();
    for id in ["Playnite.Playnite", "Mozilla.Firefox"] {
        assert!(matches!(how(id), Progress::Failed(_)), "{id}: {:?}", how(id));
    }
    assert_eq!(pc.programs().left(), 0);
}

#[test]
fn an_update_leaves_the_list_when_it_ends() {
    let mut pc = Pc::new(|programs| {
        programs.outcomes.insert("Google.Chrome".into(), Outcome::Failed(Why::InUse));
    });
    pc.page(ProgramMessage::Tab(ProgramTab::Update));
    assert_eq!(pc.programs().updates().unwrap().len(), 4);
    pc.page(ProgramMessage::Upgrade("7zip.7zip".into()));
    assert_eq!(pc.programs().updates().unwrap().len(), 3);
    pc.page(ProgramMessage::UpgradeAll);
    let left: Vec<_> = pc.programs().updates().unwrap().iter().map(|one| &*one.id).collect();
    assert_eq!(left, ["Google.Chrome"]);
}

#[test]
fn takes_a_program_away_with_what_it_leaves_on_both_sides() {
    let mut pc = Pc::new(|_| {});
    pc.uninstall(VLC);
    let (step, paths) = pc.steps();
    assert_eq!((step, paths.len()), (Step::Choosing, 6));
    // only what is surely its is picked
    let picked: Vec<_> = pc.removal().picked().map(|item| item.left.path.clone()).collect();
    assert_eq!(picked.len(), 3, "{picked:?}");
    assert!(!pc.has("VLC media player"));

    // one more, and the button
    let at = paths.iter().position(|path| *path == r"C:\ProgramData\VLC media player").unwrap();
    pc.page(ProgramMessage::Tick(at, true));
    pc.page(ProgramMessage::Take);
    assert_eq!(pc.removal().step, Step::Ended);
    let gone: Vec<_> =
        pc.removal().items.iter().filter(|one| one.gone).map(|one| &*one.left.path).collect();
    assert_eq!(gone.len(), 4, "{gone:?}");
    assert!(gone.contains(&r"C:\ProgramData\VLC media player"));
    assert_eq!(pc.removal().freed(), (12 + 5 + 214) << 20);
    // one copy of each side
    assert_eq!(pc.programs().copies().len(), 2);

    pc.page(ProgramMessage::Close);
    assert!(pc.programs().removal().is_none());
    for (_, copy) in pc.programs().copies().to_vec() {
        pc.page(ProgramMessage::PutBack(copy.id));
    }
    assert!(pc.programs().copies().is_empty());
}

#[test]
fn what_is_open_stays_and_can_be_tried_again() {
    let mut pc = Pc::new(|_| {});
    pc.uninstall("program|machine|OBS Studio");
    let is_it = |removal: &Removal| {
        removal.items.iter().position(|one| one.left.path == r"C:\ProgramData\OBS Studio").unwrap()
    };
    let at = is_it(pc.removal());
    pc.page(ProgramMessage::Tick(at, true));
    pc.page(ProgramMessage::Take);
    let item = &pc.removal().items[at];
    assert_eq!((item.gone, item.problem.as_deref()), (false, Some("Está en uso.")));
    // only that one, with the number it had
    let before = pc.asked.len();
    pc.page(ProgramMessage::Take);
    assert_eq!(pc.asked[before..], [Request::Remove { items: vec![1] }]);
}

#[test]
fn a_program_of_the_person_needs_no_permission() {
    let mut pc = Pc::new(|_| {});
    pc.uninstall("program|person|Discord");
    assert_eq!((pc.removal().step, pc.removal().items.len()), (Step::Choosing, 3));
    pc.page(ProgramMessage::Take);
    assert_eq!(pc.removal().step, Step::Ended);
    assert!(pc.asked.is_empty(), "{:?}", pc.asked);
}

#[test]
fn an_uninstaller_that_anyone_could_have_changed_runs_without_rights() {
    let mut pc = Pc::new(|programs| {
        programs.not_safe.insert(VLC.into());
    });
    pc.uninstall(VLC);
    assert!(matches!(pc.asked[..], [Request::Uninstall { .. }, Request::LookForLeft]));
    assert_eq!((pc.removal().step, pc.removal().items.len()), (Step::Choosing, 6));
}

#[test]
fn what_stays_can_be_tried_with_its_window_and_by_force() {
    let mut pc = Pc::new(|programs| {
        programs.stays.insert(VLC.into());
    });
    pc.uninstall(VLC);
    assert_eq!((pc.removal().step, pc.removal().how), (Step::Stays, Some(How::Alone)));
    pc.page(ProgramMessage::ItsWindow);
    assert_eq!((pc.removal().step, pc.removal().how), (Step::Stays, Some(How::ItsWindow)));
    pc.page(ProgramMessage::ByForce);
    assert_eq!((pc.removal().step, pc.removal().items.len()), (Step::Choosing, 6));
}

#[test]
fn without_an_uninstaller_it_goes_by_force() {
    let mut pc = Pc::new(|_| {});
    pc.uninstall("program|machine|Toolbar Gratis");
    assert_eq!((pc.removal().step, pc.removal().how), (Step::Choosing, None));
    // one that cannot go without its window goes with it
    let mut pc = Pc::new(|_| {});
    pc.uninstall("program|machine32|MSI Afterburner");
    assert_eq!(pc.removal().how, Some(How::ItsWindow));
}

#[test]
fn of_a_part_that_others_need_nothing_is_picked() {
    let mut pc = Pc::new(|_| {});
    pc.uninstall("program|machine32|Microsoft Visual C++ 2015-2022 Redistributable (x64)");
    assert!(pc.removal().is_a_part);
    assert_eq!(pc.removal().picked().count(), 0);
    // and the button does nothing
    let before = pc.asked.len();
    pc.page(ProgramMessage::Take);
    assert_eq!((pc.removal().step, pc.asked.len()), (Step::Choosing, before));
}

#[test]
fn an_app_of_the_store_goes_whole() {
    let mut pc = Pc::new(|_| {});
    pc.uninstall("Spotify");
    assert_eq!(pc.steps(), (Step::Ended, vec![]));
    assert!(!pc.has("Spotify") && pc.asked.is_empty());
}

#[test]
fn if_the_administrator_program_dies_it_does_not_wait_forever() {
    let mut pc = Pc::new(|_| {});
    pc.page(ProgramMessage::Tab(ProgramTab::Remove));
    pc.page(ProgramMessage::Uninstall(VLC.into()));
    let yes = pc.state.update(Message::Yes);
    let Order::Hand(HandOrder::Program(work)) = yes[0].clone() else { panic!("{yes:?}") };
    let learned = of_programs(&pc.hands, work, &|_| {}).unwrap();
    pc.state.update(Message::Programs(learned));
    assert_eq!(pc.removal().step, Step::Removing);
    pc.state.update(Message::AdminGone(optieleven_app::state::Gone::Lost));
    assert_eq!(pc.removal().step, Step::Stays);
    assert!(pc.removal().problem.is_some());
}

#[test]
fn a_copy_is_deleted_for_good_only_after_asking() {
    let mut pc = Pc::new(|_| {});
    pc.uninstall("program|person|Discord");
    pc.page(ProgramMessage::Take);
    let copies = |pc: &Pc| -> Vec<Copy> {
        pc.programs().copies().iter().map(|(_, copy)| copy.clone()).collect()
    };
    let id = copies(&pc)[0].id.clone();
    pc.page(ProgramMessage::Forget(id.clone()));
    assert_eq!(copies(&pc).len(), 1);
    pc.does(Message::No);
    assert_eq!(copies(&pc).len(), 1);
    pc.page(ProgramMessage::Forget(id));
    pc.does(Message::Yes);
    assert!(copies(&pc).is_empty());
}

#[test]
fn the_errors_of_the_other_program_are_in_the_language_of_the_person() {
    let mut pc = Pc::new(|programs| {
        programs.outcomes.insert("Playnite.Playnite".into(), Outcome::Failed(Why::Busy));
        programs.outcomes.insert("Spotify.Spotify".into(), Outcome::Failed(Why::Code(-5)));
    });
    pc.does(Message::Language("en".into()));
    for id in ["Playnite.Playnite", "Spotify.Spotify"] {
        pc.page(ProgramMessage::Pick(id.into(), true));
    }
    pc.page(ProgramMessage::InstallPicked);
    let why = |id: &str| match &pc.programs().going(id).unwrap().progress {
        Progress::Failed(why) => why.clone(),
        other => panic!("{other:?}"),
    };
    assert!(why("Playnite.Playnite").contains("installation"), "{}", why("Playnite.Playnite"));
    assert!(why("Spotify.Spotify").contains("0xFFFFFFFB"), "{}", why("Valve.Steam"));
    let taken = Event::Took { id: VLC.into(), item: 0, error: Some("Está en uso.".into()) };
    pc.uninstall(VLC);
    pc.state.update(Message::Admin(taken));
    let problems: Vec<_> =
        pc.removal().items.iter().filter_map(|item| item.problem.clone()).collect();
    assert_eq!(problems.len(), 1);
    assert_ne!(problems[0], "Está en uso.");
}

#[test]
fn the_lists_are_searched_and_sorted() {
    let mut pc = Pc::new(|_| {});
    pc.page(ProgramMessage::Search("fire".into()));
    let names: Vec<_> =
        pc.programs().apps().iter().flat_map(|(_, apps)| apps.iter().map(|app| app.name)).collect();
    assert!(names.contains(&"Firefox") || names.contains(&"Mozilla Firefox"), "{names:?}");
    // another tab starts with everything
    pc.page(ProgramMessage::Tab(ProgramTab::Remove));
    assert_eq!(pc.programs().search(), "");
    let first = |pc: &Pc| pc.programs().installed().unwrap()[0].name.clone();
    assert_eq!(first(&pc), "7-Zip 24.09 (x64)");
    pc.page(ProgramMessage::Sort(Sort::Size));
    assert_eq!(first(&pc), "Epic Games Launcher");
    pc.page(ProgramMessage::Sort(Sort::Newest));
    assert_eq!(first(&pc), "Google Chrome");
    // by who made it too
    pc.page(ProgramMessage::Search("videolan".into()));
    assert_eq!(pc.programs().installed().unwrap().len(), 1);
}

/// winget says a program twice when it is installed twice, and each side names its copies alone.
#[test]
fn nothing_is_twice_in_a_list() {
    let mut pc = Pc::new(|_| {});
    let one = |to: &str| Update {
        id: "Valve.Steam".into(),
        name: "Steam".into(),
        from: "1".into(),
        to: to.into(),
    };
    pc.page(ProgramMessage::Updates(Ok(vec![one("2"), one("3")])));
    assert_eq!(pc.programs().updates().unwrap(), [one("2")]);
    pc.page(ProgramMessage::Tab(ProgramTab::Remove));
    let app = pc.programs().find("Spotify").unwrap().clone();
    pc.page(ProgramMessage::Listed(vec![app.clone(), app]));
    assert_eq!(pc.programs().installed().unwrap().len(), 1);
}

#[test]
fn the_programs_of_the_list_have_their_picture() {
    let without: Vec<_> = list::all().filter(|app| logo(app.id).is_none()).collect();
    assert_eq!(without.len(), 9, "{:?}", without.iter().map(|app| app.id).collect::<Vec<_>>());
}
