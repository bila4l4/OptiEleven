//! What the window does with the games, without a window, a disk or a network.

use std::path::PathBuf;

use optieleven_app::games::{About, Ask, Finding, GameMessage, GameOrder, Search, Who};
use optieleven_app::net::NetError;
use optieleven_app::state::{Message, Order, Page, Settings, State, Target};
use optieleven_core::catalog::built_in;
use optieleven_core::games::answer::{Pc, Quality};
use optieleven_core::games::library::{Game, Store};
use optieleven_core::games::settings::{OfGame, Setting};
use optieleven_core::games::steam::{Details, Found};
use optieleven_core::link::{Event, Request};

const EXE: &str = r"D:\Games\Ten\ten.exe";

fn game(id: &str, name: &str, steam: Option<u32>) -> Game {
    let store = if steam.is_some() { Store::Steam } else { Store::Epic };
    let (folder, exe, cover, wide) = (None, None, None, None);
    Game {
        id: id.into(),
        name: name.into(),
        store,
        steam,
        folder,
        exe,
        cover,
        wide,
        by_hand: false,
        played: 0,
    }
}

fn pc() -> Pc {
    Pc {
        gpu: "NVIDIA GeForce RTX 3060".into(),
        vram: Some(12 << 30),
        cpu: "Intel(R) Core(TM) i5-12400F".into(),
        ram: 16 << 30,
        windows: 11,
    }
}

fn details() -> Details {
    let min =
        "Processor: Intel Core i5-8400\nMemory: 8 GB RAM\nGraphics: NVIDIA GeForce GTX 1060".into();
    let rec = "Processor: Intel Core i7-9700\nMemory: 16 GB RAM\nGraphics: NVIDIA GeForce RTX 3070"
        .into();
    Details { name: "Ten".into(), picture: None, min, rec }
}

fn say(state: &mut State, message: GameMessage) -> Vec<Order> {
    state.update(Message::Games(message))
}

fn asked(orders: &[Order]) -> Vec<Ask> {
    let ask = |order: &Order| match order {
        Order::Games(GameOrder::Ask(ask)) => Some(ask.clone()),
        _ => None,
    };
    orders.iter().filter_map(ask).collect()
}

fn state(steam: Option<bool>, games: Vec<Game>) -> State {
    let settings = Settings { steam, ..Settings::default() };
    let mut state = State::new(built_in().tweaks, settings, "es-ES");
    let found = Finding { pc: pc(), free: Some(100 << 30), games };
    assert_eq!(say(&mut state, GameMessage::Found(Box::new(found))), []);
    state
}

fn about(id: &str, result: Result<Option<Details>, NetError>) -> GameMessage {
    GameMessage::About { id: id.into(), steam: None, result }
}

/// Answers everything that is asked until there is nothing more, and gives the questions in order.
fn run(state: &mut State, orders: Vec<Order>) -> Vec<Ask> {
    let mut all = Vec::new();
    let mut orders = orders;
    while let [ask, more @ ..] = &asked(&orders)[..] {
        assert!(more.is_empty(), "one at a time");
        all.push(ask.clone());
        let answer = match ask.clone() {
            Ask::About { id, .. } => about(&id, Ok(Some(details()))),
            Ask::Cover { id, .. } => GameMessage::Cover { id, picture: None },
            Ask::Wide { id, .. } => GameMessage::Wide { id, picture: None },
            Ask::Search(text) => GameMessage::Searched { text, result: Ok(vec![]) },
        };
        orders = say(state, answer);
    }
    all
}

#[test]
fn nothing_goes_to_the_network_without_permission() {
    for steam in [None, Some(false)] {
        let mut with_cover = game("steam:11", "Eleven", Some(11));
        with_cover.cover = Some("C:\\cover.jpg".into());
        let mut s = state(
            steam,
            vec![game("steam:10", "Ten", Some(10)), with_cover, game("epic:F", "Fortnite", None)],
        );
        let mut all = Vec::new();
        for message in [
            Message::Go(Page::Games),
            Message::Games(GameMessage::Open("steam:10".into())),
            Message::Go(Page::Games),
        ] {
            let orders = s.update(message);
            all.extend(run(&mut s, orders));
        }
        say(&mut s, GameMessage::Type("witcher".into()));
        let orders = say(&mut s, GameMessage::Search("witcher".into()));
        all.extend(run(&mut s, orders));
        for ask in &all {
            let ok = matches!(
                ask,
                Ask::Cover { net: false, file: Some(_), .. }
                    | Ask::About { who: Who::Known(_), .. }
            );
            assert!(ok, "{ask:?}");
        }
        assert!(all.len() >= 2, "{all:?}");
        assert!(matches!(s.games().found(), Some((_, Search::Failed(NetError::NotAllowed)))));
    }
}

#[test]
fn with_permission_it_asks_and_keeps_the_choice() {
    let mut s = state(None, vec![game("steam:10", "Ten", Some(10))]);
    s.update(Message::Go(Page::Games));
    let orders = say(&mut s, GameMessage::Allow(true));
    assert!(
        orders
            .iter()
            .any(|order| matches!(order, Order::Save(settings) if settings.steam == Some(true)))
    );
    let all = run(&mut s, orders);
    assert_eq!(all.len(), 2, "{all:?}");
    let orders = say(&mut s, GameMessage::Allow(false));
    assert!(matches!(&orders[..], [Order::Save(settings)] if settings.steam == Some(false)));
}

#[test]
fn the_page_of_a_game_answers() {
    let mut s = state(Some(true), vec![game("steam:10", "Ten", Some(10))]);
    assert_eq!(s.games().quality("steam:10"), None);
    let orders = s.update(Message::Go(Page::Games));
    assert!(orders.contains(&Order::Games(GameOrder::Find)));
    run(&mut s, orders);
    let quality = s.games().quality("steam:10").unwrap();
    assert!(quality > Quality::Low && quality < Quality::VeryHigh, "{quality:?}");
    // it is known: opening it does not ask again
    let orders = say(&mut s, GameMessage::Open("steam:10".into()));
    assert!(!asked(&orders).iter().any(|ask| matches!(ask, Ask::About { .. })), "{orders:?}");
    assert_eq!(s.games().opened().unwrap().name, "Ten");
    say(&mut s, GameMessage::Back);
    assert!(s.games().opened().is_none());
    // going to the page again comes to the list
    say(&mut s, GameMessage::Open("steam:10".into()));
    s.update(Message::Go(Page::Games));
    assert!(s.games().opened().is_none());
}

#[test]
fn what_the_person_asks_for_goes_first() {
    let list =
        (1..=20).map(|i| game(&format!("steam:{i}"), &format!("Game {i}"), Some(i))).collect();
    let mut s = state(Some(true), list);
    let orders = s.update(Message::Go(Page::Games));
    let [Ask::Cover { id, .. }] = &asked(&orders)[..] else { panic!("{orders:?}") };
    let id = id.clone();
    // one is on its way, so this one waits, but only for that one
    let orders = say(&mut s, GameMessage::Open("steam:20".into()));
    assert_eq!(asked(&orders), []);
    let orders = say(&mut s, GameMessage::Cover { id, picture: None });
    assert_eq!(
        asked(&orders),
        [Ask::About { id: "steam:20".into(), who: Who::Steam(20), hurry: true }]
    );
    assert_eq!(s.games().about("steam:20"), Some(&About::Asking));
    let orders = say(&mut s, about("steam:20", Ok(None)));
    let all = run(&mut s, orders);
    let twice = all.iter().filter(|ask| matches!(ask, Ask::About { id, .. } if id == "steam:20"));
    assert_eq!(twice.count(), 0);
    assert_eq!(s.games().about("steam:20"), Some(&About::Nothing));
}

#[test]
fn when_steam_has_enough_it_stops() {
    let list =
        (1..=20).map(|i| game(&format!("steam:{i}"), &format!("Game {i}"), Some(i))).collect();
    let mut s = state(Some(true), list);
    let mut orders = s.update(Message::Go(Page::Games));
    while let [Ask::Cover { id, .. }] = &asked(&orders)[..] {
        orders = say(&mut s, GameMessage::Cover { id: id.clone(), picture: None });
    }
    let [Ask::About { id, .. }] = &asked(&orders)[..] else { panic!("{orders:?}") };
    let id = id.clone();
    assert_eq!(asked(&say(&mut s, about(&id, Err(NetError::Busy)))), []);
    // the person can try again
    say(&mut s, GameMessage::Open(id.clone()));
    assert_eq!(s.games().about(&id), Some(&About::Asking));
}

#[test]
fn an_old_search_does_not_cover_the_new_one() {
    let mut s = state(Some(true), vec![]);
    s.update(Message::Go(Page::Games));
    say(&mut s, GameMessage::Type("ten".into()));
    let orders = say(&mut s, GameMessage::Search("ten".into()));
    assert_eq!(asked(&orders), [Ask::Search("ten".into())]);
    say(&mut s, GameMessage::Type("fortnite".into()));
    say(&mut s, GameMessage::Search("fortnite".into()));
    let found = |id, name: &str| Ok(vec![Found { id, name: name.into(), picture: None }]);
    let orders =
        say(&mut s, GameMessage::Searched { text: "ten".into(), result: found(10, "Ten") });
    assert_eq!(asked(&orders), [Ask::Search("fortnite".into())]);
    assert!(matches!(s.games().found(), Some((text, Search::Asking)) if text == "fortnite"));
    say(
        &mut s,
        GameMessage::Searched { text: "fortnite".into(), result: found(77, "Fortnite-like") },
    );
    let Some((_, Search::Found(cards))) = s.games().found() else { panic!() };
    let names: Vec<_> = cards.iter().map(|card| card.name.as_str()).collect();
    assert_eq!(names, ["Fortnite", "Fortnite-like"]);
    // one that is not in this PC opens too, and has no settings
    let orders = say(&mut s, GameMessage::Open("steam:77".into()));
    assert!(s.games().opened().unwrap().game.is_none());
    assert!(!orders.iter().any(|order| matches!(order, Order::Games(GameOrder::Look(_)))));
    // without network, the ones that are known come out all the same
    say(&mut s, GameMessage::Back);
    say(&mut s, GameMessage::Search("fortnite".into()));
    say(&mut s, GameMessage::Searched { text: "fortnite".into(), result: Err(NetError::Offline) });
    assert!(matches!(s.games().found(), Some((_, Search::Found(cards))) if cards.len() == 1));
}

#[test]
fn the_search_of_the_title_bar_finds_the_games() {
    let mut s = state(None, vec![game("steam:10", "Pokémon® Ten", Some(10))]);
    s.update(Message::Search("pokemon t".into()));
    let found = s.suggestions();
    assert_eq!(found[0].target, Target::Game("steam:10".into()));
    s.update(Message::Chosen(found[0].text.clone()));
    assert_eq!((s.page(), s.search()), (Page::Games, ""));
    assert_eq!(s.games().opened().unwrap().id, "steam:10");
}

fn opened() -> State {
    let mut s = state(Some(false), vec![game("steam:10", "Ten", Some(10))]);
    let orders = say(&mut s, GameMessage::Open("steam:10".into()));
    assert!(matches!(&orders[..], [Order::Games(GameOrder::Look(_))]), "{orders:?}");
    let now = OfGame { gpu: Some(false), screen: Some(true), priority: Some(false) };
    say(&mut s, GameMessage::Looked { id: "steam:10".into(), exe: Some(EXE.into()), now });
    s
}

fn id(kind: &str) -> String {
    format!("{kind}|{EXE}")
}

#[test]
fn a_setting_of_a_game_and_its_undo() {
    let mut s = opened();
    let gpu = id("game-gpu");
    assert_eq!((s.row(&gpu).on, s.row(&id("game-screen")).on), (Some(false), Some(true)));
    let set =
        |on| Order::Games(GameOrder::Set { exe: PathBuf::from(EXE), setting: Setting::Gpu, on });
    assert_eq!(s.update(Message::Switch(gpu.clone(), true)), [set(true)]);
    assert!(s.row(&gpu).busy);
    let orders = say(&mut s, GameMessage::Set { id: gpu.clone(), on: Some(true), error: None });
    assert_eq!(orders, [Order::ReadHistory]);
    assert_eq!((s.row(&gpu).on, s.row(&gpu).busy), (Some(true), false));
    let notice = s.notice().unwrap();
    assert!(notice.text.contains("Ten"), "{}", notice.text);
    assert_eq!(s.update(Message::UndoNotice), [set(false)]);
    say(&mut s, GameMessage::Set { id: gpu.clone(), on: Some(true), error: Some("No".into()) });
    assert_eq!((s.row(&gpu).on, s.row(&gpu).problem.as_deref()), (Some(true), Some("No")));
}

#[test]
fn the_priority_goes_to_the_administrator_program() {
    let mut s = opened();
    let id = "game-priority|ten.exe".to_string();
    let request = |on| Order::Send(Request::Priority { program: "ten.exe".into(), on });
    assert_eq!(s.update(Message::Switch(id.clone(), true)), [request(true)]);
    // another change waits for this one
    assert_eq!(s.update(Message::Switch("ui-ext".into(), true)), []);
    s.update(Message::Admin(Event::Step { id: id.clone() }));
    s.update(Message::Admin(Event::Done {
        id: id.clone(),
        state: Some(true),
        error: None,
        reboot: false,
    }));
    let orders = s.update(Message::Admin(Event::End));
    assert_eq!(
        orders,
        [Order::ReadHistory, Order::Send(Request::Apply { ids: vec!["ui-ext".into()] })]
    );
    assert_eq!(s.row(&id).on, Some(true));
}

#[test]
fn a_no_to_windows_leaves_the_priority_as_it_was() {
    use optieleven_app::state::Gone;
    let mut s = opened();
    let id = "game-priority|ten.exe".to_string();
    s.update(Message::Switch(id.clone(), true));
    s.update(Message::AdminGone(Gone::Refused));
    let row = s.row(&id);
    assert_eq!((row.on, row.busy), (Some(false), false));
    assert!(row.problem.is_some());
    // lost: it is read again
    s.update(Message::Switch(id.clone(), true));
    let orders = s.update(Message::AdminGone(Gone::Lost));
    assert!(
        orders.iter().any(|order| matches!(order, Order::Games(GameOrder::Look(_)))),
        "{orders:?}"
    );
}

#[test]
fn the_history_says_the_name_of_the_game() {
    use optieleven_core::history::Entry;
    let mut s = opened();
    let entry = |id: String, time: &str| Entry {
        time: time.into(),
        source: "games".into(),
        action: "apply".into(),
        id,
        ok: true,
        ..Entry::default()
    };
    s.update(Message::HistoryRead(vec![
        entry(id("game-screen"), "2026-12-28T10:00:00"),
        entry(r"game-gpu|C:\other\old.exe".into(), "2026-12-28T11:00:00"),
    ]));
    let day = &s.history()[0];
    assert!(day.entries[0].name.contains("old.exe") && !day.entries[0].can_undo, "{day:?}");
    assert!(day.entries[1].name.contains("Ten") && day.entries[1].can_undo, "{day:?}");
}

#[test]
fn a_no_to_2_9_counts_and_a_yes_is_asked_again() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    std::fs::create_dir(&data).unwrap();
    let steam = || Settings::load(&data, &[]).steam;
    assert_eq!(steam(), None);
    for (text, wanted) in [("allow", None), ("never", Some(false)), ("ask", None)] {
        std::fs::write(folder.path().join("canrun.txt"), text).unwrap();
        assert_eq!(steam(), wanted);
    }
    // the one of 3.0 counts more
    std::fs::write(folder.path().join("canrun.txt"), "never").unwrap();
    Settings { steam: Some(true), ..Settings::default() }.save(&data).unwrap();
    assert_eq!(steam(), Some(true));
}

#[test]
fn a_game_added_by_hand_opens_and_a_wrong_one_says_why() {
    let mut s = state(Some(false), vec![]);
    s.update(Message::Go(Page::Games));
    let mut mine = game("exe:a", "Mine", None);
    (mine.by_hand, mine.exe) = (true, Some(EXE.into()));
    say(&mut s, GameMessage::Found(Box::new(Finding { pc: pc(), free: None, games: vec![mine] })));
    say(&mut s, GameMessage::Added(Ok("exe:a".into())));
    assert_eq!(s.games().opened().unwrap().name, "Mine");
    let orders = say(&mut s, GameMessage::Forget("exe:a".into()));
    assert_eq!(orders, [Order::Games(GameOrder::Forget(EXE.into()))]);
    assert!(s.games().opened().is_none());
    say(&mut s, GameMessage::Added(Err("Ese no".into())));
    assert_eq!(s.notice().unwrap().text, "Ese no");
}

#[test]
fn a_part_is_said_as_people_say_it() {
    use optieleven_app::games::tidy;
    for (long, short) in [
        ("12th Gen Intel(R) Core(TM) i5-12400F", "Intel Core i5-12400F"),
        ("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz", "Intel Core i7-8700K"),
        ("AMD Ryzen 5 PRO 6650U with Radeon Graphics", "AMD Ryzen 5 PRO 6650U"),
        ("AMD Radeon(TM) Graphics", "AMD Radeon Graphics"),
        (
            "NVIDIA GeForce RTX 2070 or AMD Radeon RX 5700 XT",
            "NVIDIA GeForce RTX 2070 · AMD Radeon RX 5700 XT",
        ),
    ] {
        assert_eq!(tidy(long), short);
    }
}

#[test]
fn an_accent_does_not_send_a_game_to_the_end() {
    let s = state(
        None,
        vec![
            game("steam:1", "Zeta", Some(1)),
            game("steam:2", "Último", Some(2)),
            game("steam:3", "Alfa", Some(3)),
        ],
    );
    let names: Vec<_> = s.games().cards().unwrap().iter().map(|card| card.name.as_str()).collect();
    assert_eq!(names, ["Alfa", "Último", "Zeta"]);
}

#[test]
fn the_covers_fill_the_room_there_is() {
    use optieleven_app::games::in_a_row;
    // the page at its widest, the smallest window, and one that has no size yet
    assert_eq!([968.0, 652.0, 651.0, 316.0, 315.0, 0.0].map(in_a_row), [5, 4, 3, 2, 1, 1]);
}

#[test]
fn a_cover_that_failed_is_tried_again_on_coming_back() {
    let mut s = state(Some(true), vec![game("steam:1", "Ten", Some(1))]);
    let covers = |orders: Vec<Order>, s: &mut State| {
        run(s, orders).iter().filter(|ask| matches!(ask, Ask::Cover { .. })).count()
    };
    let orders = s.update(Message::Go(Page::Games));
    assert!(covers(orders, &mut s) > 0);
    assert!(s.games().cover("steam:1").is_none());
    s.update(Message::Go(Page::Optimize));
    let orders = s.update(Message::Go(Page::Games));
    assert!(covers(orders, &mut s) > 0);
}

#[test]
fn an_answer_that_came_before_the_parts_of_the_pc_is_made_again() {
    let settings = Settings { steam: Some(true), ..Settings::default() };
    let mut s = State::new(built_in().tweaks, settings, "es-ES");
    say(&mut s, about("steam:1", Ok(Some(details()))));
    let games = vec![game("steam:1", "Ten", Some(1))];
    let found = Finding { pc: pc(), free: None, games };
    say(&mut s, GameMessage::Found(Box::new(found)));
    assert_eq!(s.games().quality("steam:1"), Some(Quality::Medium));
}

#[test]
fn a_part_that_is_not_known_is_not_the_fault_of_the_studio() {
    use optieleven_app::games::{holds_back, tidy};
    use optieleven_core::games::answer::answer;
    let strange = Pc { gpu: "Some Card".into(), vram: None, cpu: "Some CPU".into(), ..pc() };
    let found = answer(&strange, &details().asks());
    assert_eq!(found.quality, None);
    assert_eq!(holds_back(&found), "OptiEleven no conoce alguna pieza de este PC.");
    // the two brands are parted, and the rest of the sentence stays
    assert_eq!(tidy("Video card with 128 MB or more"), "Video card with 128 MB or more");
}

/// Windows tells what was written a moment after the last key, and Enter can come before.
#[test]
fn enter_looks_for_what_is_written_though_the_letters_were_not_told_yet() {
    let mut s = state(Some(true), vec![]);
    s.update(Message::Go(Page::Games));
    let orders = say(&mut s, GameMessage::Search(" ten ".into()));
    assert_eq!(asked(&orders), [Ask::Search("ten".into())]);
    assert_eq!(s.games().typed(), " ten ");
}
