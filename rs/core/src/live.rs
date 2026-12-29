//! How the PC is right now: memory, what is in front, and how much each program works.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::System::Diagnostics::Debug::Beep;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::check::heat;
use crate::check::read::{is_own, maker_of, screens, text, word};
use crate::fps::{Load, Times};
use crate::wmi;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    /// What a program can have without anything being taken from another.
    pub free: u64,
}

pub fn memory() -> Memory {
    let size = size_of::<MEMORYSTATUSEX>() as u32;
    let mut now = MEMORYSTATUSEX { dwLength: size, ..Default::default() };
    // SAFETY: the structure says its size.
    match unsafe { GlobalMemoryStatusEx(&mut now) } {
        Ok(()) => Memory { total: now.ullTotalPhys, free: now.ullAvailPhys },
        Err(_) => Memory::default(),
    }
}

/// The process of the window that the person is using.
pub fn front() -> Option<u32> {
    let mut process = 0;
    // SAFETY: the place lives through the call.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    (process != 0).then_some(process)
}

/// WMI also sees the protected ones, like the antivirus.
pub fn times() -> Times {
    let names = ["ProcessId", "Name", "KernelModeTime", "UserModeTime"];
    let all = wmi::all(r"ROOT\CIMV2", "Win32_Process", names).unwrap_or_default();
    let one = |[id, name, kernel, user]: [VARIANT; 4]| {
        // the large numbers come as text, in parts of 100 nanoseconds
        let time = |value| word(value).parse::<u64>().ok();
        let id = i32::try_from(&id).ok()?.cast_unsigned();
        Some(((id, word(&name)), (time(&kernel)? + time(&user)?) as f64 / 1e7))
    };
    all.into_iter().filter_map(one).collect()
}

/// It takes some tens of milliseconds: not to be asked all the time while something is measured.
pub fn load() -> Load {
    const GB: f64 = (1_u64 << 30) as f64;
    let free = memory().free;
    let cards = cards();
    let own =
        cards.iter().filter(|card| card.own && card.memory > 0).max_by_key(|card| card.memory);
    Load {
        card: own.and_then(|card| {
            let (used, all) = (card.used()? as f64, card.memory as f64);
            Some(((100.0 * used / all).round().min(100.0), (all / GB).round()))
        }),
        heat: cards.iter().filter_map(|card| card.heat).max(),
        free: (free > 0).then(|| (free as f64 / GB * 10.0).round() / 10.0),
    }
}

/// A graphics card as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    /// As the counters of Windows write it.
    pub(crate) place: String,
    /// Of its own. The ones inside the processor use the memory of the PC, and theirs is always full.
    pub own: bool,
    pub memory: u64,
    pub heat: Option<u32>,
}

impl Card {
    fn used(&self) -> Option<u64> {
        let class = "Win32_PerfRawData_GPUPerformanceCounters_GPUAdapterMemory";
        let all = wmi::all(
            r"ROOT\CIMV2",
            &format!("{class} WHERE Name LIKE '{}%'", self.place.replace('_', "[_]")),
            ["DedicatedUsage"],
        );
        let number = |[value]: [VARIANT; 1]| word(&value).parse::<u64>().ok();
        let all: Vec<u64> = all.ok()?.into_iter().filter_map(number).collect();
        (!all.is_empty()).then(|| all.iter().sum())
    }
}

pub fn cards() -> Vec<Card> {
    // SAFETY: no pointers of ours.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Vec::new() };
    // SAFETY: the factory is alive, and it says when there are no more.
    let all = (0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok());
    // SAFETY: the adapter is alive.
    let about = all.filter_map(|adapter| unsafe { adapter.GetDesc1() }.ok());
    // the one that Windows draws with when there is no card
    const SOFTWARE: u32 = 0x1414;
    about
        .filter(|about| about.VendorId != SOFTWARE)
        .map(|about| {
            let name = text(&about.Description);
            let place = about.AdapterLuid;
            Card {
                own: is_own(&name, maker_of(about.VendorId)),
                name,
                place: format!("luid_0x{:08X}_0x{:08X}", place.HighPart, place.LowPart),
                memory: about.DedicatedVideoMemory as u64,
                heat: heat::one(place),
            }
        })
        .collect()
}

/// What was seen of the PC while a game was measured.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// When it began.
    pub time: String,
    /// The processes that were in front, and how many times each one was seen there.
    pub front: std::collections::BTreeMap<u32, u32>,
    pub before: Times,
    pub after: Times,
    pub seconds: f64,
    pub cores: usize,
    pub load: Load,
    /// The Hz of each screen.
    pub screens: Vec<f64>,
    /// This window.
    pub own: u32,
}

/// Looks until it is told to stop.
pub fn watch(stop: &AtomicBool) -> Seen {
    const EACH: Duration = Duration::from_millis(500);
    /// The slow readings, every so many of the others.
    const SLOW: u32 = 10;
    let mut seen = Seen {
        time: crate::time::now(),
        cores: std::thread::available_parallelism().map_or(1, usize::from),
        screens: screens().into_iter().flatten().map(|one| f64::from(one.hz)).collect(),
        own: std::process::id(),
        before: times(),
        ..Seen::default()
    };
    let start = Instant::now();
    for turn in 0.. {
        if let Some(front) = front() {
            *seen.front.entry(front).or_default() += 1;
        }
        // not at the very start: the game may still be coming to the front
        if turn % SLOW == SLOW - 1 {
            seen.load.add(load());
        }
        if stop.load(Relaxed) {
            break;
        }
        std::thread::sleep(EACH);
    }
    seen.seconds = start.elapsed().as_secs_f64();
    seen.after = times();
    seen
}

/// The person is in the game and does not see the window: one sound to start, two when it ends.
pub fn sound(starts: bool) {
    let tones: &[u32] = if starts { &[880] } else { &[660, 880] };
    for tone in tones {
        // SAFETY: no pointers.
        let _ = unsafe { Beep(*tone, 180) };
    }
}
