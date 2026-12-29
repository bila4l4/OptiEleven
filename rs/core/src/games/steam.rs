//! The store of Steam: its addresses and its answers. The network is not here. What it answers is data of others: it is
//! cleaned and cut, and an address that comes in it is used only if it is one of its pictures.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::answer::Asks;
use super::requirements::{clean, is_invisible, read, split};

const API: &str = "https://store.steampowered.com/api/";
const PICTURES: [&str; 3] = ["akamai", "fastly", "cloudflare"];

/// As it goes in an address. None: nothing to search, or too long to be the name of a game.
pub(super) fn encoded(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 100 {
        return None;
    }
    let mut term = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                term.push(byte.into())
            }
            _ => term.push_str(&format!("%{byte:02X}")),
        }
    }
    Some(term)
}

pub fn search_url(text: &str) -> Option<String> {
    Some(format!("{API}storesearch/?term={}&l=english&cc=US", encoded(text)?))
}

/// In English, because the requirements are read in English in every PC.
pub fn details_url(id: u32) -> String {
    format!("{API}appdetails?appids={id}&l=english&cc=US&filters=basic")
}

/// The page that the browser opens.
pub fn store_url(id: u32) -> String {
    format!("https://store.steampowered.com/app/{id}/")
}

fn picture_url(id: u32, name: &str) -> String {
    format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{id}/{name}")
}

/// Standing, 600 × 900. Some new games do not have it here.
pub fn cover_url(id: u32) -> String {
    picture_url(id, "library_600x900.jpg")
}

/// Lying, for the top of the page of the game.
pub fn wide_url(id: u32) -> String {
    picture_url(id, "library_hero.jpg")
}

fn is_picture(url: &str) -> bool {
    PICTURES.iter().any(|name| {
        url.starts_with(&format!(
            "https://shared.{name}.steamstatic.com/store_item_assets/steam/apps/"
        ))
    }) && is_plain(url)
}

pub(super) fn is_plain(url: &str) -> bool {
    url.len() < 1000
        && !url.contains("..")
        && url.chars().all(|c| c.is_ascii_alphanumeric() || "-_.~%/?=&:".contains(c))
}

/// The only addresses that this program asks for.
pub fn is_allowed(url: &str) -> bool {
    (url.starts_with(API) && is_plain(url)) || is_picture(url)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub id: u32,
    pub name: String,
    /// A small one, for when there is no cover.
    pub picture: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Details {
    pub name: String,
    pub picture: Option<String>,
    /// What it asks for, as text, to show it whole.
    pub min: String,
    pub rec: String,
}

impl Details {
    pub fn asks(&self) -> Asks {
        Asks { min: read(&self.min), rec: (!self.rec.is_empty()).then(|| read(&self.rec)) }
    }
}

/// One line without what is not seen.
pub fn name(text: &str) -> String {
    let text: String = text.chars().filter(|c| !is_invisible(*c)).collect();
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect();
    words.join(" ").chars().take(120).collect()
}

fn picture(value: &Value) -> Option<String> {
    value.as_str().filter(|url| is_picture(url)).map(Into::into)
}

/// None: the answer is not what it should be.
pub fn read_search(json: &str) -> Option<Vec<Found>> {
    let answer: Value = serde_json::from_str(json).ok()?;
    let game = |item: &Value| {
        let id = u32::try_from(item.get("id")?.as_u64()?).ok()?;
        let name = name(item.get("name")?.as_str()?);
        let picture = item.get("tiny_image").and_then(picture);
        (id > 0 && !name.is_empty()).then_some(Found { id, name, picture })
    };
    Some(answer.get("items")?.as_array()?.iter().filter_map(game).take(8).collect())
}

/// None: the store does not know this game, or does not sell it here.
pub fn read_details(json: &str, id: u32) -> Option<Details> {
    let answer: Value = serde_json::from_str(json).ok()?;
    let game = answer.get(id.to_string())?;
    if game.get("success")?.as_bool() != Some(true) {
        return None;
    }
    let data = game.get("data")?;
    let text = |which: &str| {
        let html =
            data.get("pc_requirements").and_then(|all| all.get(which)).and_then(Value::as_str);
        clean(html.unwrap_or_default())
    };
    let (min, inside) = split(&text("minimum"));
    // the recommended has its own title, which leaves the other half empty
    let (other, own) = split(&text("recommended"));
    let rec = [own, other, inside].into_iter().find(|text| !text.is_empty()).unwrap_or_default();
    Some(Details {
        name: name(data.get("name")?.as_str()?),
        picture: data.get("header_image").and_then(picture),
        min,
        rec,
    })
}
