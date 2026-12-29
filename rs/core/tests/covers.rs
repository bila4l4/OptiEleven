//! The pictures of the games that Steam does not have.

use optieleven_core::games::covers::{
    Art, is_allowed, read_names, read_release, url_of_name, url_of_steam,
};

const HASH: &str = "81b3b32096f368d1477ed6eb62fd212a55b571a696a76af1a6854b826746f209";

fn picture(hash: &str) -> String {
    format!(
        r#"{{"url_format":"https:\/\/images.gog.com\/{hash}{{formatter}}.{{ext}}?namespace=gamesdb"}}"#
    )
}

fn game(name: &str, cover: &str, wide: &str) -> String {
    format!(
        r#"{{"title":{{"*":"{name}","en-US":"{name}"}},"vertical_cover":{cover},"background":{wide}}}"#
    )
}

fn cover(hash: &str) -> String {
    format!("https://images.gog.com/{hash}_glx_vertical_cover.jpg?namespace=gamesdb")
}

fn wide(hash: &str) -> String {
    format!("https://images.gog.com/{hash}_glx_bg_top_padding_7.jpg?namespace=gamesdb")
}

#[test]
fn asks_by_number_or_by_name() {
    assert_eq!(url_of_steam(730), "https://gamesdb.gog.com/platforms/steam/external_releases/730");
    let url = url_of_name("Señal & 9").unwrap();
    assert_eq!(url, "https://gamesdb.gog.com/games?title=Se%C3%B1al%20%26%209");
    assert_eq!(url_of_name("  "), None);
}

#[test]
fn takes_the_game_with_the_same_name_and_with_a_cover() {
    let own = picture(HASH);
    let other = picture(&"b".repeat(64));
    let all = [
        game("Fortnite: Chapter 2", &other, &other),
        game("Fortnite", "null", "null"),
        game("FORTNITE®", &own, &own),
    ];
    let json = format!(r#"{{"items":[{}]}}"#, all.join(","));
    let found = Art { cover: Some(cover(HASH)), wide: Some(wide(HASH)) };
    assert_eq!(read_names(&json, "Fortnite"), Some(found));
    assert_eq!(read_names(&json, "Fort"), None);
    assert_eq!(read_names("no", "Fortnite"), None);
}

#[test]
fn a_release_has_its_game_inside() {
    let json = format!(r#"{{"title":{{}},"game":{}}}"#, game("X", &picture(HASH), "null"));
    assert_eq!(read_release(&json), Some(Art { cover: Some(cover(HASH)), wide: None }));
    assert_eq!(read_release(r#"{"error":"not_found"}"#), None);
}

#[test]
fn only_its_own_pictures_are_asked_for() {
    for wrong in [
        "http://images.gog.com/aa.jpg",
        "https://images.gog.com.example/aa.jpg",
        "https://images.gog.com/../aa.jpg",
        "https://gamesdb.gog.com/other",
        "https://gamesdb.gog.com/games?title=a b",
    ] {
        assert!(!is_allowed(wrong), "{wrong}");
    }
    let odd =
        r#"{"game":{"vertical_cover":{"url_format":"https://example.com/a{formatter}.{ext}"}}}"#;
    assert_eq!(read_release(odd), None);
    let odd = r#"{"game":{"vertical_cover":{"url_format":"https://images.gog.com/a/../b{formatter}.{ext}"}}}"#;
    assert_eq!(read_release(odd), None);
    for right in [cover(HASH), wide(HASH), url_of_steam(1), url_of_name("a b").unwrap()] {
        assert!(is_allowed(&right), "{right}");
    }
}
