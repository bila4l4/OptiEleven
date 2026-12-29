//! The drawing of the PC, open, with a light for each part. The names go over it, because the drawings of Windows have no
//! text.

use std::fmt::Write;

use optieleven_core::check::rules::{Level, Part};

pub const WIDTH: f64 = 760.0;
pub const HEIGHT: f64 = 440.0;

/// Where a part is, in the points of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub part: Part,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Where its light and its name start.
    pub label: (f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// Nobody has looked.
    Off,
    Looking,
    Is(Level),
}

/// How many disks there is room for, besides the one of Windows.
const MORE_DISKS: usize = 2;

/// The parts of this PC. `disks`: the number of each one, and first the one of Windows.
pub fn spots(laptop: bool, disks: &[u32]) -> Vec<Spot> {
    let spot = |part, [x, y, w, h]: [f64; 4], label| Spot { part, x, y, w, h, label };
    let first = Part::Disk(disks.first().copied().unwrap_or(0));
    // the names of the ones of a laptop are under them, and there is room for one
    let room = if laptop { 1 } else { MORE_DISKS };
    let more = disks.iter().skip(1).take(room).enumerate();
    let mut all = if laptop {
        vec![
            spot(Part::Screen, [210.0, 22.0, 340.0, 196.0], (226.0, 192.0)),
            spot(Part::Windows, [330.0, 62.0, 100.0, 78.0], (330.0, 158.0)),
            spot(Part::Cpu, [146.0, 282.0, 84.0, 78.0], (134.0, 380.0)),
            spot(Part::Gpu, [284.0, 282.0, 100.0, 78.0], (278.0, 263.0)),
            spot(Part::Ram, [428.0, 282.0, 90.0, 78.0], (418.0, 380.0)),
            spot(first, [546.0, 282.0, 78.0, 28.0], (536.0, 263.0)),
        ]
    } else {
        vec![
            spot(Part::Cpu, [74.0, 74.0, 100.0, 100.0], (70.0, 194.0)),
            spot(Part::Ram, [228.0, 72.0, 74.0, 102.0], (222.0, 194.0)),
            spot(first, [358.0, 72.0, 84.0, 28.0], (358.0, 116.0)),
            spot(Part::Gpu, [72.0, 218.0, 300.0, 54.0], (70.0, 292.0)),
            spot(Part::Screen, [520.0, 110.0, 216.0, 158.0], (532.0, 248.0)),
            spot(Part::Windows, [596.0, 130.0, 64.0, 60.0], (582.0, 208.0)),
        ]
    };
    all.extend(more.map(|(i, number)| {
        let i = i as f64;
        if laptop {
            spot(Part::Disk(*number), [546.0, 324.0, 78.0, 28.0], (536.0, 372.0))
        } else {
            let x = 250.0 + 112.0 * i;
            spot(Part::Disk(*number), [x, 310.0, 94.0, 40.0], (x - 2.0, 382.0))
        }
    }));
    all
}

fn rect(s: &mut String, [x, y, w, h]: [f64; 4], round: f64, color: &str) {
    let _ = write!(
        s,
        r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{round}" fill="{color}"/>"#
    );
}

fn dot(s: &mut String, x: f64, y: f64, r: f64, color: &str) {
    let _ = write!(s, r#"<circle cx="{x}" cy="{y}" r="{r}" fill="{color}"/>"#);
}

fn fan(s: &mut String, x: f64, y: f64, r: f64) {
    dot(s, x, y, r, "#0b1918");
    for turn in 0..5 {
        let (a, b, c, d) = (r * 0.1, r * 0.6, r * 0.62, r * 0.5);
        let _ = write!(
            s,
            r##"<path transform="rotate({} {x} {y})" d="M{x} {y}q{a} {} {c} {}q{} {d} {} {c}" fill="#3c6a65"/>"##,
            turn * 72,
            -b,
            -c,
            -a,
            -c
        );
    }
    dot(s, x, y, r * 0.2, "#7fb8b1");
}

/// Four squares.
fn windows(s: &mut String, x: f64, y: f64, side: f64) {
    let one = side / 2.0 - 1.5;
    for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        rect(s, [x + i * (one + 3.0), y + j * (one + 3.0), one, one], 1.5, "#7fd8ca");
    }
}

fn part(s: &mut String, spot: &Spot, laptop: bool) {
    let Spot { x, y, w, h, .. } = *spot;
    match spot.part {
        Part::Cpu => {
            rect(s, [x, y, w, h], 8.0, "#2f5d58");
            rect(s, [x, y, w, 8.0], 4.0, "#5a918a");
            fan(s, x + w / 2.0, y + h / 2.0 + 2.0, w * 0.4);
        }
        Part::Ram if laptop => {
            for i in 0..2 {
                let y = y + f64::from(i) * 42.0;
                rect(s, [x, y, w, 36.0], 4.0, "#2f5d58");
                for chip in 0..4 {
                    rect(
                        s,
                        [x + 7.0 + f64::from(chip) * 20.0, y + 7.0, 15.0, 17.0],
                        2.0,
                        "#0b1918",
                    );
                }
                rect(s, [x, y + 30.0, w, 6.0], 2.0, "#bfe9e2");
            }
        }
        Part::Ram => {
            for i in 0..4 {
                let x = x + 2.0 + f64::from(i) * 19.0;
                rect(s, [x, y, 12.0, h], 2.0, if i % 2 == 0 { "#6fa8a1" } else { "#2f5d58" });
                rect(s, [x, y, 12.0, 16.0], 2.0, "#bfe9e2");
            }
        }
        Part::Gpu => {
            rect(s, [x, y, w, h], 7.0, "#3b6b65");
            rect(s, [x, y, w, 9.0], 4.0, "#79b5ad");
            if laptop {
                fan(s, x + w / 2.0, y + h / 2.0 + 4.0, 30.0);
            } else {
                fan(s, x + 54.0, y + 32.0, 20.0);
                fan(s, x + 114.0, y + 32.0, 20.0);
                rect(s, [x + 158.0, y + 24.0, 122.0, 12.0], 3.0, "#254b47");
            }
        }
        // the ones of a bay of the tower
        Part::Disk(_) if h > 30.0 => {
            rect(s, [x, y, w, h], 5.0, "#7d9a96");
            rect(s, [x, y, w, 8.0], 4.0, "#c3dad6");
            dot(s, x + 28.0, y + 24.0, 11.0, "#4c6764");
            dot(s, x + 28.0, y + 24.0, 4.0, "#c3dad6");
            rect(s, [x + 52.0, y + 17.0, 30.0, 4.0], 1.0, "#4c6764");
            rect(s, [x + 52.0, y + 27.0, 20.0, 4.0], 1.0, "#4c6764");
        }
        Part::Disk(_) => {
            rect(s, [x, y, w, h], 3.0, "#2f5d58");
            rect(s, [x + 8.0, y + 6.0, 28.0, h - 12.0], 2.0, "#0b1918");
            rect(s, [x + 42.0, y + 6.0, 28.0, h - 12.0], 2.0, "#0b1918");
        }
        Part::Screen => {
            rect(s, [x, y, w, h], 8.0, "#4b716c");
            rect(s, [x + 7.0, y + 7.0, w - 14.0, h - 14.0], 3.0, "#123b45");
        }
        Part::Windows => windows(s, x + w / 2.0 - 24.0, y + h / 2.0 - 24.0, 48.0),
    }
}

/// `lights`: one for each spot. `picked`: the part of the point that is open. `mirror`: Windows turns around what is over
/// the drawing in the languages that go from right to left, but not the drawing.
pub fn svg(
    laptop: bool,
    spots: &[Spot],
    lights: &[Light],
    picked: Option<Part>,
    mirror: bool,
) -> String {
    let mut s = String::new();
    if mirror {
        let _ = write!(s, r#"<g transform="translate({WIDTH} 0) scale(-1 1)">"#);
    }
    if laptop {
        s += r##"<path d="M108 238H652L700 414H60Z" fill="#29403d"/>"##;
        rect(&mut s, [60.0, 410.0, 640.0, 12.0], 6.0, "#4b716c");
        s += r##"<path d="M118 246H642L682 402H78Z" fill="#142b29"/>"##;
        rect(&mut s, [126.0, 250.0, 508.0, 146.0], 6.0, "#1d4541");
    } else {
        rect(&mut s, [0.0, 372.0, WIDTH, HEIGHT - 372.0], 0.0, "#0a1918");
        rect(&mut s, [24.0, 26.0, 460.0, 372.0], 14.0, "#29403d");
        rect(&mut s, [24.0, 26.0, 460.0, 9.0], 4.0, "#4b716c");
        rect(&mut s, [40.0, 44.0, 428.0, 338.0], 6.0, "#142b29");
        rect(&mut s, [56.0, 58.0, 270.0, 244.0], 5.0, "#1d4541");
        rect(&mut s, [40.0, 312.0, 190.0, 70.0], 0.0, "#223a37");
        for y in [328.0, 340.0, 352.0] {
            rect(&mut s, [58.0, y, 74.0, 5.0], 2.5, "#142b29");
        }
        // the foot of the screen
        rect(&mut s, [614.0, 268.0, 28.0, 96.0], 0.0, "#38544f");
        rect(&mut s, [566.0, 360.0, 124.0, 12.0], 6.0, "#4b716c");
    }
    for (spot, light) in spots.iter().zip(lights) {
        part(&mut s, spot, laptop);
        let edge = match light {
            _ if picked == Some(spot.part) => Some("#ffffff"),
            Light::Looking => Some("#55cdbf"),
            _ => None,
        };
        if let Some(edge) = edge {
            let _ = write!(
                s,
                r#"<rect x="{}" y="{}" width="{}" height="{}" rx="8" fill="none" stroke="{edge}" stroke-width="4"/>"#,
                spot.x - 5.0,
                spot.y - 5.0,
                spot.w + 10.0,
                spot.h + 10.0
            );
        }
    }
    if mirror {
        s += "</g>";
    }
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}">{s}</svg>"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click on one never opens another. The screen has Windows inside, which goes over it.
    #[test]
    fn the_parts_are_apart_and_inside() {
        for laptop in [true, false] {
            for disks in [&[][..], &[0], &[2, 0, 1, 3, 4]] {
                let spots = spots(laptop, disks);
                assert_eq!(spots.len(), 5 + disks.len().clamp(1, if laptop { 2 } else { 3 }));
                for (i, a) in spots.iter().enumerate() {
                    assert!(a.x >= 5.0 && a.y >= 5.0 && a.x + a.w <= WIDTH && a.y + a.h <= HEIGHT);
                    for b in &spots[i + 1..] {
                        let apart = a.x + a.w <= b.x
                            || b.x + b.w <= a.x
                            || a.y + a.h <= b.y
                            || b.y + b.h <= a.y;
                        assert!(
                            apart || (a.part, b.part) == (Part::Screen, Part::Windows),
                            "{a:?} {b:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_first_disk_is_the_one_of_windows() {
        let disks: Vec<_> = spots(false, &[2, 0])
            .iter()
            .filter(|s| matches!(s.part, Part::Disk(_)))
            .map(|s| s.part)
            .collect();
        assert_eq!(disks, [Part::Disk(2), Part::Disk(0)]);
    }
}
