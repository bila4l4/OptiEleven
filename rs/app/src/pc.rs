//! The pieces of the PC that are looked at, what each one is in few words, and the ring with how they are.

use std::f64::consts::TAU;
use std::fmt::Write;

use optieleven_core::check::facts::{Disk, Facts, GB};
use optieleven_core::check::rules::Part;
use optieleven_core::size::size;
use optieleven_core::words::Words;

/// In the order in which they are read, which never changes: a piece does not move when its light comes on.
pub fn pieces(disks: &[Disk]) -> Vec<Part> {
    let mut disks: Vec<_> = disks.iter().collect();
    disks.sort_by_key(|disk| (!disk.windows, disk.number));
    let mut all = vec![Part::Cpu, Part::Ram, Part::Gpu];
    if disks.is_empty() {
        all.push(Part::Disk(0));
    }
    all.extend(disks.into_iter().map(|disk| Part::Disk(disk.number)));
    all.extend([Part::Screen, Part::Windows]);
    all
}

/// The model of a processor or of a card, without the words that all of them have.
fn short(name: &str) -> String {
    const MARKS: [&str; 4] = ["(R)", "(TM)", "(r)", "(tm)"];
    const MAKERS: [&str; 4] = ["NVIDIA GeForce ", "AMD Radeon ", "AMD ", "Intel "];
    // what comes after the model: its speed, the card that is inside it, or its number of factory
    const ENDS: [&str; 4] = [" CPU @", " with ", " w/ ", " - "];
    let full = MARKS.iter().fold(name.to_string(), |name, mark| name.replace(mark, ""));
    let clean = MAKERS.iter().fold(full.clone(), |name, maker| name.replace(maker, ""));
    // "AMD Radeon Graphics": without who makes it, nothing is left
    let clean = if clean.trim() == "Graphics" { full } else { clean };
    let clean =
        ENDS.iter().fold(clean.as_str(), |name, end| name.split(end).next().unwrap_or(name));
    // "12th Gen Intel Core i5-12400F", "Ryzen 7 7800X3D 8-Core Processor"
    let clean = clean.split_once("th Gen ").map_or(clean, |(_, rest)| rest);
    let words = clean.split_whitespace();
    let words = words.take_while(|word| !word.ends_with("-Core") && *word != "Processor");
    words.collect::<Vec<_>>().join(" ")
}

/// What a piece is, to put it under its name. `None`: Windows has not said it.
pub fn about(facts: &Facts, part: Part, words: &Words) -> Option<String> {
    let text = match part {
        Part::Cpu => short(facts.cpu.as_ref()?),
        Part::Ram => {
            let unit = if words.language() == "fr" { "Go" } else { "GB" };
            format!("{} {unit}", facts.ram.as_ref()?.bytes.div_ceil(GB))
        }
        Part::Gpu => {
            let cards = facts.cards.as_ref()?;
            short(&cards.iter().find(|card| card.own).or(cards.first())?.name)
        }
        Part::Disk(number) => {
            let disk = facts.disks.iter().flatten().find(|disk| disk.number == number)?;
            if disk.volumes.is_empty() {
                size(disk.size, words.language())
            } else {
                let free = disk.volumes.iter().map(|volume| volume.free).sum();
                words.with("{0} libres", &[&size(free, words.language())])
            }
        }
        Part::Screen => {
            let screens = facts.screens.iter().flatten().filter(|screen| screen.hz > 1);
            let screen = screens.max_by_key(|screen| screen.main)?;
            format!("{}×{}, {} Hz", screen.width, screen.height, screen.hz)
        }
        Part::Windows => format!("11 {}", facts.windows.as_ref()?.name),
    };
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

/// A ring with a piece for each amount, as long as it. The ones that are zero are not there.
pub fn ring(amounts: &[(usize, &str)]) -> String {
    const MIDDLE: f64 = 50.0;
    const FAR: f64 = 43.0;
    /// Between two pieces, in parts of the turn.
    const SPACE: f64 = 0.014;
    let all: usize = amounts.iter().map(|(amount, _)| amount).sum();
    let amounts: Vec<_> = amounts.iter().filter(|(amount, _)| *amount > 0).collect();
    let mut svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" fill="none" stroke-width="11">"#
        .to_string();
    if let [(_, ink)] = amounts[..] {
        // an arc that ends where it starts is not drawn
        _ = write!(svg, r#"<circle cx="50" cy="50" r="{FAR}" stroke="{ink}"/>"#);
    } else {
        let at = |turn: f64| {
            let turn = (turn - 0.25) * TAU;
            (MIDDLE + turn.cos() * FAR, MIDDLE + turn.sin() * FAR)
        };
        let mut from = 0.0;
        for (amount, ink) in amounts {
            let to = from + *amount as f64 / all as f64;
            let ((x1, y1), (x2, y2)) = (at(from + SPACE / 2.0), at(to - SPACE / 2.0));
            let large = u8::from(to - from - SPACE > 0.5);
            _ = write!(
                svg,
                r#"<path d="M{x1:.2} {y1:.2}A{FAR} {FAR} 0 {large} 1 {x2:.2} {y2:.2}" stroke="{ink}"/>"#
            );
            from = to;
        }
    }
    svg + "</svg>"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "demo")]
    use crate::demo_check;

    #[cfg(feature = "demo")]
    #[test]
    fn the_first_disk_is_the_one_of_windows() {
        let mut disks = demo_check::facts().disks.unwrap();
        disks[0].windows = false;
        disks[1].windows = true;
        let all = pieces(&disks);
        assert_eq!(all[3..5], [Part::Disk(1), Part::Disk(0)]);
        assert_eq!(pieces(&[]).len(), 6);
    }

    #[test]
    fn a_model_without_what_all_of_them_have() {
        for (name, wanted) in [
            ("AMD Ryzen 7 7800X3D 8-Core Processor", "Ryzen 7 7800X3D"),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "Core i7-9700K"),
            ("12th Gen Intel(R) Core(TM) i5-12400F", "Core i5-12400F"),
            ("Intel(R) Core(TM) Ultra 7 265K", "Core Ultra 7 265K"),
            ("NVIDIA GeForce RTX 4070", "RTX 4070"),
            ("AMD Radeon(TM) RX 7800 XT", "RX 7800 XT"),
            ("Intel(R) UHD Graphics 770", "UHD Graphics 770"),
            ("AMD Ryzen 7 5800H with Radeon Graphics", "Ryzen 7 5800H"),
            ("AMD Ryzen AI 9 HX 370 w/ Radeon 890M", "Ryzen AI 9 HX 370"),
            ("Snapdragon(R) X Elite - X1E80100 - Qualcomm(R) Oryon(TM) CPU", "Snapdragon X Elite"),
            ("AMD Radeon(TM) Graphics", "AMD Radeon Graphics"),
            ("Intel(R) Graphics", "Intel Graphics"),
            ("Something else", "Something else"),
        ] {
            assert_eq!(short(name), wanted);
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn each_piece_says_what_it_is() {
        let facts = demo_check::facts();
        let words = Words::new("es");
        let about = |part| about(&facts, part, &words).unwrap();
        assert_eq!(about(Part::Cpu), "Ryzen 7 7800X3D");
        assert_eq!(about(Part::Ram), "32 GB");
        assert_eq!(about(Part::Disk(1)), "212 GB libres");
        assert_eq!(about(Part::Screen), "2560×1440, 60 Hz");
        assert_eq!(about(Part::Windows), "11 25H2");
        for part in pieces(&[]) {
            assert_eq!(super::about(&Facts::default(), part, &words), None);
        }
    }

    #[test]
    fn a_ring_has_what_there_is() {
        let count = |svg: String| (svg.matches("<path").count(), svg.matches("<circle").count());
        assert_eq!(count(ring(&[(1, "#f00"), (6, "#fa0"), (2, "#0a0")])), (3, 0));
        assert_eq!(count(ring(&[(0, "#f00"), (6, "#fa0"), (2, "#0a0")])), (2, 0));
        assert_eq!(count(ring(&[(0, "#f00"), (0, "#fa0"), (8, "#0a0")])), (0, 1));
        assert!(ring(&[(1, "#f00"), (9, "#fa0")]).contains(" 0 1 1 "));
    }
}
