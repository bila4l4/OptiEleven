//! The pictures of the games that Steam does not sell, or that it keeps in another place: the public list of games of GOG,
//! which knows the ones of every store. The network is not here. What it answers is data of others: only the name of a
//! picture is taken from it, and the address is written here.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::steam::{encoded, is_plain};

const LIST: &str = "https://gamesdb.gog.com/";
const PICTURES: &str = "https://images.gog.com/";
const COVER: &str = "_glx_vertical_cover.jpg?namespace=gamesdb";
const WIDE: &str = "_glx_bg_top_padding_7.jpg?namespace=gamesdb";

/// The addresses of the pictures of one game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Art {
    pub cover: Option<String>,
    pub wide: Option<String>,
}

pub fn url_of_steam(id: u32) -> String {
    format!("{LIST}platforms/steam/external_releases/{id}")
}

/// None: nothing to search, or too long to be the name of a game.
pub fn url_of_name(name: &str) -> Option<String> {
    Some(format!("{LIST}games?title={}", encoded(name)?))
}

/// The only addresses of this list that the program asks for.
pub fn is_allowed(url: &str) -> bool {
    let picture = url.strip_prefix(PICTURES).and_then(|rest| rest.split_once("_glx_"));
    let is_picture = picture.is_some_and(|(name, end)| {
        is_name(name) && [COVER, WIDE].iter().any(|known| known[5..] == *end)
    });
    let asks = ["platforms/steam/external_releases/", "games?title="];
    let is_question =
        url.strip_prefix(LIST).is_some_and(|rest| asks.iter().any(|ask| rest.starts_with(ask)));
    is_picture || (is_question && is_plain(url))
}

fn is_name(name: &str) -> bool {
    (32..=128).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn art(game: &Value) -> Option<Art> {
    let picture = |which: &str, end: &str| {
        let format = game.get(which)?.get("url_format")?.as_str()?;
        let name = format.strip_prefix(PICTURES)?.split('{').next().filter(|name| is_name(name))?;
        Some(format!("{PICTURES}{name}{end}"))
    };
    let art = Art { cover: picture("vertical_cover", COVER), wide: picture("background", WIDE) };
    (art != Art::default()).then_some(art)
}

/// What it says of a number of Steam.
pub fn read_release(json: &str) -> Option<Art> {
    art(serde_json::from_str::<Value>(json).ok()?.get("game")?)
}

/// What it says of a name: many games and additions. Only the one that is called the same counts.
pub fn read_names(json: &str, name: &str) -> Option<Art> {
    let answer: Value = serde_json::from_str(json).ok()?;
    let wanted = bare(name);
    let is_it = |game: &&Value| {
        let titles = game.get("title").and_then(Value::as_object);
        titles.is_some_and(|all| all.values().filter_map(Value::as_str).any(|t| bare(t) == wanted))
    };
    // the first one is the most known, but it may be an old one without pictures
    let mut same = answer.get("items")?.as_array()?.iter().filter(is_it).filter_map(art);
    same.find(|art| art.cover.is_some())
}

/// Only letters and numbers: the stores do not agree on the signs.
fn bare(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
