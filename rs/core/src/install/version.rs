use std::fmt::{Display, Formatter, Result as Written};
use std::path::Path;

/// Of a release: from two to four numbers. One of a trial (`v3.0.0-beta`) is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 4]);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut numbers = [0; 4];
        let mut count = 0;
        for part in text.strip_prefix('v').unwrap_or(text).split('.') {
            let is_number =
                (1..=5).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
            *numbers.get_mut(count)? = is_number.then(|| part.parse().ok())??;
            count += 1;
        }
        (count >= 2).then_some(Self(numbers))
    }

    /// The one of the copy in `folder`, that its `version.txt` says.
    pub fn at(folder: &Path) -> Option<Self> {
        Self::parse(std::fs::read_to_string(folder.join("version.txt")).ok()?.trim())
    }
}

impl Display for Version {
    fn fmt(&self, to: &mut Formatter) -> Written {
        let [a, b, c, d] = self.0;
        write!(to, "{a}.{b}.{c}")?;
        if d > 0 { write!(to, ".{d}") } else { Ok(()) }
    }
}
