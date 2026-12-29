//! What the two threads of the games do, with a made-up Steam on the disk and another one in the network.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use optieleven_app::games::{Ask, GameMessage, GameOrder, Who};
use optieleven_app::net::NetError;
use optieleven_app::shelf::{Asker, Shelf};
use optieleven_core::fake::FakeSystem;
use optieleven_core::games::answer::Pc;
use optieleven_core::games::library::Places;
use optieleven_core::games::settings::Setting;
use optieleven_core::history::History;
use optieleven_core::system::Kind;

const DETAILS: &str = r#"{"10":{"success":true,"data":{"name":"Ten","header_image":"https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/10/header.jpg","pc_requirements":{"minimum":"<strong>Memory:</strong> 8 GB RAM<br><strong>Graphics:</strong> GTX 1060"}}}}"#;

type Asked = Rc<RefCell<Vec<String>>>;

fn asker(folder: &Path, reply: fn(&str) -> Result<Vec<u8>, NetError>) -> (Asker, Asked) {
    let asked = Asked::default();
    let seen = asked.clone();
    let get = move |url: &str, _: usize| {
        seen.borrow_mut().push(url.into());
        reply(url)
    };
    (Asker::new(Box::new(get), Some(folder.into()), Duration::ZERO), asked)
}

fn about(who: Who) -> Ask {
    Ask::About { id: "x".into(), who, hurry: true }
}

fn store(url: &str) -> Result<Vec<u8>, NetError> {
    if url.contains("storesearch") {
        return Ok(r#"{"items":[{"id":11,"name":"Ten 2"},{"id":10,"name":"TEN™"}]}"#.into());
    }
    Ok(if url.contains("appdetails") && url.contains("10") {
        DETAILS.into()
    } else {
        r#"{"12":{"success":false}}"#.into()
    })
}

#[test]
fn the_requirements_are_asked_once() {
    let folder = tempfile::tempdir().unwrap();
    let (mut asker, asked) = asker(folder.path(), store);
    for _ in 0..2 {
        let GameMessage::About { id, steam, result } = asker.answer(about(Who::Steam(10))) else {
            panic!()
        };
        assert_eq!((id.as_str(), steam), ("x", Some(10)));
        assert!(result.unwrap().unwrap().min.contains("GTX 1060"));
    }
    assert_eq!(asked.borrow().len(), 1);
    // one that is not sold is an answer too, and not an error
    let GameMessage::About { result, .. } = asker.answer(about(Who::Steam(12))) else { panic!() };
    assert_eq!(result, Ok(None));
}

#[test]
fn a_game_of_another_store_is_only_the_one_with_its_same_name() {
    let folder = tempfile::tempdir().unwrap();
    let (mut asker, _) = asker(folder.path(), store);
    let GameMessage::About { steam, .. } = asker.answer(about(Who::Name("Ten".into()))) else {
        panic!()
    };
    assert_eq!(steam, Some(10));
    let GameMessage::About { steam, result, .. } = asker.answer(about(Who::Name("Ten 3".into())))
    else {
        panic!()
    };
    assert_eq!((steam, result), (None, Ok(None)));
}

#[test]
fn a_failure_is_not_kept() {
    let folder = tempfile::tempdir().unwrap();
    let (mut bad, _) = asker(folder.path(), |_| Err(NetError::Busy));
    let GameMessage::About { result, .. } = bad.answer(about(Who::Steam(10))) else { panic!() };
    assert_eq!(result, Err(NetError::Busy));
    let (mut strange, _) = asker(folder.path(), |_| Ok(b"<html>".to_vec()));
    let GameMessage::About { result, .. } = strange.answer(about(Who::Steam(10))) else { panic!() };
    assert_eq!(result, Err(NetError::Strange));
    let (mut good, asked) = asker(folder.path(), store);
    good.answer(about(Who::Steam(10)));
    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn the_games_that_are_known_need_no_network() {
    let folder = tempfile::tempdir().unwrap();
    let (mut asker, asked) = asker(folder.path(), |_| Err(NetError::Offline));
    let GameMessage::About { result, .. } = asker.answer(about(Who::Known("fortnite".into())))
    else {
        panic!()
    };
    assert!(!result.unwrap().unwrap().min.is_empty());
    assert!(asked.borrow().is_empty());
}

fn cover(file: Option<PathBuf>, steam: Option<u32>, net: bool) -> Ask {
    Ask::Cover { id: "x".into(), name: "Ten".into(), file, steam, other: None, net }
}

fn has_cover(message: GameMessage) -> bool {
    let GameMessage::Cover { picture, .. } = message else { panic!() };
    picture.is_some()
}

#[test]
fn a_cover_comes_from_the_disk_or_from_the_network_with_permission() {
    let folder = tempfile::tempdir().unwrap();
    let picture = optieleven_app::picture::plain_jpeg(600, 900, [200, 60, 20]);
    let file = folder.path().join("cover.jpg");
    std::fs::write(&file, &picture).unwrap();
    let (mut disk, asked) =
        asker(folder.path(), |_| Ok(optieleven_app::picture::plain_jpeg(60, 90, [1, 2, 200])));
    assert!(has_cover(disk.answer(cover(Some(file), Some(10), true))));
    assert!(!has_cover(disk.answer(cover(None, Some(10), false))));
    assert!(asked.borrow().is_empty());
    for _ in 0..2 {
        assert!(has_cover(disk.answer(cover(None, Some(10), true))));
    }
    assert_eq!(asked.borrow().len(), 1, "it is kept");
    // what is not a picture is not kept and not shown
    let text = folder.path().join("text.jpg");
    std::fs::write(&text, "not a picture").unwrap();
    let (mut html, asked) = asker(folder.path(), |_| Ok(b"<html>".to_vec()));
    assert!(!has_cover(html.answer(cover(Some(text), Some(20), true))));
    assert!(!has_cover(html.answer(cover(None, Some(20), true))));
    assert_eq!(asked.borrow().len(), 4, "the store and the list of covers, each time");
}

const HASH: &str = "81b3b32096f368d1477ed6eb62fd212a55b571a696a76af1a6854b826746f209";

/// A list of covers that knows "Ten" by its name and the number 20, and a store without covers.
fn covers(url: &str) -> Result<Vec<u8>, NetError> {
    let game = format!(
        r#"{{"title":{{"*":"TEN"}},"vertical_cover":{{"url_format":"https://images.gog.com/{HASH}{{formatter}}.{{ext}}"}}}}"#
    );
    match url {
        _ if url.contains("games?title=Ten") => Ok(format!(r#"{{"items":[{game}]}}"#).into()),
        _ if url.contains("games?title=") => Ok(r#"{"items":[]}"#.into()),
        _ if url.ends_with("external_releases/20") => Ok(format!(r#"{{"game":{game}}}"#).into()),
        _ if url.contains(HASH) => Ok(optieleven_app::picture::plain_jpeg(342, 482, [200, 60, 20])),
        _ => Err(NetError::Missing),
    }
}

#[test]
fn a_game_that_steam_does_not_have_gets_its_cover_too() {
    let folder = tempfile::tempdir().unwrap();
    let (mut net, asked) = asker(folder.path(), covers);
    for _ in 0..2 {
        assert!(has_cover(net.answer(cover(None, None, true))));
    }
    assert_eq!(asked.borrow().len(), 2, "the list and the picture, once");
    // one of Steam whose cover is not in the usual place
    assert!(has_cover(net.answer(cover(None, Some(20), true))));
    assert_eq!(asked.borrow().len(), 5);
}

#[test]
fn a_game_without_cover_is_asked_once_a_day() {
    let folder = tempfile::tempdir().unwrap();
    let (mut net, asked) = asker(folder.path(), covers);
    let ask = || Ask::Cover {
        id: "x".into(),
        name: "Nobody knows it".into(),
        file: None,
        steam: None,
        other: None,
        net: true,
    };
    for _ in 0..2 {
        assert!(!has_cover(net.answer(ask())));
    }
    assert_eq!(asked.borrow().len(), 1);
}

struct Pcs {
    folder: tempfile::TempDir,
    shelf: Shelf,
    exe: PathBuf,
}

fn pc() -> Pcs {
    let folder = tempfile::tempdir().unwrap();
    let exe = folder.path().join("Game").join("game.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, "x").unwrap();
    let shelf = Shelf {
        sys: Box::new(FakeSystem::default()),
        pc: Box::new(|| (Pc::default(), Some(5))),
        places: Box::new(|_, by_hand| Places {
            by_hand,
            windows: r"C:\Windows".into(),
            ..Places::default()
        }),
        pick: Box::new(|| None),
        browse: Box::new(|_| {}),
        user: Some(folder.path().join("user")),
        secure: Some(folder.path().join("secure")),
    };
    Pcs { folder, shelf, exe }
}

impl Pcs {
    fn ask(&mut self, order: GameOrder) -> Vec<GameMessage> {
        let said = RefCell::new(Vec::new());
        self.shelf.answer(order, &|message| said.borrow_mut().push(message));
        said.into_inner()
    }

    fn games(&mut self) -> Vec<String> {
        let said = self.ask(GameOrder::Find);
        let [GameMessage::Found(found)] = &said[..] else { panic!("{said:?}") };
        found.games.iter().map(|game| game.name.clone()).collect()
    }

    fn gpu(&self) -> String {
        let key = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
        let value = self.shelf.sys.reg(key, &self.exe.to_string_lossy()).unwrap().value;
        value.as_str().unwrap_or("nothing").into()
    }
}

#[test]
fn adds_a_game_by_hand_and_takes_it_off() {
    let mut pc = pc();
    let exe = pc.exe.clone();
    pc.shelf.pick = Box::new(move || Some(exe.clone()));
    let said = pc.ask(GameOrder::Pick);
    assert!(matches!(&said[..], [GameMessage::Found(_), GameMessage::Added(Ok(_))]), "{said:?}");
    assert_eq!(pc.games(), ["game"]);
    // twice is once
    pc.ask(GameOrder::Pick);
    assert_eq!(pc.games().len(), 1);
    pc.ask(GameOrder::Forget(pc.exe.clone()));
    assert!(pc.games().is_empty());
    // one of Windows
    pc.shelf.pick = Box::new(|| Some(r"C:\Windows\System32\cmd.exe".into()));
    let said = pc.ask(GameOrder::Pick);
    assert!(matches!(&said[..], [GameMessage::Added(Err(_))]), "{said:?}");
    // the person closed the window that asks
    pc.shelf.pick = Box::new(|| None);
    assert!(pc.ask(GameOrder::Pick).is_empty());
}

#[test]
fn the_list_of_2_9_counts_until_there_is_a_new_one() {
    let mut pc = pc();
    let secure = pc.folder.path().join("secure");
    std::fs::create_dir_all(&secure).unwrap();
    let list = serde_json::json!([{"Name": "Old one", "Exe": pc.exe}]);
    std::fs::write(secure.join("games.json"), list.to_string()).unwrap();
    assert_eq!(pc.games(), ["Old one"]);
    pc.ask(GameOrder::Forget(pc.exe.clone()));
    assert!(pc.games().is_empty());
}

#[test]
fn a_setting_goes_and_comes_back_as_it_was() {
    let mut pc = pc();
    let key = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
    let exe = pc.exe.to_string_lossy().to_string();
    pc.shelf.sys.set_reg(key, &exe, &"GpuPreference=1;".into(), Kind::String).unwrap();
    let set = |on| GameOrder::Set { exe: exe.clone().into(), setting: Setting::Gpu, on };
    let said = pc.ask(set(true));
    assert!(
        matches!(&said[..], [GameMessage::Set { on: Some(true), error: None, .. }]),
        "{said:?}"
    );
    assert_eq!(pc.gpu(), "GpuPreference=2;");
    // twice does not lose what there was
    pc.ask(set(true));
    pc.ask(set(false));
    assert_eq!(pc.gpu(), "GpuPreference=1;");
    let entries = History::open(&pc.folder.path().join("user/history.jsonl"), &[]).all();
    assert_eq!(entries.len(), 3);
    assert!(entries[0].id.starts_with("game-gpu|") && entries[0].ok);
}

#[test]
fn what_2_9_kept_of_the_card_comes_back() {
    let mut pc = pc();
    let secure = pc.folder.path().join("secure");
    std::fs::create_dir_all(&secure).unwrap();
    let exe = pc.exe.to_string_lossy().to_string();
    let copy =
        serde_json::json!({format!("game-gpu|{exe}"): {"Time": "x", "Pref": "GpuPreference=1;"}});
    std::fs::write(secure.join("backup.json"), copy.to_string()).unwrap();
    pc.ask(GameOrder::Set { exe: exe.into(), setting: Setting::Gpu, on: false });
    assert_eq!(pc.gpu(), "GpuPreference=1;");
}

#[test]
fn an_old_choice_does_not_come_back() {
    let mut pc = pc();
    let key = r"HKCU:\Software\Microsoft\DirectX\UserGpuPreferences";
    let name = pc.exe.to_string_lossy().to_string();
    let turn = |pc: &mut Pcs, on: bool| {
        let exe = pc.exe.clone();
        pc.ask(GameOrder::Set { exe, setting: Setting::Gpu, on });
    };
    pc.shelf.sys.set_reg(key, &name, &"GpuPreference=1;".into(), Kind::String).unwrap();
    turn(&mut pc, true);
    turn(&mut pc, false);
    assert_eq!(pc.gpu(), "GpuPreference=1;");
    // the person takes it off in Windows, and later uses the switch again
    pc.shelf.sys.delete_reg(key, &name).unwrap();
    turn(&mut pc, true);
    // twice: the second one must not take its own value for the one of the person
    turn(&mut pc, true);
    turn(&mut pc, false);
    assert_eq!(pc.gpu(), "nothing");
}
