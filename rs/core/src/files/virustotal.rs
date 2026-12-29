//! What VirusTotal answers about a file.

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    /// How many antivirus programs flag it.
    pub flagged: u32,
    /// How many looked at it. The ones that could not, do not count.
    pub asked: u32,
    /// How long ago it was seen for the first time.
    pub days: Option<u64>,
}

/// `now` in seconds since 1970. `None`: it is not an answer.
pub fn read(text: &str, now: u64) -> Option<Known> {
    let all: Value = serde_json::from_str(text).ok()?;
    let file = all.get("data")?.get("attributes")?;
    let stats = file.get("last_analysis_stats")?.as_object()?;
    let sum = |names: &[&str]| {
        let numbers = names.iter().filter_map(|name| stats.get(*name)?.as_u64());
        u32::try_from(numbers.sum::<u64>()).unwrap_or(u32::MAX)
    };
    let flagged = sum(&["malicious", "suspicious"]);
    let asked = flagged.saturating_add(sum(&["harmless", "undetected"]));
    let first = file.get("first_submission_date").and_then(Value::as_u64);
    Some(Known { flagged, asked, days: first.map(|first| days(first, now)) })
}

fn days(first: u64, now: u64) -> u64 {
    now.saturating_sub(first) / (24 * 60 * 60)
}

/// The keys are 64 hexadecimal digits. Nothing else is ever sent as one.
pub fn is_key(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}
