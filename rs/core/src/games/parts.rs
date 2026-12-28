//! Graphics cards and processors in points, to put them in order. The points are our own and rough: a GTX 1060 of 6 GB is
//! 100 among the cards, and a Core i7-6700 is about 100 among the processors. `tests/requirements.json` checks them against
//! the parts that the studios put as equals. What is not here is not known, and nobody guesses it.

use regex_lite::Regex;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brand {
    Nvidia,
    Amd,
    Intel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gpu {
    pub points: f64,
    pub brand: Brand,
    /// It is inside the processor and uses the memory of the PC.
    pub integrated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cpu {
    pub points: f64,
    pub brand: Brand,
}

/// "gtx1660ti" is "gtx", "1660" and "ti".
struct Word {
    before: String,
    number: String,
    after: String,
}

impl Word {
    fn is(&self, text: &str) -> bool {
        self.number.is_empty() && self.before == text
    }

    fn is_any(&self, texts: &[&str]) -> bool {
        texts.iter().any(|text| self.is(text))
    }

    /// Only the digits: "5" in "Ryzen 5".
    fn bare(&self) -> Option<&str> {
        (self.before.is_empty() && self.after.is_empty() && !self.number.is_empty())
            .then_some(&self.number)
    }
}

fn words(text: &str) -> Vec<Word> {
    let text = text.to_lowercase().replace("(r)", " ").replace("(tm)", " ");
    // a dot stays, so that "10.1" is not two numbers
    let parts =
        text.split(|c: char| !c.is_alphanumeric() && c != '.').filter(|word| !word.is_empty());
    let word = |word: &str| {
        let start = word.find(|c: char| c.is_ascii_digit()).unwrap_or(word.len());
        let end =
            word[start..].find(|c: char| !c.is_ascii_digit()).map_or(word.len(), |i| start + i);
        Word {
            before: word[..start].into(),
            number: word[start..end].into(),
            after: word[end..].trim_end_matches('.').into(),
        }
    };
    parts.map(word).collect()
}

/// Name, points, and points of the one for laptops with the same name (0: a little less).
type Cards = [(&'static str, u16, u16)];

#[rustfmt::skip]
const NVIDIA: &Cards = &[
    ("8800", 14, 0), ("9600", 11, 0), ("9800", 14, 0), ("260", 22, 0), ("275", 25, 0), ("280", 26, 0), ("285", 28, 0),
    ("400", 8, 0), ("430", 8, 0), ("440", 10, 0), ("450", 17, 0), ("460", 25, 0), ("465", 24, 0), ("470", 30, 0), ("480", 36, 0),
    ("550ti", 19, 0), ("560", 28, 0), ("560ti", 33, 0), ("570", 41, 0), ("580", 47, 0),
    ("610", 4, 0), ("620", 5, 0), ("630", 9, 0), ("640", 12, 0), ("645", 20, 0), ("650", 22, 0), ("650ti", 30, 0),
    ("660", 44, 0), ("660ti", 50, 0), ("670", 57, 0), ("680", 62, 0),
    ("710", 6, 0), ("720", 7, 0), ("730", 10, 0), ("740", 16, 0), ("745", 22, 0), ("750", 31, 0), ("750ti", 37, 0),
    ("760", 52, 0), ("770", 66, 0), ("780", 82, 0), ("780ti", 96, 0),
    ("950", 50, 0), ("960", 58, 0), ("970", 92, 0), ("980", 104, 0), ("980ti", 134, 0),
    ("650m", 13, 0), ("660m", 16, 0), ("680m", 40, 0), ("740m", 11, 0), ("750m", 14, 0), ("760m", 22, 0), ("765m", 26, 0),
    ("770m", 35, 0), ("780m", 45, 0), ("820m", 6, 0), ("830m", 12, 0), ("840m", 14, 0), ("850m", 30, 0), ("860m", 35, 0),
    ("870m", 48, 0), ("880m", 55, 0), ("920m", 9, 0), ("920mx", 11, 0), ("930m", 13, 0), ("930mx", 14, 0), ("940m", 16, 0),
    ("940mx", 18, 0), ("950m", 32, 0), ("960m", 37, 0), ("965m", 48, 0), ("970m", 68, 0), ("980m", 86, 0),
    ("mx110", 12, 0), ("mx130", 15, 0), ("mx150", 24, 0), ("mx230", 19, 0), ("mx250", 26, 0), ("mx330", 27, 0),
    ("mx350", 36, 0), ("mx450", 48, 0), ("mx550", 55, 0), ("mx570", 72, 0),
    ("1030", 26, 0), ("1050", 52, 48), ("1050ti", 66, 60), ("1060", 100, 90), ("1060-3", 90, 80), ("1070", 134, 118),
    ("1070ti", 152, 0), ("1080", 163, 145), ("1080ti", 212, 0),
    ("1630", 48, 0), ("1650", 80, 70), ("1650super", 105, 0), ("1650ti", 78, 78), ("1660", 117, 0), ("1660super", 133, 0),
    ("1660ti", 135, 115), ("2050", 75, 75),
    ("2060", 155, 130), ("2060super", 175, 0), ("2070", 180, 150), ("2070super", 203, 170), ("2080", 215, 180),
    ("2080super", 228, 190), ("2080ti", 265, 0),
    ("3050", 118, 95), ("3050ti", 110, 110), ("3060", 180, 165), ("3060ti", 230, 0), ("3070", 260, 200),
    ("3070ti", 275, 215), ("3080", 340, 230), ("3080ti", 380, 255), ("3090", 390, 0), ("3090ti", 420, 0),
    ("4050", 150, 150), ("4060", 215, 190), ("4060ti", 265, 0), ("4070", 315, 220), ("4070super", 365, 0),
    ("4070ti", 390, 0), ("4070tisuper", 425, 0), ("4080", 495, 335), ("4080super", 505, 0), ("4090", 620, 390),
    ("5050", 185, 170), ("5060", 258, 215), ("5060ti", 300, 0), ("5070", 380, 245), ("5070ti", 475, 335),
    ("5080", 550, 385), ("5090", 780, 430),
];

#[rustfmt::skip]
const RADEON_RX: &Cards = &[
    ("460", 45, 0), ("470", 90, 0), ("480", 102, 0), ("550", 24, 0), ("560", 47, 0), ("570", 94, 0), ("580", 106, 0), ("590", 118, 0),
    ("5300m", 65, 0), ("5500", 90, 0), ("5500m", 78, 0), ("5500xt", 105, 0), ("5600", 150, 0), ("5600m", 140, 0),
    ("5600xt", 162, 0), ("5700", 178, 0), ("5700xt", 198, 0),
    ("6400", 62, 0), ("6500m", 75, 0), ("6500xt", 84, 0), ("6600", 185, 0), ("6600m", 175, 0), ("6600s", 165, 0),
    ("6600xt", 215, 0), ("6650m", 195, 0), ("6650xt", 222, 0), ("6700", 240, 0), ("6700m", 205, 0), ("6700s", 195, 0),
    ("6700xt", 258, 0), ("6750xt", 275, 0), ("6800", 315, 0), ("6800m", 245, 0), ("6800s", 215, 0), ("6800xt", 370, 0),
    ("6900xt", 395, 0), ("6950xt", 420, 0),
    ("7600", 225, 0), ("7600m", 190, 0), ("7600s", 195, 0), ("7600xt", 235, 0), ("7700s", 205, 0), ("7700xt", 310, 0),
    ("7800xt", 375, 0), ("7900gre", 395, 0), ("7900m", 370, 0), ("7900xt", 455, 0), ("7900xtx", 530, 0),
    ("9060xt", 300, 0), ("9070", 430, 0), ("9070xt", 490, 0),
];

/// R5, R7 and R9.
#[rustfmt::skip]
const RADEON_R: &Cards = &[
    ("220", 3, 0), ("230", 3, 0), ("240", 9, 0), ("250", 17, 0), ("250x", 28, 0), ("260", 33, 0), ("260x", 37, 0),
    ("265", 47, 0), ("270", 52, 0), ("270x", 58, 0), ("280", 68, 0), ("280x", 80, 0), ("285", 74, 0), ("290", 104, 0),
    ("290x", 112, 0), ("360", 36, 0), ("370", 48, 0), ("380", 78, 0), ("380x", 84, 0), ("390", 112, 0), ("390x", 120, 0),
];

#[rustfmt::skip]
const RADEON_HD: &Cards = &[
    ("4650", 5, 0), ("4670", 7, 0), ("4850", 16, 0), ("4870", 20, 0), ("4890", 23, 0),
    ("5450", 2, 0), ("5570", 7, 0), ("5670", 11, 0), ("5750", 16, 0), ("5770", 18, 0), ("5830", 23, 0), ("5850", 30, 0), ("5870", 35, 0),
    ("6450", 3, 0), ("6570", 8, 0), ("6670", 12, 0), ("6750", 16, 0), ("6770", 18, 0), ("6790", 23, 0), ("6850", 29, 0),
    ("6870", 33, 0), ("6950", 40, 0), ("6970", 45, 0),
    ("7700", 21, 0), ("7750", 21, 0), ("7770", 28, 0), ("7790", 37, 0), ("7800", 47, 0), ("7850", 47, 0), ("7870", 56, 0),
    ("7900", 68, 0), ("7950", 68, 0), ("7970", 80, 0), ("8800", 56, 0),
];

/// The ones inside a processor.
#[rustfmt::skip]
const RADEON_INSIDE: &Cards = &[
    ("7560d", 8, 0), ("7660d", 10, 0), ("8570d", 8, 0), ("8670d", 11, 0),
    ("610m", 9, 0), ("660m", 35, 0), ("680m", 52, 0), ("740m", 33, 0), ("760m", 48, 0), ("780m", 60, 0),
    ("840m", 42, 0), ("860m", 60, 0), ("880m", 68, 0), ("890m", 76, 0), ("8050s", 170, 0), ("8060s", 200, 0),
];

const VEGA_INSIDE: &Cards = &[
    ("3", 9, 0),
    ("5", 14, 0),
    ("6", 17, 0),
    ("7", 22, 0),
    ("8", 23, 0),
    ("9", 24, 0),
    ("10", 25, 0),
    ("11", 28, 0),
];

#[rustfmt::skip]
const INTEL_INSIDE: &Cards = &[
    ("2000", 2, 0), ("2500", 3, 0), ("3000", 4, 0), ("4000", 5, 0), ("4200", 4, 0), ("4400", 5, 0), ("4600", 7, 0),
    ("5000", 8, 0), ("5100", 9, 0), ("5200", 14, 0), ("5300", 5, 0), ("5500", 7, 0), ("6000", 9, 0), ("6100", 10, 0),
    ("500", 2, 0), ("505", 3, 0), ("510", 5, 0), ("515", 7, 0), ("520", 8, 0), ("530", 9, 0),
    ("600", 3, 0), ("605", 3, 0), ("610", 5, 0), ("615", 7, 0), ("617", 7, 0), ("620", 8, 0), ("630", 9, 0),
    ("640", 14, 0), ("645", 15, 0), ("650", 15, 0), ("655", 16, 0), ("710", 5, 0), ("730", 12, 0), ("750", 15, 0), ("770", 16, 0),
    ("g1", 9, 0), ("g4", 14, 0), ("g7", 19, 0),
];
const IRIS_XE: f64 = 25.0;

#[rustfmt::skip]
const ARC: &Cards = &[
    ("a310", 52, 0), ("a350m", 45, 0), ("a370m", 62, 0), ("a380", 72, 0), ("a530m", 80, 0), ("a550m", 95, 0), ("a570m", 115, 0),
    ("a580", 165, 0), ("a730m", 140, 0), ("a750", 178, 0), ("a770", 192, 0), ("a770m", 175, 0), ("b570", 205, 0), ("b580", 232, 0),
];
const ARC_INSIDE: &Cards = &[("130v", 48, 0), ("140v", 62, 0), ("130t", 55, 0), ("140t", 64, 0)];

fn find(table: &Cards, name: &str, laptop: bool) -> Option<f64> {
    let (_, points, small) = table.iter().find(|card| card.0 == name)?;
    let points = f64::from(*points);
    Some(match (laptop, small) {
        (false, _) => points,
        (true, 0) => points * 0.85,
        (true, small) => f64::from(*small),
    })
}

/// The card of a name of Windows.
pub fn gpu(name: &str) -> Option<Gpu> {
    gpus(name).into_iter().next()
}

/// Every card that a line of requirements names.
pub fn gpus(text: &str) -> Vec<Gpu> {
    let words = words(text);
    let mut found = Vec::new();
    // who makes it and its family stay for the next number: "GTX 970 / 1060"
    let (mut brand, mut family) = (None, "");
    for (i, word) in words.iter().enumerate() {
        let inside = |points: f64, brand| Gpu { points, brand, integrated: true };
        let discrete = |points: f64, brand| Gpu { points, brand, integrated: false };
        match word.before.as_str() {
            "nvidia" | "geforce" | "gtx" | "rtx" | "gt" | "gts" => {
                (brand, family) = (Some(Brand::Nvidia), "")
            }
            "mx" if word.after.is_empty() => (brand, family) = (Some(Brand::Nvidia), "mx"),
            "amd" | "ati" | "radeon" => (brand, family) = (Some(Brand::Amd), ""),
            "rx" => (brand, family) = (Some(Brand::Amd), "rx"),
            "vega" => (brand, family) = (Some(Brand::Amd), "vega"),
            "r" if ["5", "7", "9"].contains(&word.number.as_str()) => {
                (brand, family) = (Some(Brand::Amd), "r");
                continue;
            }
            "intel" => (brand, family) = (Some(Brand::Intel), ""),
            "uhd" | "iris" => (brand, family) = (Some(Brand::Intel), "hd"),
            "arc" => (brand, family) = (Some(Brand::Intel), "arc"),
            "hd" => {
                family = "hd";
                brand = brand.filter(|brand| *brand != Brand::Nvidia);
            }
            "quadro" | "tesla" | "firepro" | "qualcomm" | "adreno" | "snapdragon" | "apple" => {
                brand = None
            }
            "xe" if words[..i].iter().any(|word| word.is("iris")) => {
                found.push(inside(IRIS_XE, Brand::Intel))
            }
            "fury" if brand == Some(Brand::Amd) => found.push(discrete(130.0, Brand::Amd)),
            "vii" if brand == Some(Brand::Amd) => found.push(discrete(205.0, Brand::Amd)),
            "" => {}
            "a" | "b" if family == "arc" => {}
            "g" if family == "hd" => {}
            _ if word.number.is_empty() => {}
            // "T400" and "P1000" are other cards
            _ => continue,
        }
        if word.number.is_empty() || is_size(word, words.get(i + 1)) {
            continue;
        }
        let Some((ending, laptop)) = ending(word, &words[i + 1..]) else { continue };
        let name = format!("{}{ending}", word.number);
        let card = match (brand, family) {
            (Some(Brand::Nvidia), family) => {
                let three = words[i + 1..]
                    .iter()
                    .take(2)
                    .any(|next| next.number == "3" && next.before.is_empty());
                let name = if name == "1060" && three {
                    "1060-3".into()
                } else {
                    format!("{family}{name}")
                };
                find(NVIDIA, &name, laptop).map(|points| discrete(points, Brand::Nvidia))
            }
            (Some(Brand::Amd), "vega") => match word.number.as_str() {
                "56" => Some(discrete(142.0, Brand::Amd)),
                "64" => Some(discrete(160.0, Brand::Amd)),
                number => find(VEGA_INSIDE, number, false).map(|points| inside(points, Brand::Amd)),
            },
            (Some(Brand::Amd), family) => {
                let tables: &[&Cards] = match family {
                    "rx" => &[RADEON_RX],
                    "r" => &[RADEON_R],
                    "hd" => &[RADEON_HD],
                    _ => &[RADEON_RX, RADEON_HD],
                };
                let card = tables.iter().find_map(|table| find(table, &name, laptop));
                card.map(|points| discrete(points, Brand::Amd)).or_else(|| {
                    find(RADEON_INSIDE, &name, false).map(|points| inside(points, Brand::Amd))
                })
            }
            (Some(Brand::Intel), "arc") => {
                let name = format!("{}{name}", word.before.trim_start_matches("arc"));
                find(ARC, &name, laptop).map(|points| discrete(points, Brand::Intel)).or_else(
                    || find(ARC_INSIDE, &name, false).map(|points| inside(points, Brand::Intel)),
                )
            }
            (Some(Brand::Intel), "hd") => {
                let name = if word.before == "g" { format!("g{name}") } else { name };
                find(INTEL_INSIDE, &name, false).map(|points| inside(points, Brand::Intel))
            }
            // "HD 4000" alone is of Intel, and "HD 7850" alone is not
            (None, "hd") => match find(INTEL_INSIDE, &name, false) {
                Some(points) => Some(inside(points, Brand::Intel)),
                None => find(RADEON_HD, &name, false).map(|points| discrete(points, Brand::Amd)),
            },
            _ => None,
        };
        found.extend(card);
    }
    found
}

/// "6GB", "6 GB", "3.3 GHz" and "64-bit".
fn is_size(word: &Word, next: Option<&Word>) -> bool {
    const UNITS: [&str; 6] = ["gb", "mb", "tb", "ghz", "mhz", "bit"];
    UNITS.contains(&word.after.as_str())
        || (word.after.is_empty() && next.is_some_and(|next| next.is_any(&UNITS)))
}

/// "ti", "super", "xt"... and whether it is the one for laptops. None if the letters mean something else.
fn ending(word: &Word, next: &[Word]) -> Option<(String, bool)> {
    const KNOWN: [&str; 14] =
        ["ti", "super", "tisuper", "xt", "xtx", "gre", "x", "m", "mx", "s", "d", "v", "t", ""];
    const APART: [&str; 6] = ["ti", "super", "xt", "xtx", "gre", "x"];
    if !KNOWN.contains(&word.after.as_str()) {
        return None;
    }
    let mut ending = word.after.clone();
    let apart = next.iter().take_while(|word| word.is_any(&APART)).take(2);
    apart.for_each(|word| ending.push_str(&word.before));
    let same = next.iter().take(5).take_while(|word| word.number.is_empty() || word.after == "gb");
    let laptop = same
        .take_while(|word| !word.is_any(&["or", "and"]))
        .any(|word| word.is_any(&["laptop", "mobile", "max"]));
    Some((ending, laptop))
}

/// A processor, taken apart.
struct Model<'a> {
    family: Family,
    /// 3, 5, 7 or 9.
    tier: u32,
    /// "6650" of "6650U". Empty when only the family is known.
    number: &'a str,
    /// "u" of "6650U".
    letters: &'a str,
}

#[derive(Clone, Copy, PartialEq)]
enum Family {
    Core,
    /// Core Ultra, and the Core without "i" of the same years.
    Ultra,
    CoreNew,
    Ryzen,
    RyzenAi,
}

fn tier(text: &str) -> Option<u32> {
    ["3", "5", "7", "9"].contains(&text).then(|| text.parse().ok()).flatten()
}

fn models(words: &[Word]) -> Vec<Model<'_>> {
    let mut models = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let next = words.get(i + 1);
        let start = match word.before.as_str() {
            "i" if word.after.is_empty() => {
                tier(&word.number).map(|tier| (Family::Core, tier, i + 1))
            }
            "r" if word.after.is_empty() => {
                tier(&word.number).map(|tier| (Family::Ryzen, tier, i + 1))
            }
            "ryzen" if next.is_some_and(|next| next.is("ai")) => {
                let tier = words.get(i + 2).and_then(Word::bare).and_then(tier).unwrap_or(9);
                Some((Family::RyzenAi, tier, i + 2))
            }
            "ryzen" => {
                next.and_then(Word::bare).and_then(tier).map(|tier| (Family::Ryzen, tier, i + 2))
            }
            "ultra" => {
                next.and_then(Word::bare).and_then(tier).map(|tier| (Family::Ultra, tier, i + 2))
            }
            "core" => {
                next.and_then(Word::bare).and_then(tier).map(|tier| (Family::CoreNew, tier, i + 2))
            }
            _ => None,
        };
        let Some((family, tier, start)) = start else { continue };
        const BETWEEN: [&str; 8] = ["cpu", "processor", "pro", "hx", "max", "m", "k", "gen"];
        let after = words[start..]
            .iter()
            .skip_while(|word| word.is_any(&BETWEEN) || word.number.len() == 1);
        let number = after
            .take(1)
            .find(|word| word.before.is_empty() && (3..=5).contains(&word.number.len()));
        let (number, letters) =
            number.map_or(("", ""), |word| (word.number.as_str(), word.after.as_str()));
        models.push(Model { family, tier, number, letters });
    }
    models
}

/// Points of one core, and how many: whole ones, threads, and small ones.
fn points(core: f64, cores: u32, threads: u32, small: u32) -> f64 {
    let all = f64::from(cores) + 0.4 * f64::from(threads - cores) + 0.5 * f64::from(small);
    // games use few cores: having twice as many is not being twice as fast
    core * (all.min(16.0) / 4.0).sqrt()
}

/// The generation of a Core: 6 in 6700, 12 in 12400, 11 in 1165 and 1 in 750.
fn generation(number: &str) -> u32 {
    let digits = match number.len() {
        0 | 3 => return 1,
        4 if !number.starts_with('1') => 1,
        _ => 2,
    };
    number[..digits].parse().unwrap_or(1)
}

fn intel(model: &Model) -> Option<Cpu> {
    let number: u32 = model.number.parse().unwrap_or(0);
    let letters = model.letters;
    let has = |letter: char| letters.contains(letter);
    let low = has('u') || has('y') || letters.starts_with('g');
    let high = letters.starts_with('h') || letters == "mq" || letters == "qm";
    let mobile = low || high || has('p') || letters.starts_with('m') || has('v');
    let speed = match () {
        () if has('y') => 0.6,
        () if low => 0.8,
        () if mobile => 0.9,
        () if has('k') => 1.05,
        () => 1.0,
    };
    let (core, cores, threads, small) = match model.family {
        Family::Ultra if model.number.is_empty() => (118.0, 2, 4, 8),
        Family::Ultra => {
            let core = if number < 200 { 122.0 } else { 142.0 };
            let (cores, small) = match model.tier {
                _ if has('u') => (2, 8),
                _ if has('v') => (4, 4),
                5 if has('h') && !letters.contains('x') => (4, 8),
                5 => (6, 8),
                7 if mobile => (6, 8),
                7 => (8, 12),
                _ if letters == "h" => (6, 8),
                _ => (8, 16),
            };
            let threads = if number < 200 { cores * 2 } else { cores };
            (core, cores, threads, small)
        }
        Family::CoreNew => {
            let cores = if has('u') { 2 } else { 4 + 2 * u32::from(model.tier > 5) };
            if model.number.is_empty() {
                return None;
            }
            (130.0, cores, cores * 2, 8)
        }
        _ => {
            let generation = generation(model.number);
            const CORES: [f64; 14] = [
                46.0, 62.0, 66.0, 74.0, 76.0, 85.0, 89.0, 90.0, 93.0, 92.0, 104.0, 122.0, 132.0,
                136.0,
            ];
            let core = *CORES.get(generation as usize - 1)?;
            let (cores, threads, small) = match (generation, model.tier) {
                (1, 5) if (600..700).contains(&number) || letters == "m" => (2, 4, 0),
                (..=7, 3) => (2, 4, 0),
                (..=7, _) if low || (letters.starts_with('m') && letters != "mq") => (2, 4, 0),
                (..=7, 5) => (4, 4, 0),
                (..=7, _) => (4, 8, 0),
                (8..=11, 3) if low => (2, 4, 0),
                (8..=11, _) if low => (4, 8, 0),
                (8..=10, 5) if high => (4, 8, 0),
                (8..=10, 7) if high => (6, 12, 0),
                (8 | 9, 3) => (4, 4, 0),
                (8 | 9, 5) => (6, 6, 0),
                (8, _) => (6, 12, 0),
                (9, 7) => (8, 8, 0),
                (..=11, 3) => (4, 8, 0),
                (..=11, 5) => (6, 12, 0),
                (10, 9) => (10, 20, 0),
                (..=11, _) => (8, 16, 0),
                (_, 3) if low => (2, 4, 4),
                (_, _) if low => (2, 4, 8),
                (_, _) if has('p') => (4, 8, 8),
                (_, 5) if letters == "h" => (4, 8, 8),
                (_, _) if letters == "h" => (6, 12, 8),
                (_, 3) => (4, 8, 0),
                (12, 5) if number < 12600 || !has('k') => (6, 12, 0),
                (12, 5) => (6, 12, 4),
                (_, 5) if number % 1000 < 500 => (6, 12, 4),
                (_, 5) => (6, 12, 8),
                (12, 7) => (8, 16, 4),
                (12, _) | (13, 7) => (8, 16, 8),
                (_, 7) => (8, 16, 12),
                _ => (8, 16, 16),
            };
            (core, cores, threads, small)
        }
    };
    Some(Cpu { points: points(core * speed, cores, threads, small), brand: Brand::Intel })
}

fn ryzen(model: &Model) -> Option<Cpu> {
    let number: u32 = model.number.parse().unwrap_or(0);
    let letters = model.letters;
    let low = letters.starts_with('u');
    let mobile = low || letters.starts_with('h');
    const ZEN: f64 = 70.0;
    const ZEN2: f64 = 95.0;
    const ZEN3: f64 = 115.0;
    const ZEN4: f64 = 136.0;
    const ZEN5: f64 = 150.0;
    if model.family == Family::RyzenAi {
        let cores = match number {
            395 => 16,
            370 | 375 | 390 => 12,
            360 | 365 => 10,
            330 => 4,
            340 => 6,
            350 | 380 | 385 => 8,
            _ => return None,
        };
        return Some(Cpu { points: points(ZEN5 * 0.88, cores, cores * 2, 0), brand: Brand::Amd });
    }
    let core = match number {
        0 => ZEN,
        // the ones of laptops of 2025: 240, 260...
        200..300 => ZEN4,
        1000..2000 => ZEN,
        2000..3000 if mobile || letters.starts_with('g') => ZEN,
        2000..3000 => 76.0,
        3000..4000 if mobile || letters.starts_with('g') => 76.0,
        3000..5000 => ZEN2,
        5000..7000 => ZEN3,
        // here the tens say the core, not the thousands
        7000..8000 if number % 100 == 20 => ZEN2,
        7000..8000 if [30, 35].contains(&(number % 100)) => ZEN3,
        7000..9000 => ZEN4,
        9000..10000 => ZEN5,
        _ => return None,
    };
    let (cores, threads) = match (model.tier, number) {
        (3, 1000..3000) | (3, 4300) if !letters.starts_with('g') || number < 4000 => (4, 4),
        (3, _) => (4, 8),
        (5, 0 | 1400..1600 | 2400..2600 | 3400..3500 | 3550 | 7520) => (4, 8),
        (5, 3500) if mobile => (4, 8),
        (5, 3500 | 4500) if number == 3500 || low => (6, 6),
        (5, _) => (6, 12),
        (7, 2700..4000) if mobile => (4, 8),
        (7, 4700) if low => (8, 8),
        (7, _) => (8, 16),
        (_, _) if mobile && !letters.contains('x') => (8, 16),
        (_, number) if number % 100 >= 50 => (16, 32),
        _ => (12, 24),
    };
    let speed = match letters {
        "x3d" => 1.2,
        _ if low => 0.8,
        "hx" => 1.0,
        _ if mobile || number < 1000 && number > 0 => 0.9,
        _ if letters.starts_with('g') => 0.92,
        "x" | "xt" => 1.03,
        _ => 1.0,
    };
    Some(Cpu { points: points(core * speed, cores, threads, 0), brand: Brand::Amd })
}

/// The processors of before, and the small ones.
fn older(words: &[Word]) -> Vec<Cpu> {
    let mut found = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let next = words.get(i + 1);
        let number = || {
            let near = words[i..].iter().take(4).find(|word| word.number.len() >= 3);
            near.and_then(|word| word.number.parse::<u32>().ok()).unwrap_or(0)
        };
        let many = |name: &str| {
            words[i..].iter().take(4).any(|word| word.before == "x" && word.number == name)
        };
        let intel = |points| Some(Cpu { points, brand: Brand::Intel });
        let amd = |points| Some(Cpu { points, brand: Brand::Amd });
        found.extend(match word.before.as_str() {
            "core" if next.and_then(Word::bare) == Some("2") => {
                let quad = words[i..].iter().take(4).any(|word| word.is_any(&["quad", "extreme"]));
                intel(if quad { 30.0 } else { 21.0 })
            }
            "pentium" => match number() {
                _ if next.is_some_and(|next| next.number == "4" || next.is("d")) => intel(9.0),
                4000..8000 => intel(60.0),
                _ => intel(20.0),
            },
            "celeron" => intel(18.0),
            "n" if ["95", "97", "100", "150", "200", "305"].contains(&word.number.as_str()) => {
                intel(60.0)
            }
            "fx" => match number() {
                4000..5000 => amd(42.0),
                6000..7000 => amd(51.0),
                8000..9000 => amd(59.0),
                9000..10000 => amd(68.0),
                _ => None,
            },
            "phenom" => match number() {
                _ if many("6") => amd(41.0),
                _ if next.is_some_and(|next| next.is("ii")) => amd(34.0),
                _ => amd(26.0),
            },
            "athlon" => match number() {
                _ if many("4") => amd(34.0),
                200..400 | 3000..4000 => amd(54.0),
                _ => amd(15.0),
            },
            // the ones with graphics inside, from before Ryzen
            "a" if ["4", "6", "8", "10", "12"].contains(&word.number.as_str())
                && next.is_some_and(|next| next.number.len() == 4) =>
            {
                amd(if ["4", "6"].contains(&word.number.as_str()) { 22.0 } else { 38.0 })
            }
            _ => None,
        });
    }
    found
}

pub fn cpu(name: &str) -> Option<Cpu> {
    named(&words(name)).into_iter().next()
}

fn named(words: &[Word]) -> Vec<Cpu> {
    let models = models(words);
    let is_ryzen = |model: &Model| matches!(model.family, Family::Ryzen | Family::RyzenAi);
    let mut found: Vec<Cpu> = models
        .iter()
        .filter_map(|model| if is_ryzen(model) { ryzen(model) } else { intel(model) })
        .collect();
    found.extend(older(words));
    found
}

/// Every processor that a line of requirements names. If it names none, the one that has its cores and its clock.
pub fn cpus(text: &str) -> Vec<Cpu> {
    static CLOCK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(\d(?:[.,]\d+)?)\s*ghz").expect("written here"));
    let words = words(text);
    let found = named(&words);
    if !found.is_empty() {
        return found;
    }
    let Some(clock) =
        CLOCK.captures(text).and_then(|clock| clock[1].replace(',', ".").parse::<f64>().ok())
    else {
        return found;
    };
    let cores = match () {
        () if words.iter().any(|word| word.is("quad")) => 4,
        () if words.iter().any(|word| word.is("dual")) => 2,
        () => 1,
    };
    let brand = if words.iter().any(|word| word.is("amd")) { Brand::Amd } else { Brand::Intel };
    // the clock says little: as much as in the processors of 2007
    vec![Cpu { points: points(12.0 * clock, cores, cores, 0), brand }]
}

/// The graphics inside a processor, for when Windows only says "AMD Radeon(TM) Graphics".
pub fn graphics_of(cpu: &str) -> Option<Gpu> {
    let words = words(cpu);
    let models = models(&words);
    let model = models.first()?;
    let number: u32 = model.number.parse().ok()?;
    let letters = model.letters;
    let low = letters.starts_with('u') || letters.starts_with('g');
    let amd = |name| find(RADEON_INSIDE, name, false).map(|points| (points, Brand::Amd));
    let vega = |name| find(VEGA_INSIDE, name, false).map(|points| (points, Brand::Amd));
    let (points, brand) = match (model.family, number) {
        (Family::RyzenAi, 395) => amd("8060s"),
        (Family::RyzenAi, 380 | 385 | 390) => amd("8050s"),
        (Family::RyzenAi, 370 | 375) => amd("890m"),
        (Family::RyzenAi, 360 | 365) => amd("880m"),
        (Family::RyzenAi, 350) => amd("860m"),
        (Family::RyzenAi, 330 | 340) => amd("840m"),
        (Family::Ryzen, 4000..6000 | 7330 | 7430 | 7530 | 7730) => match model.tier {
            3 => vega("6"),
            5 => vega("7"),
            _ => vega("8"),
        },
        (Family::Ryzen, 6000..7000 | 7035 | 7135 | 7235 | 7335 | 7535 | 7735) => {
            amd(if model.tier < 7 { "660m" } else { "680m" })
        }
        (Family::Ryzen, 7000..8000) if number % 100 == 40 => match model.tier {
            _ if number < 7600 => amd("740m"),
            5 => amd("760m"),
            _ => amd("780m"),
        },
        (Family::Ryzen, 200..300 | 8000..9000) => match model.tier {
            _ if (8300..8600).contains(&number) || number < 230 => amd("740m"),
            5 => amd("760m"),
            _ => amd("780m"),
        },
        // the small one that every Ryzen for towers has since 2022
        (Family::Ryzen, 7000..10000) => amd("610m"),
        (Family::Ultra, ..200) if letters == "h" => Some((50.0, Brand::Intel)),
        (Family::Ultra, ..200) => Some((28.0, Brand::Intel)),
        (Family::Ultra, _) => Some((22.0, Brand::Intel)),
        (Family::CoreNew, _) => Some((20.0, Brand::Intel)),
        (Family::Core, _) => match generation(model.number) {
            1 | 2 => Some((2.0, Brand::Intel)),
            3 => Some((3.0, Brand::Intel)),
            4 | 5 => Some((5.0, Brand::Intel)),
            6..=10 => Some((8.0, Brand::Intel)),
            11 => Some((15.0, Brand::Intel)),
            _ if low || letters.starts_with(['h', 'p']) => Some((18.0, Brand::Intel)),
            _ if model.tier > 5 || number % 1000 >= 500 => Some((16.0, Brand::Intel)),
            _ => Some((12.0, Brand::Intel)),
        },
        _ => None,
    }?;
    Some(Gpu { points, brand, integrated: true })
}
