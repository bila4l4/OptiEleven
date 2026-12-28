//! The requirements of a game, from the text of its store. It comes from outside: it is cut before it is looked at, and it is
//! read from start to end without going back.

use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// What is not written is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Needs {
    pub ram: Option<u64>,
    pub disk: Option<u64>,
    pub vram: Option<u64>,
    /// The oldest that is enough: XP is 5, Vista is 6 and 8.1 is 8.
    pub windows: Option<u32>,
    pub cpu: Option<String>,
    pub gpu: Option<String>,
}

/// The HTML of the store as lines of text.
pub fn clean(html: &str) -> String {
    const MOST_READ: usize = 64 * 1024;
    const MOST_KEPT: usize = 4000;
    let html = &html[..html.floor_char_boundary(MOST_READ)];
    // same length in bytes, so that a place in one is the same place in the other
    let low = html.to_ascii_lowercase();
    let mut text = String::new();
    let mut at = 0;
    while let Some(tag) = low[at..].find('<').map(|i| at + i) {
        text.push_str(&html[at..tag]);
        let hidden = ["script", "style"].into_iter().find(|name| low[tag + 1..].starts_with(name));
        let end = match hidden {
            Some(name) => low[tag..].find(&format!("</{name}")).map(|i| tag + i),
            None => Some(tag),
        };
        let Some(end) = end else {
            at = html.len();
            break;
        };
        let Some(close) = low[end..].find('>').map(|i| end + i) else {
            // not a tag, or one that was cut
            if html.len() - tag < 40 {
                text.push_str(&html[tag..]);
            }
            at = html.len();
            break;
        };
        let name = low[tag + 1..close].trim_end_matches(['/', ' ']);
        let line = ["br", "/li", "/p", "/ul"].contains(&name) || name.starts_with("br ");
        text.push(if line { '\n' } else { ' ' });
        at = close + 1;
    }
    text.push_str(&html[at..]);
    let text = letters(&text);
    let lines = text.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "));
    let lines: Vec<String> = lines.filter(|line| !line.is_empty()).collect();
    lines.join("\n").chars().take(MOST_KEPT).collect()
}

/// The marks of HTML as letters, and without the characters that are not seen.
fn letters(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let mark = rest.bytes().take(12).position(|c| c == b';').map(|end| &rest[1..end]);
        match mark.and_then(letter) {
            Some(c) => {
                out.push(c);
                rest = &rest[mark.map_or(0, str::len) + 2..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.chars().filter(|c| !is_invisible(*c)).map(|c| if is_control(c) { ' ' } else { c }).collect()
}

fn letter(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return char::from_u32(code.ok()?);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "reg" => '®',
        "trade" => '™',
        "copy" => '©',
        "ndash" => '–',
        "mdash" => '—',
        "rsquo" => '’',
        _ => return None,
    })
}

fn is_control(c: char) -> bool {
    c.is_control() && c != '\n'
}

/// Marks of direction and spaces without width, which can make a name look like another.
pub(super) fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

fn regex(text: &str) -> Regex {
    Regex::new(text).expect("written here")
}

/// The minimum and the recommended. Without titles, all is the minimum.
pub fn split(text: &str) -> (String, String) {
    static TITLES: LazyLock<Regex> = LazyLock::new(|| {
        let after = r"(?:\s+(?:system\s+)?requirements)?\s*(?::\s*(.*))?$";
        regex(&format!(
            "(?i)^\\s*(?:requisitos\\s+)?(?:(minimum|m[ií]nimos?)|recommended|recomendados?){after}"
        ))
    });
    let (mut min, mut rec) = (Vec::new(), Vec::new());
    let mut now = &mut min;
    for line in text.lines() {
        let line = match TITLES.captures(line) {
            Some(title) => {
                now = if title.get(1).is_some() { &mut min } else { &mut rec };
                title.get(2).map_or("", |rest| rest.as_str())
            }
            None => line,
        };
        if !line.trim().is_empty() {
            now.push(line.trim());
        }
    }
    (min.join("\n"), rec.join("\n"))
}

/// The spaces are only spaces: a size does not go on in the next line. "60 GB", "2,048 MB", and "60 SSD GB", which some stores write.
const SIZE: &str = r"(\d+(?:[.,]\d+)?)\x20*(?:SSD\x20*|HDD\x20*)?(GB|MB|TB)\b";

pub fn read(text: &str) -> Needs {
    struct Names {
        line: Regex,
        size: Regex,
        only_size: Regex,
        vram: Regex,
        vram_first: Regex,
        ram: Regex,
        disk: Regex,
        windows: Regex,
        version: Regex,
        unit: Regex,
    }
    static NAMES: LazyLock<Names> = LazyLock::new(|| Names {
        line: regex(concat!(
            r"(?i)^\s*(?:",
            r"(vram|dedicated\s+video\s+memory|video\s+memory|memoria\s+de\s+v[ií]deo)|",
            r"(hard\s+disk\s+space|hard\s+drive|disk\s+space|storage|almacenamiento|disco\s+duro|espacio\s+en\s+disco)|",
            r"(memory|memoria|ram)|",
            r"(sistema\s+operativo|os|so)|",
            r"(processor|procesador|cpu)|",
            r"(video\s+card|tarjeta\s+gr[aá]fica|graphics(?:\s+card)?|gr[aá]ficos|video|gpu)",
            r")[\s®*]*:\s*(.*)$"
        )),
        size: regex(&format!("(?i){SIZE}")),
        only_size: regex(&format!(r"(?i)^{SIZE}\+?$")),
        vram: regex(&format!(
            r"(?i){SIZE}\+?\x20*(?:of\x20+|de\x20+)?(?:vram|(?:dedicated\x20+)?video\x20+(?:memory|ram)|memoria\x20+de\x20+v[ií]deo)"
        )),
        vram_first: regex(&format!(r"(?i)\bvram[ :]+{SIZE}")),
        ram: regex(&format!(
            r"(?i){SIZE}\+?\x20*(?:de\x20+|of\x20+)?(?:ram\b|memory\b|memoria\b(\x20+(?:de\x20+v[ií]deo|gr[aá]fica))?)"
        )),
        disk: regex(&format!(
            r"(?i){SIZE}\x20*(?:of\x20+|de\x20+)?(?:available\x20+(?:disk\x20+|hard\x20+drive\x20+)?space|espacio\x20+(?:libre|disponible))"
        )),
        windows: regex(
            r"(?i)windows[\s®™]*((?:xp|vista|8\.1|7|8|10|11)(?:\s*(?:/|,|or|o)\s*(?:xp|vista|8\.1|7|8|10|11)\b)*)",
        ),
        version: regex(r"(?i)xp|vista|8\.1|11|10|7|8"),
        unit: regex(r"(?i)^\s*[GMT]B"),
    });
    let names = &*NAMES;
    let mut needs = Needs::default();
    let mut system = None;
    for line in text.lines() {
        let Some(found) = names.line.captures(line) else { continue };
        let value = found.get(7).map_or("", |value| value.as_str()).trim();
        let which = (1..=6).find(|i| found.get(*i).is_some());
        let first_size = || names.size.captures(value).and_then(|size| bytes(&size[1], &size[2]));
        let name =
            || Some(value.chars().take(200).collect::<String>()).filter(|name| !name.is_empty());
        match which {
            Some(1) => needs.vram = needs.vram.or_else(first_size),
            Some(2) => needs.disk = needs.disk.or_else(first_size),
            Some(3) => needs.ram = needs.ram.or_else(first_size),
            Some(4) => system = system.or(Some(value)),
            Some(5) => needs.cpu = needs.cpu.take().or_else(name),
            _ => {
                needs.gpu = needs.gpu.take().or_else(name);
                if names.only_size.is_match(value) {
                    needs.vram = needs.vram.or_else(first_size);
                }
            }
        }
    }
    // "GTX 1060 6GB" is the name of a card: the size counts only if it says that it is of video
    let sized = |found: regex_lite::Captures| bytes(&found[1], &found[2]);
    let vram = || names.vram.captures(text).or_else(|| names.vram_first.captures(text));
    needs.vram = needs.vram.or_else(|| vram().and_then(sized));
    needs.ram = needs.ram.or_else(|| {
        names.ram.captures_iter(text).find(|found| found.get(3).is_none()).and_then(sized)
    });
    needs.disk = needs.disk.or_else(|| names.disk.captures(text).and_then(sized));
    let versions = names.windows.captures(system.unwrap_or(text));
    needs.windows = versions.and_then(|found| {
        let number = |version: &str| match version.to_ascii_lowercase().as_str() {
            "xp" => 5,
            "vista" => 6,
            "8.1" => 8,
            other => other.parse().unwrap_or(10),
        };
        let end = found.get(1).map_or(0, |all| all.end());
        // "Windows 10, 8 GB of RAM": the 8 is not a Windows
        let size = names.unit.is_match(&system.unwrap_or(text)[end..]);
        let mut all: Vec<u32> =
            names.version.find_iter(&found[1]).map(|version| number(version.as_str())).collect();
        if size && all.len() > 1 {
            all.pop();
        }
        all.into_iter().min()
    });
    needs
}

/// The first size of a text.
pub(super) fn size(text: &str) -> Option<u64> {
    static FIRST: LazyLock<Regex> = LazyLock::new(|| regex(&format!("(?i){SIZE}")));
    FIRST.captures(text).and_then(|size| bytes(&size[1], &size[2]))
}

/// Dot or comma for the decimals, but before three digits it separates the thousands.
fn bytes(number: &str, unit: &str) -> Option<u64> {
    let thousands = number
        .rsplit_once(['.', ','])
        .is_some_and(|(whole, rest)| rest.len() == 3 && whole.len() < 4);
    let number = if thousands { number.replace(['.', ','], "") } else { number.replace(',', ".") };
    let number: f64 = number.parse().ok()?;
    let power = match unit.to_ascii_uppercase().as_str() {
        "TB" => 40,
        "GB" => 30,
        _ => 20,
    };
    // more than any disk is a mistake
    let bytes = number * (1_u64 << power) as f64;
    (bytes < (1_u64 << 50) as f64).then_some(bytes as u64)
}
