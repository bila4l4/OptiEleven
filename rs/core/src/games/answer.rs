//! Whether this PC can run a game, and at what quality. It is an estimate: it compares parts, it does not measure.

use serde::{Deserialize, Serialize};

use super::parts::{self, Brand, Cpu, Gpu};
use super::requirements::Needs;

/// The names are the ones that Windows gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pc {
    pub gpu: String,
    pub vram: Option<u64>,
    pub cpu: String,
    pub ram: u64,
    /// 10 or 11.
    pub windows: u32,
}

impl Pc {
    pub fn card(&self) -> Option<Gpu> {
        let inside = || self.gpu.contains("Radeon") || self.gpu.contains("Intel");
        // "AMD Radeon(TM) Graphics" is the one inside the processor
        parts::gpu(&self.gpu).or_else(|| inside().then(|| parts::graphics_of(&self.cpu)).flatten())
    }
}

/// What a game asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asks {
    pub min: Needs,
    pub rec: Option<Needs>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quality {
    NotEnough,
    Low,
    Medium,
    High,
    VeryHigh,
}

/// In the order in which they are blamed when two are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Gpu,
    Cpu,
    Ram,
    Windows,
}

/// One part of this PC against what the game asks for. The memory goes in bytes and the rest in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub part: Part,
    pub mine: Option<f64>,
    pub min: Option<f64>,
    pub rec: Option<f64>,
    /// The best that it allows. None: it cannot be compared.
    pub cap: Option<Quality>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    /// None: it is not known.
    pub quality: Option<Quality>,
    /// The part that holds it back. None: nothing does.
    pub limit: Option<Part>,
    pub lines: Vec<Line>,
    /// The parts that the game asks for and that could not be compared.
    pub unknown: Vec<Part>,
    /// The disk space it asks for. It never changes the quality.
    pub disk: Option<u64>,
}

pub fn answer(pc: &Pc, asks: &Asks) -> Answer {
    let rec = asks.rec.as_ref();
    let mut lines = Vec::new();
    let mut unknown = Vec::new();

    let card = pc.card();
    let wants_card = |needs: &Needs| needs.gpu.is_some() || needs.vram.is_some();
    if wants_card(&asks.min) || rec.is_some_and(wants_card) {
        let mine = card.map(|card| card.points);
        let level = |needs: &Needs| card_level(needs, card);
        let (min, rec) = (level(&asks.min), rec.and_then(level));
        let mut cap = mine.and_then(|mine| card_cap(mine, min, rec));
        let shared = card.is_some_and(|card| card.integrated);
        if let (Some(mine), Some(asked), false) = (pc.vram, asks.min.vram, shared)
            && (mine as f64) < asked as f64 * 0.95
        {
            cap = cap.map(|cap| cap.min(Quality::Low));
        }
        lines.push(Line { part: Part::Gpu, mine, min, rec, cap });
    }

    let wants_chip = |needs: &Needs| needs.cpu.is_some();
    if wants_chip(&asks.min) || rec.is_some_and(wants_chip) {
        let chip = parts::cpu(&pc.cpu);
        let mine = chip.map(|chip| chip.points);
        let level = |needs: &Needs| chip_level(needs, chip);
        let (min, rec) = (level(&asks.min), rec.and_then(level));
        let cap = mine.and_then(|mine| other_cap(mine, min, rec, 0.85, 0.9, [1.2, 1.5]));
        lines.push(Line { part: Part::Cpu, mine, min, rec, cap });
    }

    let bytes = |bytes: u64| bytes as f64;
    let (min, more) = (asks.min.ram.map(bytes), rec.and_then(|rec| rec.ram).map(bytes));
    if min.is_some() || more.is_some() {
        let mine = Some(bytes(pc.ram)).filter(|ram| *ram > 0.0);
        let cap = mine.and_then(|mine| other_cap(mine, min, more, 0.95, 0.95, [1.5, 1.9]));
        // half way between the minimum and the recommended is still short of memory
        let cap = cap.map(|cap| if cap == Quality::High { Quality::Medium } else { cap });
        lines.push(Line { part: Part::Ram, mine, min, rec: more, cap });
    }

    unknown.extend(lines.iter().filter(|line| line.cap.is_none()).map(|line| line.part));
    let mut caps: Vec<(Quality, Part)> =
        lines.iter().filter_map(|line| Some((line.cap?, line.part))).collect();
    if asks.min.windows.is_some_and(|asked| pc.windows > 0 && pc.windows < asked) {
        caps.push((Quality::NotEnough, Part::Windows));
    }
    // the first of the lowest ones
    let lowest = caps.into_iter().min_by_key(|(cap, _)| *cap);
    // without the card nobody can say how it looks, but it can be said that something else is missing
    let lowest =
        lowest.filter(|(cap, _)| *cap == Quality::NotEnough || !unknown.contains(&Part::Gpu));
    Answer {
        quality: lowest.map(|(cap, _)| cap),
        limit: lowest.filter(|(cap, _)| *cap < Quality::VeryHigh).map(|(_, part)| part),
        lines,
        unknown,
        disk: asks.min.disk.max(rec.and_then(|rec| rec.disk)),
    }
}

/// The points that a game asks for: the card of the same brand as this one, or the lowest.
fn card_level(needs: &Needs, mine: Option<Gpu>) -> Option<f64> {
    let text = needs.gpu.as_deref().unwrap_or_default();
    let named = parts::gpus(text);
    let brand = mine.map(|mine| mine.brand);
    let inside = mine.is_some_and(|mine| mine.integrated);
    let lowest = |filter: &dyn Fn(&&Gpu) -> bool| {
        named.iter().filter(filter).map(|card| card.points).reduce(f64::min)
    };
    let same = |card: &&Gpu| Some(card.brand) == brand;
    lowest(&|card| same(card) && card.integrated && inside)
        // if one inside a processor is enough, whoever makes it, the others are measured against that one
        .or_else(|| lowest(&|card| card.integrated && inside))
        .or_else(|| lowest(&|card| same(card) && !card.integrated))
        .or_else(|| lowest(&|card| !card.integrated))
        .or_else(|| lowest(&|_| true))
        // "1 GB or more": the cards that had one gigabyte are about 20 points, and the ones of six about 120
        .or_else(|| {
            let memory = needs.vram.or_else(|| super::requirements::size(text))?;
            Some(memory as f64 / (1_u64 << 30) as f64 * 20.0)
        })
}

fn chip_level(needs: &Needs, mine: Option<Cpu>) -> Option<f64> {
    let named = parts::cpus(needs.cpu.as_deref()?);
    let brand: Option<Brand> = mine.map(|mine| mine.brand);
    let lowest = |same: bool| {
        let chips = named.iter().filter(|chip| !same || Some(chip.brand) == brand);
        chips.map(|chip| chip.points).reduce(f64::min)
    };
    lowest(true).or_else(|| lowest(false))
}

fn card_cap(mine: f64, min: Option<f64>, rec: Option<f64>) -> Option<Quality> {
    let (min, steps) = steps(
        min,
        rec,
        |min| [min * 1.4, min * 2.2, min * 3.5],
        |min, rec| [(min * rec).sqrt() * 0.95, rec * 0.9, rec * 1.6],
    )?;
    Some(match () {
        () if mine < min * 0.85 => Quality::NotEnough,
        () if mine >= steps[2] => Quality::VeryHigh,
        () if mine >= steps[1] => Quality::High,
        () if mine >= steps[0] => Quality::Medium,
        () => Quality::Low,
    })
}

/// The processor and the memory do not make a game look better: from what is recommended they no longer count.
fn other_cap(
    mine: f64,
    min: Option<f64>,
    rec: Option<f64>,
    enough: f64,
    all: f64,
    alone: [f64; 2],
) -> Option<Quality> {
    let (min, steps) = steps(
        min,
        rec,
        |min| [min * alone[0], min * alone[1], 0.0],
        |min, rec| [(min * rec).sqrt(), rec * all, 0.0],
    )?;
    Some(match () {
        () if mine >= steps[1] => Quality::VeryHigh,
        () if mine < min * enough => Quality::NotEnough,
        () if mine >= steps[0] => Quality::High,
        () => Quality::Medium,
    })
}

/// The minimum, and from where each quality starts.
fn steps(
    min: Option<f64>,
    rec: Option<f64>,
    alone: impl Fn(f64) -> [f64; 3],
    both: impl Fn(f64, f64) -> [f64; 3],
) -> Option<(f64, [f64; 3])> {
    match (min, rec) {
        (None, None) => None,
        (Some(min), None) => Some((min, alone(min))),
        // some games write only the recommended, and others write them the other way round
        (None, Some(rec)) => Some((rec / 2.0, both(rec / 2.0, rec))),
        (Some(min), Some(rec)) => Some((min.min(rec), both(min.min(rec), rec))),
    }
}
