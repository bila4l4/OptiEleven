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

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// VirusTotal does not accept the key.
    Key,
    /// Of a minute, a day or a month: it uses the same words for the three.
    Limit,
    Offline,
    Slow,
    Proxy,
    Down,
    Strange,
}

/// `Ok(None)`: it has never seen the file. The words of VirusTotal decide, not only the number:
/// the page of a hotel or of a company answers with the same numbers.
pub fn reply(status: u32, text: &str, now: u64) -> Result<Option<Known>, Trouble> {
    if status == 200 {
        return read(text, now).map(Some).ok_or(Trouble::Strange);
    }
    let all: Value = serde_json::from_str(text).unwrap_or_default();
    let code = all.get("error").and_then(|error| error.get("code")).and_then(Value::as_str);
    match (status, code.unwrap_or_default()) {
        (_, "NotFoundError") => Ok(None),
        (
            _,
            "WrongCredentialsError"
            | "AuthenticationRequiredError"
            | "UserNotActiveError"
            | "ForbiddenError",
        ) => Err(Trouble::Key),
        (429, _) => Err(Trouble::Limit),
        (407, _) => Err(Trouble::Proxy),
        (500.., _) => Err(Trouble::Down),
        _ => Err(Trouble::Strange),
    }
}
