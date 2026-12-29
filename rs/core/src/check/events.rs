//! What Windows wrote in its event log when something went wrong.

use regex_lite::Regex;

use super::facts::{Blue, Cause, Crashes};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub provider: String,
    pub id: u32,
    /// Minutes, only to compare one event with another.
    pub minute: u64,
    /// With the name of each piece, when it has one.
    data: Vec<(String, String)>,
}

impl Event {
    /// The first piece, or nothing.
    pub fn first(&self) -> &str {
        self.data.first().map_or("", |(_, text)| text)
    }

    pub fn piece(&self, at: usize) -> &str {
        self.data.get(at).map_or("", |(_, text)| text)
    }

    pub fn number(&self, name: &str) -> u64 {
        let piece = self.data.iter().find(|(own, _)| own == name);
        piece.and_then(|(_, text)| text.parse().ok()).unwrap_or(0)
    }
}

/// From the XML that Windows gives.
pub fn read(xml: &str) -> Option<Event> {
    let one = |pattern: &str| {
        let found = Regex::new(pattern).expect("a constant").captures(xml)?;
        Some(found[1].to_string())
    };
    let time = Regex::new(r#"SystemTime=['"](\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d)"#);
    let time = time.expect("a constant").captures(xml)?;
    let number = |index: usize| time[index].parse::<u64>().unwrap_or(0);
    let pieces = Regex::new(r#"<Data(?:\s+Name=['"]([^'"]*)['"])?\s*(?:/>|>([^<]*)</Data>)"#);
    let pieces = pieces.expect("a constant");
    let text = |found: Option<regex_lite::Match>| plain(found.map_or("", |found| found.as_str()));
    Some(Event {
        provider: plain(&one(r#"<Provider\s+Name=['"]([^'"]*)"#)?),
        id: one(r"<EventID[^>]*>(\d+)<")?.parse().ok()?,
        minute: (days(number(1), number(2), number(3)) * 24 + number(4)) * 60 + number(5),
        data: pieces.captures_iter(xml).map(|c| (text(c.get(1)), text(c.get(2)))).collect(),
    })
}

/// Since 1970. For a date that is right.
pub(crate) fn days(year: u64, month: u64, day: u64) -> u64 {
    // the year starts in March, so that the odd day is the last one
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day;
    days.saturating_sub(719_469)
}

fn plain(text: &str) -> String {
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
    text.replace("&apos;", "'").replace("&amp;", "&")
}

pub fn crashes(events: &[Event]) -> Crashes {
    let mut crashes = Crashes::default();
    let mut programs: Vec<(String, u32)> = Vec::new();
    for event in events {
        match (event.provider.as_str(), event.id) {
            ("Microsoft-Windows-Kernel-Power", 41) => {
                let alone = ["BugcheckCode", "PowerButtonTimestamp"];
                crashes.power += u32::from(alone.iter().all(|name| event.number(name) == 0));
            }
            ("disk", 7 | 52) => {
                let Some(number) = disk(event.first()) else { continue };
                if event.id == 52 {
                    crashes.warned.push(number);
                } else {
                    add(&mut crashes.reads, |known| *known == number, number);
                }
            }
            ("Display", 4101) | ("nvlddmkm", 153) => crashes.graphics += 1,
            ("Microsoft-Windows-WHEA-Logger", _) => crashes.hardware += 1,
            ("Microsoft-Windows-Resource-Exhaustion-Detector", 2004) => crashes.out_of_memory += 1,
            ("Application Error", 1000) | ("Application Hang", 1002) => {
                let name = event.first();
                if !name.is_empty() {
                    let same = |known: &String| known.eq_ignore_ascii_case(name);
                    add(&mut programs, same, name.to_string());
                }
            }
            _ => {}
        }
    }
    crashes.reads.sort_unstable();
    programs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    crashes.programs = programs;
    let blue = blues(events).into_iter();
    crashes.blue = blue.map(|(_, code)| Blue { code, cause: cause(code) }).collect();
    crashes
}

/// The minute and the code of each blue screen, the oldest first.
pub(crate) fn blues(events: &[Event]) -> Vec<(u64, u32)> {
    let code = |event: &Event| match (event.provider.as_str(), event.id) {
        ("Microsoft-Windows-Kernel-Power", 41) => {
            Some(event.number("BugcheckCode") as u32).filter(|code| *code != 0)
        }
        ("Microsoft-Windows-WER-SystemErrorReporting", 1001) => {
            let code = event.first().split_whitespace().next()?;
            u32::from_str_radix(code.trim_start_matches("0x"), 16).ok()
        }
        _ => None,
    };
    once(events.iter().filter_map(|event| Some((event.minute, code(event)?))).collect())
}

fn add<T>(list: &mut Vec<(T, u32)>, same: impl Fn(&T) -> bool, new: T) {
    match list.iter_mut().find(|(known, _)| same(known)) {
        Some((_, times)) => *times += 1,
        None => list.push((new, 1)),
    }
}

/// Windows writes each blue screen in two places when it starts again.
fn once(mut all: Vec<(u64, u32)>) -> Vec<(u64, u32)> {
    const SAME_MINUTES: u64 = 15;
    all.sort_unstable();
    let mut kept: Vec<(u64, u32)> = Vec::new();
    for (minute, code) in all {
        let is_known = kept.iter().any(|(m, c)| *c == code && minute - m <= SAME_MINUTES);
        if !is_known {
            kept.push((minute, code));
        }
    }
    kept
}

/// What each code usually comes from. For the rest it can be anything, most of the times a driver.
fn cause(code: u32) -> Cause {
    match code {
        0x113 | 0x116 | 0x117 | 0x119 | 0xea => Cause::Graphics,
        0x124 | 0x9c => Cause::Hardware,
        0x1a | 0x4e | 0x12b => Cause::Memory,
        0x7a | 0x24 | 0x77 | 0xf4 => Cause::Disk,
        _ => Cause::Other,
    }
}

/// `\Device\Harddisk1\DR1`
fn disk(device: &str) -> Option<u32> {
    let rest = device.strip_prefix(r"\Device\Harddisk")?;
    rest.split('\\').next()?.parse().ok()
}
