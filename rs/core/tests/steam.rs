use optieleven_core::games::answer::{Pc, Quality, answer};
use optieleven_core::games::known::known;
use optieleven_core::games::parts::{cpus, gpus};
use optieleven_core::games::steam::*;

#[test]
fn makes_the_address_of_a_search() {
    assert_eq!(
        search_url("  Half Life & más ").unwrap(),
        "https://store.steampowered.com/api/storesearch/?term=Half%20Life%20%26%20m%C3%A1s&l=english&cc=US"
    );
    assert!(search_url("a#b?c=d/e").unwrap().contains("term=a%23b%3Fc%3Dd%2Fe&l="));
    assert!(search_url(&"a".repeat(100)).is_some());
    for wrong in ["", " \t\n ", &"a".repeat(101)] {
        assert_eq!(search_url(wrong), None);
    }
}

#[test]
fn makes_the_addresses_of_a_game() {
    assert_eq!(
        details_url(440),
        "https://store.steampowered.com/api/appdetails?appids=440&l=english&cc=US&filters=basic"
    );
    assert_eq!(store_url(440), "https://store.steampowered.com/app/440/");
    assert_eq!(
        cover_url(440),
        "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/440/library_600x900.jpg"
    );
    assert_eq!(
        wide_url(440),
        "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/440/library_hero.jpg"
    );
}

#[test]
fn only_goes_to_the_store_and_its_pictures() {
    for right in [search_url("portal").unwrap(), details_url(440), cover_url(440), wide_url(440)] {
        assert!(is_allowed(&right), "{right}");
    }
    assert!(is_allowed(
        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/1/a1b2/header.jpg?t=17"
    ));
    for wrong in [
        "http://store.steampowered.com/api/appdetails?appids=1",
        "https://evil.example/api/appdetails?appids=1",
        "https://store.steampowered.com.evil.example/api/x",
        "https://store.steampowered.com@evil.example/api/x",
        "https://store.steampowered.com/api/x@evil.example",
        "https://evil.example/?u=https://store.steampowered.com/api/",
        "HTTPS://store.steampowered.com/api/x",
        "https://store.steampowered.com/api/x y",
        "https://store.steampowered.com/api/x\"y",
        "https://store.steampowered.com/api/../login",
        "https://store.steampowered.com/app/440/",
        "https://evil.steamstatic.com/store_item_assets/steam/apps/1/header.jpg",
        "https://shared.akamai.steamstatic.com/other/1.jpg",
        "https://shared.akamai.steamstatic.com:8080/store_item_assets/steam/apps/1/header.jpg",
        "",
    ] {
        assert!(!is_allowed(wrong), "{wrong}");
    }
}

#[test]
fn reads_what_it_finds() {
    assert_eq!(read_search(r#"{"total":0,"items":[]}"#), Some(vec![]));
    let ten: Vec<String> = (1..=10)
        .map(|i| format!(r#"{{"type":"app","name":"Juego {i}","id":{}}}"#, 100 + i))
        .collect();
    let found = read_search(&format!(r#"{{"items":[{}]}}"#, ten.join(","))).unwrap();
    assert_eq!((found.len(), found[0].id, found[0].name.as_str()), (8, 101, "Juego 1"));
    let long = "n".repeat(300);
    let strange = format!(
        r#"{{"items":[{{"name":"Bad","id":"12a"}},{{"name":"","id":5}},{{"name":"x","id":-5}},7,{{"name":"{long}","id":7}},{{"id":8,"name":"Ga\u202eme\u200b\n2","tiny_image":"https://evil.example/a.jpg"}},{{"id":9,"name":"C","tiny_image":"https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/9/ab/capsule.jpg?t=1"}}]}}"#
    );
    let found = read_search(&strange).unwrap();
    assert_eq!(found.iter().map(|game| game.id).collect::<Vec<_>>(), [7, 8, 9]);
    assert_eq!(found[0].name.chars().count(), 120);
    assert_eq!((found[1].name.as_str(), &found[1].picture), ("Game 2", &None));
    assert!(found[2].picture.is_some());
    assert_eq!(read_search("<html>"), None);
}

#[test]
fn reads_a_game() {
    let min = "<strong>Minimum:</strong><br><ul><li>Memory: 8 GB RAM</li></ul>";
    let rec = "<strong>Recommended:</strong><br><ul><li>Memory: 16 GB RAM</li></ul>";
    let game = |requirements: &str| {
        read_details(
            &format!(
                r#"{{"440":{{"success":true,"data":{{"name":"Juego","header_image":"https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/440/x/header.jpg","pc_requirements":{requirements}}}}}}}"#
            ),
            440,
        )
    };
    let both = game(&format!(r#"{{"minimum":"{min}","recommended":"{rec}"}}"#)).unwrap();
    assert_eq!((both.name.as_str(), both.picture.is_some()), ("Juego", true));
    assert_eq!((both.min.as_str(), both.rec.as_str()), ("Memory: 8 GB RAM", "Memory: 16 GB RAM"));
    let asks = both.asks();
    assert_eq!((asks.min.ram, asks.rec.unwrap().ram), (Some(8 << 30), Some(16 << 30)));
    // both in the same block
    let one = game(&format!(r#"{{"minimum":"{min}{rec}"}}"#)).unwrap();
    assert_eq!((one.min.as_str(), one.rec.as_str()), ("Memory: 8 GB RAM", "Memory: 16 GB RAM"));
    // Steam writes an empty list when there are none
    let none = game("[]").unwrap();
    assert_eq!((none.min.as_str(), none.asks().rec), ("", None));
    assert_eq!(read_details(r#"{"440":{"success":false}}"#, 440), None);
    assert_eq!(read_details(r#"{"10":{"success":true,"data":{"name":"Other"}}}"#, 440), None);
    assert_eq!(read_details("null", 440), None);
}

#[test]
fn knows_the_games_that_are_not_on_steam() {
    let games = known();
    let names: Vec<&str> = games.iter().map(|game| game.name.as_str()).collect();
    assert_eq!(
        names,
        ["Fortnite", "Valorant", "League of Legends", "Minecraft: Java Edition", "Roblox"]
    );
    let makers = [
        "https://www.epicgames.com/",
        "https://playvalorant.com/",
        "https://support.riotgames.com/",
        "https://www.minecraft.net/",
        "https://en.help.roblox.com/",
    ];
    for (game, maker) in games.iter().zip(makers) {
        assert!(game.link.starts_with(maker), "{}", game.link);
        let asks = game.asks();
        let rec = asks.rec.expect(&game.name);
        assert!(!gpus(rec.gpu.as_deref().unwrap()).is_empty(), "{}", game.name);
        assert!(!cpus(asks.min.cpu.as_deref().unwrap()).is_empty(), "{}", game.name);
        assert!(asks.min.ram.is_some() && asks.min.windows.is_some(), "{}", game.name);
    }
    // a good PC runs them all, and the graphics inside a processor of 2022 run them all too
    let good = Pc {
        gpu: "NVIDIA GeForce RTX 4070".into(),
        vram: Some(12 << 30),
        cpu: "AMD Ryzen 7 7800X3D".into(),
        ram: 32 << 30,
        windows: 11,
    };
    let laptop = Pc {
        gpu: "AMD Radeon(TM) Graphics".into(),
        vram: Some(1 << 29),
        cpu: "AMD Ryzen 5 PRO 6650U with Radeon Graphics".into(),
        ram: 16 << 30,
        windows: 11,
    };
    for game in &games {
        assert_eq!(answer(&good, &game.asks()).quality, Some(Quality::VeryHigh), "{}", game.name);
        assert!(answer(&laptop, &game.asks()).quality >= Some(Quality::Low), "{}", game.name);
    }
}
