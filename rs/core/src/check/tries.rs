//! Whether an update of Windows does not go in, from what Windows wrote of each time.

use super::facts::Failed;

/// One time that Windows tried to put an update.
pub struct Try {
    pub title: String,
    /// From 1970, with its hour.
    pub day: f64,
    pub ok: bool,
    pub code: i32,
}

/// The newest one that did not go in. Not if it went in later, if a newer one did, or if it was long ago: Windows tries again by
/// itself, and what is old was solved in another way.
pub fn failed(tries: &[Try], today: f64) -> Option<Failed> {
    const OLD: f64 = 30.0;
    /// One of .NET can go in minutes after the one of Windows failed.
    const SAME: f64 = 1.0;
    let bad = tries.iter().filter(|one| !one.ok && today - one.day <= OLD);
    let last = bad.max_by(|a, b| a.day.total_cmp(&b.day))?;
    if last.code == 0 {
        return None;
    }
    let name = kb(&last.title)?;
    let solved = tries.iter().any(|one| {
        one.ok && (one.day > last.day + SAME || one.day >= last.day && kb(&one.title) == Some(name))
    });
    let failed = Failed { name: name.into(), code: format!("{:#010x}", last.code) };
    (!solved).then_some(failed)
}

/// `KB5135566`, from the name of the update.
fn kb(title: &str) -> Option<&str> {
    let (at, _) = title
        .match_indices("KB")
        .find(|(at, _)| title[at + 2..].starts_with(|c: char| c.is_ascii_digit()))?;
    let digits = title[at + 2..].bytes().take_while(u8::is_ascii_digit).count();
    Some(&title[at..at + 2 + digits])
}
