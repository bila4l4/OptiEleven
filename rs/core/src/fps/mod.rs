//! How many images a game draws in a second, what holds it back, and the measures of before.
//!
//! PresentMon (Intel, MIT) writes down each image from what Windows already says. The game is not touched.

pub mod live;
pub mod record;

use std::collections::BTreeMap;
use std::io::{self, BufRead};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The name of the measure in what is said.
pub const MEASURE: &str = "fps|measure";
/// With fewer images than these, there is nothing to say.
const ENOUGH: u32 = 100;
/// The programs with the most images. The rest are not of interest.
const MOST: usize = 8;
/// How many measures are kept.
pub const KEPT: usize = 50;

/// What one program has drawn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Drawn {
    /// `game.exe`
    pub program: String,
    pub process: u32,
    pub images: u32,
    pub seconds: f64,
    /// The average.
    pub fps: f64,
    /// The average of the slowest images, one of every hundred.
    pub low: f64,
    /// How much of the time the graphics card was working for it, in %.
    pub gpu: Option<f64>,
    /// The images of each second.
    pub line: Vec<u16>,
}

/// The file of PresentMon. Its columns go by their name: they change with the version.
pub fn read(mut file: impl BufRead) -> io::Result<Vec<Drawn>> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "not of PresentMon");
    let mut line = String::new();
    file.read_line(&mut line)?;
    let names: Vec<String> =
        line.trim_start_matches('\u{feff}').trim().split(',').map(str::to_lowercase).collect();
    let column = |name: &str| names.iter().position(|one| one == name);
    let program = column("application").ok_or_else(bad)?;
    let process = column("processid").ok_or_else(bad)?;
    let chain = column("swapchainaddress").ok_or_else(bad)?;
    let time = column("msbetweenpresents").ok_or_else(bad)?;
    // not every record has it
    let gpu = column("msgpuactive");

    let mut all: BTreeMap<(u32, String), (String, Vec<f64>, f64)> = BTreeMap::new();
    loop {
        line.clear();
        if file.read_line(&mut line)? == 0 {
            break;
        }
        let parts: Vec<&str> = line.trim_end().split(',').collect();
        // the last one can be cut
        if parts.len() != names.len() {
            continue;
        }
        let number = |column: usize| parts[column].parse::<f64>().ok().filter(|n| n.is_finite());
        let (Some(time), Ok(process)) = (number(time).filter(|t| *t > 0.0), parts[process].parse())
        else {
            continue;
        };
        let one = all
            .entry((process, parts[chain].into()))
            .or_insert_with(|| (parts[program].into(), Vec::new(), 0.0));
        one.1.push(time);
        one.2 += gpu.and_then(number).unwrap_or(0.0).max(0.0);
    }
    let mut all: Vec<Drawn> = all
        .into_iter()
        .map(|((process, _), (program, times, gpu))| drawn(program, process, times, gpu))
        .collect();
    all.sort_by_key(|one| std::cmp::Reverse(one.images));
    all.truncate(MOST);
    Ok(all)
}

/// `times`: the milliseconds of each image. There is at least one.
fn drawn(program: String, process: u32, mut times: Vec<f64>, gpu: f64) -> Drawn {
    let all: f64 = times.iter().sum();
    let mut line = vec![0_u16; (all / 1000.0) as usize];
    let mut now = 0.0;
    for time in &times {
        now += time;
        // the last second is not whole
        if let Some(second) = line.get_mut((now / 1000.0) as usize) {
            *second = second.saturating_add(1);
        }
    }
    let images = times.len();
    let slow = images.div_ceil(100);
    times.sort_by(|a, b| b.total_cmp(a));
    let slowest: f64 = times[..slow].iter().sum();
    let tenth = |value: f64| (value * 10.0).round() / 10.0;
    Drawn {
        program,
        process,
        images: images as u32,
        seconds: tenth(all / 1000.0),
        fps: tenth(1000.0 * images as f64 / all),
        low: tenth(1000.0 * slow as f64 / slowest),
        gpu: (gpu > 0.0).then(|| (100.0 * gpu / all).round().min(100.0)),
        line,
    }
}

/// The game is what was in front most of the time. `front`: the process and how many times it was seen there.
/// `own`: this window, which is never the answer.
pub fn game<'a>(all: &'a [Drawn], front: &BTreeMap<u32, u32>, own: u32) -> Option<&'a Drawn> {
    let first = front.iter().max_by_key(|(_, times)| **times).map(|(process, _)| *process);
    if first == Some(own) {
        return None;
    }
    let is_game = |one: &&Drawn| {
        let name = one.program.to_lowercase();
        one.process != own && !matches!(name.as_str(), "dwm.exe" | "explorer.exe")
    };
    let mut games = all.iter().filter(is_game);
    // the games of the Store draw in one process and their window is of another: then, the one that drew the most
    let found = games.clone().find(|one| Some(one.process) == first).or_else(|| games.next());
    found.filter(|one| one.images >= ENOUGH)
}

/// What holds the game back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Graphics,
    /// The screen, or a limit of the game.
    Cap,
    Processor,
    Nothing,
}

impl Limit {
    /// As 2.9 writes them.
    pub fn id(self) -> &'static str {
        match self {
            Self::Graphics => "gpu",
            Self::Cap => "cap",
            Self::Processor => "cpu",
            Self::Nothing => "even",
        }
    }

    pub fn of(id: &str) -> Option<Self> {
        [Self::Graphics, Self::Cap, Self::Processor, Self::Nothing]
            .into_iter()
            .find(|limit| limit.id() == id)
    }
}

/// `screens`: the Hz of each one.
pub fn limit(gpu: Option<f64>, fps: f64, screens: &[f64]) -> Option<Limit> {
    let gpu = gpu.filter(|gpu| *gpu > 0.0)?;
    let is_of_screen = |hz: &f64| *hz > 1.0 && (fps - hz).abs() <= hz * 0.02;
    Some(match gpu {
        90.0.. => Limit::Graphics,
        _ if screens.iter().any(is_of_screen) => Limit::Cap,
        ..80.0 => Limit::Processor,
        _ => Limit::Nothing,
    })
}

/// A program and how much of the whole processor it was using, in %.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Busy {
    pub name: String,
    pub percent: f64,
}

/// Seconds of processor that each one has used: process and name.
pub type Times = BTreeMap<(u32, String), f64>;

/// The three that used the most processor between two moments. Neither the game nor what Windows needs to draw it.
pub fn busy(
    before: &Times,
    after: &Times,
    seconds: f64,
    cores: usize,
    game: &str,
    own: u32,
) -> Vec<Busy> {
    const NOT_THESE: [&str; 7] = [
        "system idle process",
        "system",
        "dwm.exe",
        "csrss.exe",
        "audiodg.exe",
        "wmiprvse.exe",
        "presentmon-2.6.1-x64.exe",
    ];
    let mut all: BTreeMap<&str, f64> = BTreeMap::new();
    for ((process, name), time) in after {
        let small = name.to_lowercase();
        let is_ours = *process == own || small.starts_with("optieleven");
        if is_ours || small == game.to_lowercase() || NOT_THESE.contains(&small.as_str()) {
            continue;
        }
        // one that was not there opened in between
        let first = before.get(&(*process, name.clone())).copied().unwrap_or(0.0);
        *all.entry(name).or_default() += (time - first).max(0.0);
    }
    let whole = (seconds * cores as f64).max(0.001);
    let percent = |time: f64| (100.0 * time / whole).round();
    let mut all: Vec<Busy> = all
        .into_iter()
        .map(|(name, time)| Busy { name: name.into(), percent: percent(time) })
        .filter(|one| one.percent >= 2.0)
        .collect();
    all.sort_by(|a, b| b.percent.total_cmp(&a.percent));
    all.truncate(3);
    all
}

/// The worst that was seen of what makes a game stutter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    /// The memory of a card of its own, in %, and how much it has.
    pub card: Option<(f64, f64)>,
    pub heat: Option<u32>,
    /// The memory that was left, in GB.
    pub free: Option<f64>,
}

impl Load {
    pub fn add(&mut self, other: Self) {
        self.card = match (self.card, other.card) {
            (Some(a), Some(b)) => Some(if b.0 > a.0 { b } else { a }),
            (a, b) => a.or(b),
        };
        self.heat = self.heat.max(other.heat);
        self.free = match (self.free, other.free) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }
}

/// A measure, as it is kept. The names are the ones of 2.9, which left its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct Measure {
    pub time: String,
    pub game: String,
    pub fps: f64,
    pub low: f64,
    pub seconds: Option<f64>,
    /// How many tweaks were on.
    pub tweaks: Option<u32>,
    pub gpu: Option<f64>,
    pub limit: Option<String>,
    pub busy: Option<Vec<Busy>>,
    pub vram: Option<f64>,
    pub vram_gb: Option<f64>,
    pub free_gb: Option<f64>,
    pub temp: Option<f64>,
    pub line: Option<Vec<u16>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Better,
    Same,
    Worse,
}

/// Against the one before of the same game, in %. Two measures of the same thing are never equal: less than 3 % says nothing.
pub fn change(now: f64, before: f64) -> Option<(f64, Verdict)> {
    if before <= 0.0 {
        return None;
    }
    let percent = (1000.0 * (now - before) / before).round() / 10.0;
    let verdict = match percent {
        ..=-3.0 => Verdict::Worse,
        3.0.. => Verdict::Better,
        _ => Verdict::Same,
    };
    Some((percent, verdict))
}

/// The newest first. A file that cannot be read has none.
pub fn load(file: &Path) -> Vec<Measure> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    // one by one: a strange one does not lose the rest
    let all: Vec<serde_json::Value> =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
    let all = all.into_iter().filter_map(|one| serde_json::from_value::<Measure>(one).ok());
    all.filter(|one| !one.game.is_empty() && one.fps > 0.0).collect()
}

/// Whole or nothing.
pub fn save(file: &Path, all: &[Measure]) -> io::Result<()> {
    let new = file.with_extension("json.new");
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(&new, serde_json::to_vec(&all[..all.len().min(KEPT)])?)?;
    std::fs::rename(&new, file)
}
