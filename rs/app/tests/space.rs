//! The large files, the ones that are twice and the blocks of the disk, without a window.
#![cfg(feature = "demo")]

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use optieleven_app::demo_hands::DemoHands;
use optieleven_app::hands::{HandOrder, Hands, start};
use optieleven_app::space::{CleanTab, Entry, SpaceMessage, Thing, Where, really};
use optieleven_app::state::{Dialog, Message, Order, Settings, State};
use optieleven_core::catalog::built_in;
use optieleven_core::disk::Going;
use optieleven_core::disk::same::{Found, largest};

fn tell(state: &mut State, message: SpaceMessage) -> Vec<Order> {
    state.update(Message::Space(message))
}

fn drive() -> Where {
    Where::Drive(r"C:\".into())
}

/// It has looked at the drive of the demo.
fn looked(tab: CleanTab) -> State {
    let hands = DemoHands::new(Duration::ZERO, Default::default());
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    assert_eq!(tell(&mut state, SpaceMessage::Tab(tab)), [Order::Hand(HandOrder::Drives)]);
    tell(&mut state, SpaceMessage::Drives(hands.drives()));
    let orders = tell(&mut state, SpaceMessage::Look(drive()));
    let look = 1;
    assert_eq!(orders, [Order::Hand(HandOrder::Look { look, place: drive() })]);
    let tree = hands.look(&drive(), &Going::default()).unwrap();
    let (large, old) = (largest(&tree, 100), hands.forgotten(&tree));
    let tree = Arc::new(tree);
    let orders = tell(&mut state, SpaceMessage::Looked { look, tree: tree.clone(), large, old });
    if tab == CleanTab::Same {
        assert_eq!(orders, [Order::Hand(HandOrder::Same { look, tree: tree.clone() })]);
        let groups = hands.same(&tree, &Going::default()).unwrap();
        tell(&mut state, SpaceMessage::Same { look, groups });
    }
    state
}

fn enter(state: &mut State, name: &str) {
    let pieces = state.space().pieces();
    let piece = pieces.iter().find(|piece| piece.name == name).expect(name);
    let Entry::Folder(id) = piece.entry else { panic!("{name} is not a folder") };
    tell(state, SpaceMessage::Enter(id));
}

fn end(file: &Found) -> String {
    file.path.file_name().unwrap().to_string_lossy().into_owned()
}

#[test]
fn a_drive_is_seen_from_inside_and_the_largest_goes_first() {
    let mut state = looked(CleanTab::Disk);
    let space = state.space();
    let names: Vec<_> = space.way().into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, ["", r"C:\"]);
    let pieces = space.pieces();
    assert!(pieces.is_sorted_by(|a, b| a.bytes >= b.bytes));
    let whole = space.tree().unwrap().folders[0].bytes;
    assert_eq!(pieces.iter().map(|piece| piece.bytes).sum::<u64>(), whole);
    let can = |name: &str| pieces.iter().find(|piece| piece.name == name).unwrap().can_go;
    let all = ["Windows", "Users", "pagefile.sys", "Windows.old"].map(can);
    assert_eq!(all, [false, false, false, true]);

    enter(&mut state, "Users");
    enter(&mut state, "Alex");
    enter(&mut state, "Videos");
    let pieces = state.space().pieces();
    assert!(matches!(pieces.last().unwrap().entry, Entry::Rest { count, .. } if count > 1000));
    assert!(pieces.iter().filter(|piece| !piece.name.is_empty()).all(|piece| piece.can_go));
}

#[test]
fn what_goes_to_the_bin_asks_first_and_then_is_gone_from_all_sides() {
    let mut state = looked(CleanTab::Same);
    let copies = state.space().copies();
    tell(&mut state, SpaceMessage::PickCopies);
    let picked = state.space().picked();
    assert_eq!(picked.iter().map(Thing::bytes).sum::<u64>(), copies);
    assert_eq!(tell(&mut state, SpaceMessage::Recycle), []);
    assert_eq!(state.dialog(), Some(&Dialog::Recycle(picked.clone())));
    let orders = state.update(Message::Yes);
    let [Order::Hand(HandOrder::Recycle { things, groups })] = &*orders else { panic!() };
    assert_eq!((things, groups.len()), (&picked, 3));
    assert!(state.space().is_working());
    // meanwhile nothing else can go
    assert_eq!(tell(&mut state, SpaceMessage::Look(Where::Person)), []);
    tell(&mut state, SpaceMessage::Recycle);
    assert_eq!(state.dialog(), None);

    let before = state.space().tree().unwrap().folders[0].bytes;
    for thing in &picked {
        tell(&mut state, SpaceMessage::Recycled(thing.clone(), None));
    }
    tell(&mut state, SpaceMessage::RecycleEnded);
    let space = state.space();
    assert_eq!(space.tree().unwrap().folders[0].bytes, before - copies);
    assert_eq!((space.groups().unwrap().len(), space.picked().len()), (0, 0));
    assert!(space.large().iter().all(|file| picked.iter().all(|gone| gone.path() != file.path)));
    assert!(state.notice().unwrap().text.starts_with("15,7 GB"), "{:?}", state.notice());
}

#[test]
fn a_folder_takes_all_that_it_has_with_it() {
    let mut state = looked(CleanTab::Disk);
    enter(&mut state, "Users");
    enter(&mut state, "Alex");
    enter(&mut state, "Videos");
    let pieces = state.space().pieces();
    let games = pieces.iter().find(|piece| piece.name == "Partidas").unwrap();
    let thing = state.space().thing(games).unwrap();
    tell(&mut state, SpaceMessage::RecycleOne(thing.clone()));
    assert_eq!(state.update(Message::Yes).len(), 1);
    tell(&mut state, SpaceMessage::Recycled(thing, None));
    let space = state.space();
    assert!(space.pieces().iter().all(|piece| piece.name != "Partidas"));
    assert!(
        space.large().iter().all(|file| !file.path.starts_with(r"C:\Users\Alex\Videos\Partidas"))
    );
}

#[test]
fn what_cannot_go_says_why_and_stays() {
    let mut state = looked(CleanTab::Large);
    let file = state.space().large()[0].clone();
    tell(&mut state, SpaceMessage::Pick(file.path.clone(), true));
    tell(&mut state, SpaceMessage::Recycle);
    state.update(Message::Yes);
    let why = Some("ocupado".to_string());
    tell(&mut state, SpaceMessage::Recycled(Thing::File(file.clone()), why));
    tell(&mut state, SpaceMessage::RecycleEnded);
    let space = state.space();
    assert_eq!((space.problem(&file.path), &space.large()[0]), (Some("ocupado"), &file));
    assert!(state.notice().is_none());
}

#[test]
fn an_old_look_does_not_count() {
    let mut state = looked(CleanTab::Disk);
    let tree = Arc::new(state.space().tree().unwrap().clone());
    tell(&mut state, SpaceMessage::Look(Where::Person));
    assert_eq!(tell(&mut state, SpaceMessage::Stop), [Order::Hand(HandOrder::StopLook)]);
    tell(&mut state, SpaceMessage::Looked { look: 2, tree, large: vec![], old: vec![] });
    let space = state.space();
    assert!(space.tree().is_none() && space.going().is_none() && space.place().is_none());
}

#[test]
fn the_last_copy_and_the_ones_that_changed_stay() {
    let hands = DemoHands::new(Duration::ZERO, Default::default());
    let tree = hands.look(&drive(), &Going::default()).unwrap();
    let groups = hands.same(&tree, &Going::default()).unwrap();
    let group = groups.iter().find(|group| group.len() == 3).unwrap();
    let things: Vec<_> = group.iter().cloned().map(Thing::File).collect();
    let (go, stay) = really(things.clone(), &groups, &|_| true);
    assert_eq!((go.len(), stay.len()), (2, 1));
    assert_eq!(stay[0].0, things[0], "the best of them");
    let (go, stay) = really(things, &groups, &|file| end(file) != "Fotos Lisboa (2).zip");
    assert_eq!((go.len(), stay.len()), (1, 2));
}

/// The threads, with the made-up disk.
#[test]
fn a_new_look_ends_the_one_before() {
    let (say, heard) = channel();
    let say = Arc::new(move |message| drop(say.send(message)));
    let orders = start(|| DemoHands::new(Duration::from_millis(240), Default::default()), say);
    orders.send(HandOrder::Look { look: 1, place: drive() }).unwrap();
    std::thread::sleep(Duration::from_millis(150));
    orders.send(HandOrder::Look { look: 2, place: Where::Person }).unwrap();
    let mut going = 0;
    loop {
        match heard.recv_timeout(Duration::from_secs(5)).unwrap() {
            Message::Space(SpaceMessage::Going { .. }) => going += 1,
            Message::Space(SpaceMessage::Looked { look, tree, .. }) => {
                assert_eq!(look, 2);
                let is_there = |path: &str| {
                    (0..tree.folders.len() as u32)
                        .any(|id| tree.path(id).as_deref() == Some(Path::new(path)))
                };
                assert!(is_there(r"C:\Users\Alex\Downloads") && !is_there(r"C:\Windows"));
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(going > 1, "{going}");
}

#[test]
fn a_forgotten_download_goes_from_the_two_lists() {
    let mut state = looked(CleanTab::Large);
    let old: Vec<_> = state.space().old().iter().map(end).collect();
    assert_eq!(old, ["Win11_Spanish_x64.iso", "Presupuesto.iso"]);
    let file = state.space().old()[0].clone();
    tell(&mut state, SpaceMessage::Pick(file.path.clone(), true));
    assert_eq!(state.space().picked().len(), 1, "it is in both lists, and it goes once");
    tell(&mut state, SpaceMessage::Recycled(Thing::File(file.clone()), None));
    let space = state.space();
    assert!(!space.old().contains(&file) && !space.large().contains(&file));
}
