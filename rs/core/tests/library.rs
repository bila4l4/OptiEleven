use std::fs;
use std::path::{Path, PathBuf};

use optieleven_core::games::library::*;

struct Disk {
    folder: tempfile::TempDir,
}

impl Disk {
    fn new() -> Self {
        Self { folder: tempfile::tempdir().unwrap() }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    fn file(&self, path: &str, text: &str) -> PathBuf {
        let file = self.at(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }

    fn manifest(&self, library: &str, id: u32, name: &str, folder: &str) {
        let text = format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\t\"{folder}\"\n}}"
        );
        self.file(&format!("{library}/steamapps/appmanifest_{id}.acf"), &text);
    }

    fn places(&self) -> Places {
        Places {
            steam: Some(self.at("Steam")),
            epic: self.at("Epic"),
            gog: Vec::new(),
            by_hand: Vec::new(),
            windows: self.at("Windows"),
        }
    }
}

fn names(games: &[Game]) -> Vec<&str> {
    games.iter().map(|game| game.name.as_str()).collect()
}

#[test]
fn finds_the_games_of_every_library_of_steam() {
    let disk = Disk::new();
    let other = disk.at("Other").to_string_lossy().replace('\\', r"\\");
    disk.file(
        "Steam/steamapps/libraryfolders.vdf",
        &format!("\"libraryfolders\" {{ \"0\" {{ \"path\"\t\t\"{other}\" }} \"1\" {{ \"path\" \"Q:\\\\not there\" }} }}"),
    );
    disk.manifest("Steam", 292030, "The Witcher® 3: Wild Hunt", "The Witcher 3");
    disk.manifest("Steam", 228980, "Steamworks Common Redistributables", "Steamworks Shared");
    disk.manifest("Steam", 1493710, "Proton Experimental", "Proton");
    disk.manifest("Other", 413150, "Stardew Valley", "Stardew Valley");
    disk.manifest("Other", 7, "Bad", "..\\\\..\\\\Windows");
    disk.file("Other/steamapps/appmanifest_9.acf", "half a fi");
    let games = find(&disk.places());
    assert_eq!(names(&games), ["Stardew Valley", "The Witcher® 3: Wild Hunt"]);
    assert_eq!((games[0].steam, games[0].store), (Some(413150), Store::Steam));
    assert_eq!(games[0].id, "steam:413150");
    assert_eq!(games[0].folder, Some(disk.at("Other").join("steamapps/common/Stardew Valley")));
    assert_eq!(games[0].cover, None);
}

#[test]
fn finds_the_covers_wherever_steam_keeps_them() {
    let disk = Disk::new();
    for (id, name) in [(1, "New"), (2, "Newest"), (3, "Old"), (4, "None")] {
        disk.manifest("Steam", id, name, name);
    }
    let new = disk.file("Steam/appcache/librarycache/1/library_600x900.jpg", "x");
    disk.file("Steam/appcache/librarycache/1/library_hero.jpg", "x");
    disk.file("Steam/appcache/librarycache/1/logo.png", "x");
    let newest = disk.file("Steam/appcache/librarycache/2/0a1b2c/library_600x900.jpg", "x");
    let old = disk.file("Steam/appcache/librarycache/3_library_600x900.jpg", "x");
    let games = find(&disk.places());
    let cover = |name: &str| games.iter().find(|game| game.name == name).unwrap().cover.clone();
    assert_eq!(
        (cover("New"), cover("Newest"), cover("Old"), cover("None")),
        (Some(new), Some(newest), Some(old), None)
    );
    assert!(games.iter().find(|game| game.name == "New").unwrap().wide.is_some());
}

#[test]
fn finds_the_games_of_epic() {
    let disk = Disk::new();
    let folder = disk.at("Fortnite").to_string_lossy().replace('\\', r"\\");
    let item = |name: &str, app: &str, main: &str| {
        format!(
            r#"{{"DisplayName":"{name}","AppName":"{app}","MainGameAppName":"{main}","InstallLocation":"{folder}","LaunchExecutable":"Binaries/Fortnite.exe"}}"#
        )
    };
    let exe = disk.file("Fortnite/Binaries/Fortnite.exe", "x");
    disk.file("Epic/a.item", &item("Fortnite", "Fortnite", "Fortnite"));
    disk.file("Epic/b.item", &item("Some more maps", "Maps", "Fortnite"));
    disk.file("Epic/c.item", "{");
    disk.file("Epic/d.txt", "");
    let games = find(&disk.places());
    assert_eq!(names(&games), ["Fortnite"]);
    assert_eq!((games[0].store, games[0].steam), (Store::Epic, None));
    assert_eq!(
        games[0].exe.as_ref().map(|exe| exe.canonicalize().unwrap()),
        Some(exe.canonicalize().unwrap())
    );
}

#[test]
fn the_ones_of_gog_and_the_ones_added_by_hand() {
    let disk = Disk::new();
    let gog = disk.file("GOG/Gwent/Gwent.exe", "x");
    let mine = disk.file("Mine/Emu.exe", "x");
    let mut places = disk.places();
    places.gog = vec![
        Installed { name: "Gwent".into(), exe: gog.clone(), folder: disk.at("GOG/Gwent") },
        Installed { name: "Gone".into(), exe: disk.at("no.exe"), folder: disk.at("no") },
    ];
    places.by_hand = vec![
        ByHand { name: "Emu".into(), exe: mine.to_string_lossy().into() },
        // the same one of the store: the person says which is its program
        ByHand { name: "My Gwent".into(), exe: gog.to_string_lossy().into() },
        ByHand { name: "Not there".into(), exe: disk.at("none.exe").to_string_lossy().into() },
        ByHand { name: "Relative".into(), exe: "a.exe".into() },
    ];
    let games = find(&places);
    assert_eq!(names(&games), ["Emu", "Gone", "Gwent"]);
    assert_eq!((games[0].by_hand, games[2].by_hand, games[2].store), (true, false, Store::Gog));
    assert_eq!((&games[1].exe, &games[2].exe), (&None, &Some(gog)));
    let ids: std::collections::HashSet<_> = games.iter().map(|game| &game.id).collect();
    assert_eq!(ids.len(), 3);
}

#[test]
fn chooses_the_program_of_a_game() {
    let disk = Disk::new();
    disk.file("Game/setup.exe", &"x".repeat(900));
    disk.file("Game/UnityCrashHandler64.exe", &"x".repeat(800));
    disk.file("Game/launcher.exe", "xx");
    let right = disk.file("Game/bin/x64/game.exe", &"x".repeat(500));
    disk.file("Game/a/b/c/d/deep.exe", &"x".repeat(5000));
    assert_eq!(main_exe(&disk.at("Game"), &disk.at("Windows")), Some(right));
    assert_eq!(main_exe(&disk.at("none"), &disk.at("Windows")), None);
}

#[test]
fn a_program_of_windows_is_not_a_game() {
    let disk = Disk::new();
    let windows = disk.at("Windows");
    let game = disk.file("Game/game.exe", "x");
    let system = disk.file("Windows/System32/cmd.exe", "x");
    assert!(is_game_exe(&game, &windows));
    assert!(!is_game_exe(&system, &windows));
    assert!(!is_game_exe(Path::new(&system.to_string_lossy().to_uppercase()), &windows));
    let around = disk.at("Game").join("..").join("Windows").join("System32").join("cmd.exe");
    for wrong in [
        around,
        disk.at("Game/none.exe"),
        disk.at("Game"),
        "game.exe".into(),
        r"\\server\game.exe".into(),
        PathBuf::new(),
    ] {
        assert!(!is_game_exe(&wrong, &windows), "{wrong:?}");
    }
}

#[test]
fn keeps_the_list_of_the_ones_added_by_hand() {
    let disk = Disk::new();
    let file = disk.at("data/games.json");
    assert_eq!(read_by_hand(&file), Some(vec![]));
    let games = vec![ByHand { name: "Ñu".into(), exe: r"C:\a.exe".into() }];
    save_by_hand(&file, &games).unwrap();
    assert_eq!(read_by_hand(&file), Some(games));
    // the one that 2.9 writes, with its mark at the start, and with an entry that is broken
    disk.file(
        "data/old.json",
        "\u{feff}[{\"Name\":\"A\",\"Exe\":\"C:\\\\a.exe\"},{\"Name\":\"B\"}]",
    );
    assert_eq!(read_by_hand(&disk.at("data/old.json")).unwrap().len(), 1);
    // PowerShell writes a list of one as the one
    disk.file("data/one.json", "{\"Name\":\"A\",\"Exe\":\"C:\\\\a.exe\"}");
    assert_eq!(read_by_hand(&disk.at("data/one.json")).unwrap().len(), 1);
    // one that cannot be read is not the same as an empty one: nobody must write over it
    disk.file("data/bad.json", "[{");
    assert_eq!(read_by_hand(&disk.at("data/bad.json")), None);
}

/// Windows finds the settings of a program by the text of its path, and there is no `/` in it.
#[test]
fn a_path_is_written_as_windows_writes_it() {
    let disk = Disk::new();
    disk.manifest("Steam", 1, "One", "One");
    disk.file("Steam/steamapps/common/One/one.exe", "program");
    let folder = disk.at("Fort").to_string_lossy().replace('\\', "/");
    disk.file("Fort/Binaries/fort.exe", "program");
    disk.file(
        "Epic/f.item",
        &format!(r#"{{"DisplayName":"Fort","AppName":"F","MainGameAppName":"F","InstallLocation":"{folder}","LaunchExecutable":"Binaries/fort.exe"}}"#),
    );
    let hand = disk.file("Hand/hand.exe", "program").to_string_lossy().replace('\\', "/");
    let by_hand = vec![ByHand { name: "Hand".into(), exe: hand }];
    let games = find(&Places { by_hand, ..disk.places() });
    assert_eq!(names(&games), ["Fort", "Hand", "One"]);
    for game in &games {
        let windows = disk.at("Windows");
        let exe = game.exe.clone().or_else(|| main_exe(game.folder.as_ref()?, &windows)).unwrap();
        assert!(!exe.to_string_lossy().contains('/'), "{}", exe.display());
    }
}

#[test]
fn knows_when_a_game_was_played() {
    let disk = Disk::new();
    let text = |id: u32, more: &str| {
        format!("\"appid\" \"{id}\" \"name\" \"G{id}\" \"installdir\" \"G\" {more}")
    };
    disk.file("Steam/steamapps/appmanifest_1.acf", &text(1, "\"LastPlayed\" \"1766000000\""));
    disk.file("Steam/steamapps/appmanifest_2.acf", &text(2, "\"LastPlayed\" \"soon\""));
    disk.file("Steam/steamapps/appmanifest_3.acf", &text(3, ""));
    let played: Vec<u64> = find(&disk.places()).iter().map(|game| game.played).collect();
    assert_eq!(played, [1_766_000_000, 0, 0]);
}
