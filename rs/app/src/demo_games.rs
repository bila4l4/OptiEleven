//! Made-up games for `--demo`: a Steam on a temporary folder and a store without network. Their covers are painted here.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use optieleven_core::fake::FakeSystem;
use optieleven_core::games::answer::Pc;
use optieleven_core::games::library::Places;
use serde_json::json;
use tempfile::TempDir;

use crate::net::NetError;
use crate::picture::painted_jpeg;
use crate::shelf::{Asker, Shelf};

struct MadeUp {
    id: u32,
    name: &'static str,
    /// Of the sky, of the ground and of the light.
    colors: [[u8; 3]; 3],
    min: &'static str,
    rec: &'static str,
    /// In this PC. The others are only in the store.
    here: bool,
}

const fn made_up(
    (id, name, here): (u32, &'static str, bool),
    colors: [[u8; 3]; 3],
    [min, rec]: [&'static str; 2],
) -> MadeUp {
    MadeUp { id, name, colors, min, rec, here }
}

const LIGHT: [&str; 2] = [
    "<strong>Processor:</strong> Intel Core i3-2100<br><strong>Memory:</strong> 4 GB RAM<br><strong>Graphics:</strong> NVIDIA GeForce GTX 650<br><strong>Storage:</strong> 2 GB available space",
    "<strong>Processor:</strong> Intel Core i5-3470<br><strong>Memory:</strong> 8 GB RAM<br><strong>Graphics:</strong> NVIDIA GeForce GTX 750 Ti",
];
const MIDDLE: [&str; 2] = [
    "<strong>OS:</strong> Windows 10 64-bit<br><strong>Processor:</strong> Intel Core i5-8400 or AMD Ryzen 5 2600<br><strong>Memory:</strong> 8 GB RAM<br><strong>Graphics:</strong> NVIDIA GeForce GTX 1060 6GB or AMD Radeon RX 580<br><strong>Storage:</strong> 70 GB available space",
    "<strong>OS:</strong> Windows 10 64-bit<br><strong>Processor:</strong> Intel Core i7-8700K or AMD Ryzen 5 3600<br><strong>Memory:</strong> 16 GB RAM<br><strong>Graphics:</strong> NVIDIA GeForce RTX 2070 or AMD Radeon RX 5700 XT",
];
const HEAVY: [&str; 2] = [
    "<strong>OS:</strong> Windows 10 64-bit<br><strong>Processor:</strong> Intel Core i5-10600 or AMD Ryzen 5 3600<br><strong>Memory:</strong> 16 GB RAM<br><strong>Graphics:</strong> NVIDIA GeForce RTX 2070 or AMD Radeon RX 5700 XT<br><strong>Storage:</strong> 120 GB available space",
    "<strong>OS:</strong> Windows 11<br><strong>Processor:</strong> Intel Core i7-12700K or AMD Ryzen 7 7700X<br><strong>Memory:</strong> 32 GB RAM<br><strong>Graphics:</strong> NVIDIA GeForce RTX 4080 or AMD Radeon RX 7900 XT",
];
const TOO_MUCH: [&str; 2] = [
    "<strong>OS:</strong> Windows 11<br><strong>Processor:</strong> Intel Core i7-12700K<br><strong>Memory:</strong> 32 GB RAM<br><strong>Graphics:</strong> NVIDIA GeForce RTX 4080<br><strong>Storage:</strong> 150 GB available space",
    "",
];

const GAMES: [MadeUp; 12] = [
    made_up((9001, "Marea Alta", true), [[18, 78, 120], [6, 28, 48], [250, 214, 150]], MIDDLE),
    made_up((9002, "Último Faro", true), [[96, 42, 92], [28, 12, 40], [255, 170, 110]], HEAVY),
    made_up(
        (9003, "Granja del Norte", true),
        [[120, 190, 210], [54, 110, 60], [255, 244, 190]],
        LIGHT,
    ),
    made_up((9004, "Órbita Rota", true), [[16, 18, 44], [60, 24, 84], [190, 220, 255]], HEAVY),
    made_up((9005, "Rally Ceniza", true), [[196, 96, 44], [70, 34, 22], [255, 226, 160]], MIDDLE),
    made_up(
        (9006, "Reino de Sal", true),
        [[180, 186, 190], [90, 96, 110], [255, 255, 255]],
        MIDDLE,
    ),
    made_up((9007, "Señal 9", true), [[14, 60, 56], [6, 20, 24], [120, 255, 200]], TOO_MUCH),
    made_up((9008, "Bosque Mudo", true), [[60, 100, 74], [14, 34, 26], [226, 240, 190]], LIGHT),
    made_up((9009, "Hora Cero", true), [[150, 24, 34], [34, 8, 14], [255, 190, 170]], HEAVY),
    made_up((9010, "Duna Roja", false), [[214, 120, 70], [120, 44, 28], [255, 236, 190]], HEAVY),
    made_up((9011, "Duna Dos", false), [[90, 120, 170], [40, 50, 90], [255, 220, 200]], MIDDLE),
    made_up((9012, "Tranvía", false), [[230, 180, 70], [90, 60, 40], [255, 250, 220]], LIGHT),
];

/// A light over two lines of hills.
fn paint(game: &MadeUp, width: u32, height: u32) -> Vec<u8> {
    let [sky, ground, light] = game.colors.map(|color| color.map(f64::from));
    let (wide, high) = (f64::from(width), f64::from(height));
    let turn = f64::from(game.id % 17);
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
    for game in GAMES.iter().filter(|game| game.here) {
        let (id, name) = (game.id, game.name);
        let text = format!(
            "\"appid\" \"{id}\" \"name\" \"{name}\" \"installdir\" \"{name}\" \"LastPlayed\" \"{}\"",
            id % 9001 * 7 % 11
        );
        write(&steam.join(format!("steamapps/appmanifest_{id}.acf")), text.as_bytes());
        write(&steam.join(format!("steamapps/common/{name}/{name}.exe")), b"made up");
        let pictures = steam.join(format!("appcache/librarycache/{id}"));
        write(&pictures.join("library_600x900.jpg"), &paint(game, 240, 360));
        write(&pictures.join("library_hero.jpg"), &paint(game, 1452, 330));
    }
    // one of another store, that has no cover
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
                gpu: "NVIDIA GeForce RTX 3060".into(),
                vram: Some(12 << 30),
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

pub fn asker(pace: Duration) -> Asker {
    let get = move |url: &str, _: usize| {
        std::thread::sleep(pace / 2);
        let game = GAMES.iter().find(|game| url.contains(&game.id.to_string()));
        if url.contains("storesearch") {
            let found =
                GAMES.iter().filter(|game| url.to_lowercase().contains(&first_word(game.name)));
            let found =
                found.map(|game| json!({"id": game.id, "name": game.name})).collect::<Vec<_>>();
            return Ok(json!({ "items": found }).to_string().into_bytes());
        }
        let game = game.ok_or(NetError::Missing)?;
        if url.contains("appdetails") {
            let asks = json!({"minimum": game.min, "recommended": game.rec});
            let data = json!({"name": game.name, "pc_requirements": asks});
            let answer = json!({ game.id.to_string(): {"success": true, "data": data} });
            return Ok(answer.to_string().into_bytes());
        }
        let wide = url.contains("hero");
        Ok(if wide { paint(game, 1452, 330) } else { paint(game, 240, 360) })
    };
    Asker::new(Box::new(get), None, Duration::ZERO)
}

fn first_word(name: &str) -> String {
    let word = name.split(' ').next().unwrap_or(name).to_lowercase();
    word.chars().filter(char::is_ascii).collect()
}
