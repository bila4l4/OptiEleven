//! From what is known of a file to a number from 0 to 100, a word and a reason. The number is ours, not VirusTotal's.

use super::name::{Kind, Trick};
use super::virustotal::Known;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signature {
    /// Windows trusts it. Who signed it.
    Valid(String),
    None,
    /// The file is not the one that was signed.
    Changed,
    /// The certificate was withdrawn, or Windows distrusts it on purpose.
    Withdrawn,
    /// There is one, but Windows does not know who gave it, or it ran out.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Defender {
    Clean,
    /// The name of the threat, if it says it.
    Threat(Option<String>),
    /// Another antivirus is in charge, or there is none.
    Off,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engines {
    Known(Known),
    /// VirusTotal has never seen the file.
    Unknown,
    NotAsked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub kind: Kind,
    pub trick: Option<Trick>,
    pub from_internet: bool,
    pub signature: Signature,
    pub defender: Defender,
    pub engines: Engines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Safe,
    ProbablySafe,
    Suspicious,
    Dangerous,
}

impl Word {
    pub fn of(points: u8) -> Self {
        match points {
            85.. => Self::Safe,
            60.. => Self::ProbablySafe,
            25.. => Self::Suspicious,
            _ => Self::Dangerous,
        }
    }
}

/// What decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Defender,
    ManyEngines,
    Trick(Trick),
    Withdrawn,
    Changed,
    SomeEngines,
    /// One or two, on a file that is signed: often a mistake.
    FewEngines,
    New,
    CleanSigned,
    Clean,
    CleanUnsigned,
    NobodySigned,
    NobodyProgram,
    NobodyPackage,
    Nobody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub points: u8,
    pub word: Word,
    pub why: Why,
}

/// From here on it is a threat for the antivirus programs, not a mistake of some.
const MANY: u32 = 5;
/// With fewer answers, "nobody flags it" means nothing.
const ENOUGH: u32 = 40;
/// A new threat takes some days to be known.
const NEW_DAYS: u64 = 7;
/// Taken away when no antivirus has looked at it.
const NO_ANTIVIRUS: u8 = 15;

pub fn answer(facts: &Facts) -> Answer {
    let (points, why) = decide(facts);
    Answer { points, word: Word::of(points), why }
}

/// The first thing that fits decides, from the worst to the best.
fn decide(facts: &Facts) -> (u8, Why) {
    let known = match &facts.engines {
        Engines::Known(known) => Some(known),
        Engines::Unknown | Engines::NotAsked => None,
    };
    let flagged = known.map_or(0, |known| known.flagged);
    let signed = matches!(facts.signature, Signature::Valid(_));
    if matches!(facts.defender, Defender::Threat(_)) {
        return (2, Why::Defender);
    }
    if flagged >= MANY {
        let less = u8::try_from(flagged / 4).unwrap_or(u8::MAX);
        return (20_u8.saturating_sub(less).max(1), Why::ManyEngines);
    }
    if let Some(trick) = facts.trick {
        return (10, Why::Trick(trick));
    }
    match facts.signature {
        Signature::Withdrawn => return (15, Why::Withdrawn),
        Signature::Changed => return (30, Why::Changed),
        Signature::Valid(_) | Signature::None | Signature::Unknown => {}
    }
    match flagged {
        0 => {}
        1..=2 if signed => return (62, Why::FewEngines),
        1..=2 => return (50, Why::SomeEngines),
        _ => return (41, Why::SomeEngines),
    }
    if let Some(known) = known.filter(|known| known.asked >= ENOUGH) {
        return match facts.kind {
            _ if known.days.is_some_and(|days| days < NEW_DAYS) => (74, Why::New),
            _ if signed => (97, Why::CleanSigned),
            Kind::Program => (87, Why::CleanUnsigned),
            Kind::Package | Kind::Other => (94, Why::Clean),
        };
    }
    let (points, why) = match facts.kind {
        _ if signed => (74, Why::NobodySigned),
        Kind::Program => (45, Why::NobodyProgram),
        Kind::Package if facts.from_internet => (55, Why::NobodyPackage),
        Kind::Package | Kind::Other => (70, Why::Nobody),
    };
    let looked = facts.defender == Defender::Clean;
    (if looked { points } else { points - NO_ANTIVIRUS }, why)
}
