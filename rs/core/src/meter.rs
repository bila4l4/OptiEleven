//! The PC while the person looks at it: how much the processor and the graphics card work, and what is left of the memory
//! and of the disk of Windows.

use windows::Win32::Foundation::{ERROR_SUCCESS, FILETIME};
use windows::Win32::System::Performance::{
    PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{PCWSTR, w};

use crate::check::read::{volume, windows_folder};
use crate::live::{Card, Memory, cards, memory};

/// How it is at a moment. `None`: Windows does not say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pulse {
    /// In percent, like the one of the card.
    pub processor: Option<f64>,
    pub card: Option<Graphics>,
    pub memory: Memory,
    pub disk: Option<Disk>,
}

impl Pulse {
    /// Whether a person would not see the change: drawing it again costs more than measuring it.
    pub fn is_like(&self, other: &Self) -> bool {
        const POINTS: f64 = 2.0;
        const BYTES: u64 = 50 << 20;
        let close = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() < POINTS,
            (a, b) => a == b,
        };
        let near = |a: u64, b: u64| a.abs_diff(b) < BYTES;
        let card = match (&self.card, &other.card) {
            (Some(a), Some(b)) => {
                a.name == b.name
                    && close(a.busy, b.busy)
                    && close(a.heat.map(f64::from), b.heat.map(f64::from))
            }
            (a, b) => a == b,
        };
        let disk = match (&self.disk, &other.disk) {
            (Some(a), Some(b)) => a.letter == b.letter && a.size == b.size && near(a.free, b.free),
            (a, b) => a == b,
        };
        card && disk
            && close(self.processor, other.processor)
            && self.memory.total == other.memory.total
            && near(self.memory.free, other.memory.free)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graphics {
    pub name: String,
    pub busy: Option<f64>,
    pub heat: Option<u32>,
}

/// The one of Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disk {
    pub letter: char,
    pub free: u64,
    pub size: u64,
}

impl Disk {
    /// So full that Windows and the games feel it.
    pub fn is_low(self) -> bool {
        const FEW: u64 = 30 << 30;
        self.free < self.size / 10 && self.free < FEW
    }
}

/// It compares each reading with the one before, so the first says nothing of the processor.
#[derive(Default)]
pub struct Meter {
    before: Option<[u64; 2]>,
    engines: Option<Engines>,
}

impl Meter {
    pub fn new() -> Self {
        Self { before: None, engines: Engines::open() }
    }

    pub fn read(&mut self) -> Pulse {
        let now = work();
        let processor = self.before.zip(now).and_then(|(before, now)| share(before, now));
        self.before = now;
        let engines = self.engines.as_ref().map(Engines::read).unwrap_or_default();
        let all = cards();
        // the one for the games, if there is one
        let best = all.iter().max_by_key(|card| (card.own, card.memory));
        let letter = windows_folder().to_string_lossy().chars().next();
        let disk = letter.and_then(volume);
        Pulse {
            processor,
            card: best.map(|card: &Card| Graphics {
                name: card.name.clone(),
                busy: busiest(&engines, &card.place),
                heat: card.heat,
            }),
            memory: memory(),
            disk: disk.map(|it| Disk { letter: it.letter, free: it.free, size: it.size }),
        }
    }
}

/// The time without work and all the time, of all the cores together.
fn work() -> Option<[u64; 2]> {
    let (mut idle, mut kernel, mut user) =
        (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: the places live through the call.
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let number =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    // the one of the kernel has the idle one inside
    Some([number(idle), number(kernel) + number(user)])
}

/// How much of the time there was work, in percent.
pub fn share(before: [u64; 2], now: [u64; 2]) -> Option<f64> {
    let idle = now[0].checked_sub(before[0])? as f64;
    let all = now[1].checked_sub(before[1]).filter(|all| *all > 0)? as f64;
    Some((100.0 * (1.0 - idle / all)).clamp(0.0, 100.0))
}

/// As the Task Manager says it: the part of the card that works the most, with what all the programs ask of it. The
/// names are like `pid_4_luid_0x00000000_0x0000D1D8_phys_0_eng_3_engtype_3D`.
pub fn busiest(engines: &[(String, f64)], place: &str) -> Option<f64> {
    let place = place.to_lowercase();
    let mut parts = std::collections::BTreeMap::<String, f64>::new();
    for (name, busy) in engines {
        let name = name.to_lowercase();
        if let Some(at) = name.find(&place) {
            *parts.entry(name[at..].into()).or_default() += busy;
        }
    }
    parts.into_values().reduce(f64::max).map(|busy| busy.clamp(0.0, 100.0))
}

/// The counters of the parts of the graphics cards.
struct Engines {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl Engines {
    fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: the place lives through the call.
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != ERROR_SUCCESS.0 {
            return None;
        }
        // from here it is closed when it is dropped
        let mut new = Self { query, counter: PDH_HCOUNTER::default() };
        let path = w!(r"\GPU Engine(*)\Utilization Percentage");
        // SAFETY: the query is open.
        let done = unsafe { PdhAddEnglishCounterW(new.query, path, 0, &mut new.counter) };
        if done != ERROR_SUCCESS.0 {
            return None;
        }
        new.collect();
        Some(new)
    }

    fn collect(&self) -> bool {
        // SAFETY: the query is open.
        unsafe { PdhCollectQueryData(self.query) == ERROR_SUCCESS.0 }
    }

    fn read(&self) -> Vec<(String, f64)> {
        let mut all = Vec::new();
        if !self.collect() {
            return all;
        }
        const ITEM: usize = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let (mut size, mut count) = (0, 0);
        // SAFETY: the first call only asks for the size. The second one gets a buffer of that size, aligned for the
        // structure, and Windows writes `count` of them at its start, with their names inside the same buffer.
        unsafe {
            let ask = |size: &mut u32, count: &mut u32, to| {
                PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, size, count, to)
            };
            if ask(&mut size, &mut count, None) != PDH_MORE_DATA {
                return all;
            }
            let mut buffer =
                vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(ITEM)];
            size = (buffer.len() * ITEM) as u32;
            let first = buffer.as_mut_ptr();
            if ask(&mut size, &mut count, Some(first)) != ERROR_SUCCESS.0 {
                return all;
            }
            for item in std::slice::from_raw_parts(first, (count as usize).min(buffer.len())) {
                if item.FmtValue.CStatus == PDH_CSTATUS_VALID_DATA
                    && let Ok(name) = item.szName.to_string()
                {
                    all.push((name, item.FmtValue.Anonymous.doubleValue));
                }
            }
        }
        all
    }
}

impl Drop for Engines {
    fn drop(&mut self) {
        // SAFETY: it was opened here, and nobody uses it after this.
        unsafe { PdhCloseQuery(self.query) };
    }
}
