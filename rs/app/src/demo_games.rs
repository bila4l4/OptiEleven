//! The games of `--demo`: a made-up Steam on a temporary folder, with real games in it. Their covers come from the network
//! as in the real program; without it, and in the tests, they are painted here.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use optieleven_core::fake::FakeSystem;
use optieleven_core::games::answer::Pc;
use optieleven_core::games::library::Places;
use serde::Deserialize;
use serde_json::json;
use tempfile::TempDir;

use crate::net::{self, NetError};
use crate::picture::painted_jpeg;
use crate::shelf::{Asker, Shelf};

/// A real game with what its studio asks for, as Steam says it. Only that it is in this PC is made up.
#[derive(Deserialize)]
struct Real {
    id: u32,
    name: String,
    /// The bigger, the later. 0: it is not in this PC, only in the store.
    played: u64,
    min: String,
    rec: String,
}

fn games() -> Vec<Real> {
    serde_json::from_str(include_str!("demo_games.json")).expect("the tests read it")
}

/// Of the sky, of the ground and of the light, for when there is no network.
const COLORS: [[[u8; 3]; 3]; 8] = [
    [[18, 78, 120], [6, 28, 48], [250, 214, 150]],
    [[96, 42, 92], [28, 12, 40], [255, 170, 110]],
    [[60, 100, 74], [14, 34, 26], [226, 240, 190]],
    [[16, 18, 44], [60, 24, 84], [190, 220, 255]],
    [[168, 82, 36], [74, 30, 16], [255, 226, 160]],
    [[104, 168, 190], [40, 84, 92], [255, 244, 190]],
    [[146, 24, 38], [52, 8, 18], [255, 190, 170]],
    [[150, 156, 166], [58, 64, 74], [255, 255, 255]],
];

/// A light over two lines of hills. `at`: the place of the game in the list, so that two together do not look the same.
fn paint(at: usize, id: u32, width: u32, height: u32) -> Vec<u8> {
    let [sky, ground, light] = COLORS[at % COLORS.len()].map(|color| color.map(f64::from));
    let (wide, high) = (f64::from(width), f64::from(height));
    let turn = f64::from(id % 17);
    let mix = |a: [f64; 3], b: [f64; 3], part: f64| {
        let part = part.clamp(0.0, 1.0);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * part)
    };
    let color = |x: u32, y: u32| {
        let (x, y) = (f64::from(x) / wide, f64::from(y) / high);
        let hill = |level: f64, wave: f64| {
            level + 0.06 * (x * wave + turn).sin() + 0.03 * (x * wave * 2.7).cos()
        };
        // round also in a wide picture
        let (away_x, away_y) =
            ((x - 0.62) * wide / high.max(wide), (y - 0.36) * high / high.max(wide));
        let away = away_x.hypot(away_y);
        let point = if y > hill(0.8, 5.0) {
            ground
        } else if y > hill(0.64, 3.4) {
            mix(sky, ground, 0.62)
        } else if away < 0.09 {
            light
        } else {
            mix(mix(sky, light, y * 0.7), light, 0.5 - away * 2.2)
        };
        point.map(|part| part as u8)
    };
    painted_jpeg(width, height, color).unwrap_or_default()
}

fn write(file: &Path, bytes: &[u8]) {
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = std::fs::write(file, bytes);
}

/// The folder has to live as long as the shelf.
pub fn shelf(folder: &Arc<TempDir>) -> Shelf {
    let steam = folder.path().join("Steam");
    for game in games().iter().filter(|game| game.played > 0) {
        let (id, name) = (game.id, game.name.replace(':', ""));
        let text = format!(
            "\"appid\" \"{id}\" \"name\" \"{name}\" \"installdir\" \"{name}\" \"LastPlayed\" \"{}\"",
            game.played
        );
        write(&steam.join(format!("steamapps/appmanifest_{id}.acf")), text.as_bytes());
        write(&steam.join(format!("steamapps/common/{name}/{name}.exe")), b"made up");
    }
    // one of another store
    let epic = folder.path().join("Epic");
    let place = folder.path().join("Fortnite");
    write(&place.join("Fortnite.exe"), b"made up");
    let item = json!({"DisplayName": "Fortnite", "AppName": "Fortnite", "InstallLocation": place, "LaunchExecutable": "Fortnite.exe"});
    write(&epic.join("fortnite.item"), item.to_string().as_bytes());
    let kept = folder.clone();
    Shelf {
        sys: Box::new(FakeSystem::default()),
        pc: Box::new(|| {
            let pc = Pc {
                gpu: "NVIDIA GeForce GTX 1660 SUPER".into(),
                vram: Some(6 << 30),
                cpu: "12th Gen Intel(R) Core(TM) i5-12400F".into(),
                ram: 16 << 30,
                windows: 11,
            };
            (pc, Some(96 << 30))
        }),
        places: Box::new(move |_, by_hand| Places {
            steam: Some(kept.path().join("Steam")),
            epic: epic.clone(),
            by_hand,
            windows: r"C:\Windows".into(),
            ..Places::default()
        }),
        pick: Box::new(|| None),
        browse: Box::new(|_| {}),
        user: Some(folder.path().join("user")),
        secure: None,
    }
}

/// Without a pace it does not go to the network. With `OPTIELEVEN_DRAWN` neither: the covers of the pictures of the website are
/// ours, not the ones of the games.
pub fn asker(pace: Duration) -> Asker {
    let games = games();
    let drawn = std::env::var_os("OPTIELEVEN_DRAWN").is_some();
    let get = move |url: &str, most: usize| {
        std::thread::sleep(pace / 4);
        let is_store = url.contains("store.steampowered.com");
        if !is_store
            && !pace.is_zero()
            && !drawn
            && let Ok(picture) = net::get(url, most)
        {
            return Ok(picture);
        }
        if url.contains("storesearch") {
            let found =
                games.iter().filter(|game| url.to_lowercase().contains(&first_word(&game.name)));
            let found =
                found.map(|game| json!({"id": game.id, "name": game.name})).collect::<Vec<_>>();
            return Ok(json!({ "items": found }).to_string().into_bytes());
        }
        let found = games.iter().enumerate().find(|(_, game)| {
            url.contains(&format!("/{}/", game.id)) || url.contains(&format!("={}&", game.id))
        });
        let (at, game) = found.ok_or(NetError::Missing)?;
        if is_store {
            let asks = json!({"minimum": game.min, "recommended": game.rec});
            let data = json!({"name": game.name, "pc_requirements": asks});
            let answer = json!({ game.id.to_string(): {"success": true, "data": data} });
            return Ok(answer.to_string().into_bytes());
        }
        let wide = url.contains("hero");
        Ok(if wide { paint(at, game.id, 1452, 330) } else { paint(at, game.id, 240, 360) })
    };
    Asker::new(Box::new(get), None, Duration::ZERO)
}

fn first_word(name: &str) -> String {
    let word = name.split(' ').next().unwrap_or(name).to_lowercase();
    word.chars().filter(char::is_ascii).collect()
}
