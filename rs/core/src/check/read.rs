//! Reads the PC. It changes nothing and needs no administrator. What Windows does not say stays as `None`.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Graphics::Gdi::{
    DEVMODEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_MIRRORING_DRIVER,
    DISPLAY_DEVICE_PRIMARY_DEVICE, DISPLAY_DEVICE_STATE_FLAGS, DISPLAY_DEVICEW,
    ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplayDevicesW, EnumDisplaySettingsW,
};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Variant::{VARIANT, VariantGetInt32Elem};
use windows::core::{BSTR, HSTRING, PCWSTR};

use super::facts::{
    Card, Disk, Facts, Health, Maker, Ram, Screen, Shape, Stick, StickKind, Version, Volume,
};
use super::rules::Part;
use super::{events, heat, state};
use crate::games::parts;
use crate::real::RealSystem;
use crate::system::System;
use crate::wmi;

const CIM: &str = r"ROOT\CIMV2";
const STORAGE: &str = r"ROOT\Microsoft\Windows\Storage";

type Put = Box<dyn FnOnce(&mut Facts) + Send>;

/// All at once, each group in its own thread. One that does not answer does not hold the rest: it counts as not read.
pub fn read(looked: &dyn Fn(Part)) -> Facts {
    const MOST: Duration = Duration::from_secs(20);
    let groups: [(Part, fn() -> Put); 14] = [
        (Part::Cpu, || put(cpu(), |facts, cpu| facts.cpu = cpu)),
        (Part::Cpu, || put(state::crashes(), |facts, crashes| facts.crashes = crashes)),
        (Part::Ram, || put(ram(), |facts, ram| facts.ram = ram)),
        (Part::Gpu, || put(cards(), |facts, cards| facts.cards = cards)),
        (Part::Disk(0), || put(disks(), |facts, disks| facts.disks = disks)),
        (Part::Screen, || put(screens(), |facts, screens| facts.screens = screens)),
        (Part::Windows, || {
            put((shape(), battery(), plugged()), |facts, (shape, battery, plugged)| {
                (facts.shape, facts.battery, facts.plugged) = (shape, battery, plugged);
            })
        }),
        (Part::Windows, || {
            put((version(), state::days_on()), |facts, (windows, days_on)| {
                (facts.windows, facts.days_on) = (windows, Some(days_on));
            })
        }),
        (Part::Windows, || put(state::antivirus(), |facts, known| facts.antivirus = known)),
        (Part::Windows, || put(state::firewall(), |facts, on| facts.firewall = on)),
        (Part::Windows, || put(state::updates(), |facts, updates| facts.updates = updates)),
        (Part::Windows, || {
            put(state::startup_and_odd(), |facts, (startup, odd)| {
                (facts.startup, facts.odd) = (startup, odd);
            })
        }),
        (Part::Windows, || put(state::devices(), |facts, devices| facts.devices = devices)),
        (Part::Windows, || put(state::cable(), |facts, cable| facts.cable = cable)),
    ];
    let mut waiting: Vec<Part> = groups.iter().map(|(part, _)| *part).collect();
    let (say, hear) = mpsc::channel();
    for (part, group) in groups {
        let say = say.clone();
        // nobody hears one that comes too late
        std::thread::spawn(move || say.send((part, group())));
    }
    drop(say);
    let mut facts = Facts::default();
    let start = Instant::now();
    // it also ends when all of them have answered
    while let Ok((part, put)) = hear.recv_timeout(MOST.saturating_sub(start.elapsed())) {
        put(&mut facts);
        if let Some(index) = waiting.iter().position(|one| *one == part) {
            waiting.swap_remove(index);
        }
        if !waiting.contains(&part) {
            looked(part);
        }
    }
    facts
}

fn put<T: Send + 'static>(value: T, place: fn(&mut Facts, T)) -> Put {
    Box::new(move |facts| place(facts, value))
}

// ---------- small things

/// Up to the zero that ends it.
pub(crate) fn text(letters: &[u16]) -> String {
    let end = letters.iter().position(|c| *c == 0).unwrap_or(letters.len());
    String::from_utf16_lossy(&letters[..end]).trim().to_string()
}

pub(crate) fn word(value: &VARIANT) -> String {
    let text = BSTR::try_from(value).unwrap_or_default();
    String::from_utf16_lossy(&text).trim().to_string()
}

/// WMI gives the big ones as text and the small ones as whatever it likes.
pub(super) fn number(value: &VARIANT) -> Option<u64> {
    u64::try_from(value).ok().or_else(|| word(value).parse().ok())
}

pub(super) fn is(value: &VARIANT) -> bool {
    bool::try_from(value).unwrap_or(false)
}

/// Of the registry.
pub(super) fn value(path: &str, name: &str) -> Option<serde_json::Value> {
    let state = RealSystem::new(Box::new(|_, _| {})).reg(path, name).ok()?;
    state.exists.then_some(state.value)
}

/// Days since 1970.
pub(super) fn today() -> u32 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (now.as_secs() / 86_400) as u32
}

/// From a date of WMI (`20240612000000.000000-000`) to today. `None`: it is made up (the drivers of Windows say 2006), or the
/// clock is wrong.
pub fn months(date: &str, today: u32) -> Option<u32> {
    let number = |from: usize, to: usize| date.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (number(0, 4)?, number(4, 6)?, number(6, 8)?);
    if year < 2007 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = u64::from(today).checked_sub(events::days(year, month, day))?;
    u32::try_from(days * 12 / 365).ok()
}

// ---------- the parts

fn cpu() -> Option<String> {
    let name =
        value(r"HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString");
    let name = name?.as_str()?.trim().to_string();
    (!name.is_empty()).then_some(name)
}

fn ram() -> Option<Ram> {
    let names = ["Capacity", "ConfiguredClockSpeed", "PartNumber", "FormFactor"];
    let sticks = wmi::all(CIM, "Win32_PhysicalMemory", names).ok()?;
    let sticks = sticks.into_iter().filter_map(|[bytes, speed, part, form]| {
        let kind = match number(&form) {
            Some(8) => StickKind::Desktop,
            Some(12) => StickKind::Laptop,
            _ => StickKind::Other,
        };
        let bytes = number(&bytes).filter(|bytes| *bytes > 0)?;
        let speed = number(&speed).and_then(|speed| u32::try_from(speed).ok()).unwrap_or(0);
        Some(Stick { bytes, speed, part: word(&part), kind })
    });
    let sticks: Vec<_> = sticks.collect();
    let bytes = sticks.iter().map(|stick| stick.bytes).sum();
    (!sticks.is_empty()).then_some(Ram { bytes, sticks })
}

fn maker(pnp: &str) -> Option<Maker> {
    let (_, number) = pnp.split_once("VEN_")?;
    maker_of(u32::from_str_radix(number.get(..4)?, 16).ok()?)
}

/// The number of the maker in each card.
pub(crate) fn maker_of(number: u32) -> Option<Maker> {
    match number {
        0x10DE => Some(Maker::Nvidia),
        0x1002 => Some(Maker::Amd),
        0x8086 => Some(Maker::Intel),
        _ => None,
    }
}

/// Not the one inside the processor: that one has no sockets of its own.
pub(crate) fn is_own(name: &str, maker: Option<Maker>) -> bool {
    match parts::gpu(name) {
        Some(card) => !card.integrated,
        None => maker == Some(Maker::Nvidia),
    }
}

fn cards() -> Option<Vec<Card>> {
    let names = ["Name", "PNPDeviceID", "DriverDate", "InfFilename"];
    let all = wmi::all(CIM, "Win32_VideoController", names).ok()?;
    let mut heats = heat::of_cards();
    let today = today();
    let real = all.into_iter().filter_map(|[name, pnp, date, inf]| {
        let maker = maker(&word(&pnp))?;
        // the one that Windows uses when there is no driver
        if word(&inf).eq_ignore_ascii_case("display.inf") {
            return None;
        }
        let name = word(&name);
        let heat = heats.iter().position(|(known, _)| *known == name);
        Some(Card {
            own: is_own(&name, Some(maker)),
            maker: Some(maker),
            driver_months: months(&word(&date), today),
            heat: heat.map(|index| heats.swap_remove(index).1),
            name,
        })
    });
    let real: Vec<_> = real.collect();
    (!real.is_empty()).then_some(real)
}

pub(crate) fn windows_folder() -> PathBuf {
    // not from the environment of the person, which anybody can change
    let root = value(r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "SystemRoot");
    let root = root.and_then(|root| root.as_str().map(PathBuf::from));
    root.unwrap_or_else(|| r"C:\Windows".into())
}

pub(crate) fn volume(letter: char) -> Option<Volume> {
    let root = HSTRING::from(format!(r"{letter}:\"));
    let (mut free, mut size) = (0, 0);
    // SAFETY: the text and the numbers live through the call.
    unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut size), None) }.ok()?;
    Some(Volume { letter, free, size })
}

fn disks() -> Option<Vec<Disk>> {
    let names = ["DeviceId", "FriendlyName", "HealthStatus", "MediaType", "Size"];
    let disks = wmi::all(STORAGE, "MSFT_PhysicalDisk", names).ok()?;
    let partitions = wmi::all(STORAGE, "MSFT_Partition", ["DiskNumber", "DriveLetter"]);
    let partitions: Vec<_> = partitions.unwrap_or_default().iter().filter_map(partition).collect();
    let of_windows = windows_folder().to_string_lossy().chars().next();
    let disk = |[id, name, health, media, size]: [VARIANT; 5]| {
        let own = number(&id).and_then(|id| u32::try_from(id).ok())?;
        let letters = partitions.iter().filter(|(disk, _)| *disk == own).map(|(_, letter)| *letter);
        let mut letters: Vec<char> = letters.collect();
        // first the one of Windows
        letters.sort_by_key(|letter| (Some(*letter) != of_windows, *letter));
        Some(Disk {
            number: own,
            name: word(&name),
            health: match number(&health) {
                Some(0) => Health::Good,
                Some(1 | 2) => Health::Failing,
                _ => Health::Unknown,
            },
            hard: number(&media) == Some(3),
            size: number(&size).unwrap_or(0),
            windows: letters.first().copied() == of_windows && of_windows.is_some(),
            volumes: letters.into_iter().filter_map(volume).collect(),
        })
    };
    let mut disks: Vec<_> = disks.into_iter().filter_map(disk).collect();
    disks.sort_by_key(|disk| (!disk.windows, disk.number));
    (!disks.is_empty()).then_some(disks)
}

fn partition([disk, letter]: &[VARIANT; 2]) -> Option<(u32, char)> {
    let code = number(letter).and_then(|code| char::from_u32(u32::try_from(code).ok()?));
    // it can also come as a text
    let letter = code.filter(|_| code != Some('\0')).or_else(|| word(letter).chars().next());
    let letter = letter.filter(char::is_ascii_alphabetic)?;
    Some((u32::try_from(number(disk)?).ok()?, letter.to_ascii_uppercase()))
}

pub(crate) fn screens() -> Option<Vec<Screen>> {
    let screens: Vec<_> = devices().filter_map(|device| screen(&device)).collect();
    (!screens.is_empty()).then_some(screens)
}

fn devices() -> impl Iterator<Item = DISPLAY_DEVICEW> {
    (0..).map_while(|index| {
        let mut device =
            DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        // SAFETY: the structure says its size and lives through the call.
        unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0) }
            .as_bool()
            .then_some(device)
    })
}

fn screen(device: &DISPLAY_DEVICEW) -> Option<Screen> {
    let has = |flag: DISPLAY_DEVICE_STATE_FLAGS| device.StateFlags.0 & flag.0 != 0;
    let maker = maker(&text(&device.DeviceID))?;
    if !has(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) || has(DISPLAY_DEVICE_MIRRORING_DRIVER) {
        return None;
    }
    let now = mode(device, ENUM_CURRENT_SETTINGS)?;
    let same = |mode: &DEVMODEW| {
        (mode.dmPelsWidth, mode.dmPelsHeight) == (now.dmPelsWidth, now.dmPelsHeight)
    };
    let modes = (0..).map_while(|index| mode(device, ENUM_DISPLAY_SETTINGS_MODE(index)));
    let best = modes.filter(same).map(|mode| mode.dmDisplayFrequency).max();
    let card = text(&device.DeviceString);
    Some(Screen {
        main: has(DISPLAY_DEVICE_PRIMARY_DEVICE),
        width: now.dmPelsWidth,
        height: now.dmPelsHeight,
        hz: now.dmDisplayFrequency,
        best: best.unwrap_or(0),
        own_card: is_own(&card, Some(maker)),
        card,
    })
}

fn mode(device: &DISPLAY_DEVICEW, which: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY: the name ends in zero, and the structure says its size and lives through the call.
    unsafe { EnumDisplaySettingsW(PCWSTR(device.DeviceName.as_ptr()), which, &mut mode) }
        .as_bool()
        .then_some(mode)
}

pub fn shape() -> Option<Shape> {
    let [kind] = wmi::read(CIM, "Win32_ComputerSystem", ["PCSystemType"]).ok()?;
    if number(&kind) == Some(2) {
        return Some(Shape::Laptop);
    }
    let [boxes] = wmi::read(CIM, "Win32_SystemEnclosure", ["ChassisTypes"]).ok()?;
    // SAFETY: the value is alive.
    let first = unsafe { VariantGetInt32Elem(&boxes, 0) }.ok()?;
    Some(match first {
        3..=7 => Shape::Tower,
        8..=11 | 14 | 30..=32 => Shape::Laptop,
        _ => Shape::Other,
    })
}

fn plugged() -> Option<bool> {
    let mut now = SYSTEM_POWER_STATUS::default();
    // SAFETY: the place lives through the call.
    unsafe { GetSystemPowerStatus(&mut now) }.ok()?;
    // 255: Windows does not know
    (now.ACLineStatus < 2).then_some(now.ACLineStatus == 1)
}

/// What it can hold now, of what it could when it was new. Some makers do not say it.
fn battery() -> Option<u8> {
    let place = r"ROOT\WMI";
    let [new] = wmi::read(place, "BatteryStaticData", ["DesignedCapacity"]).ok()?;
    let [now] = wmi::read(place, "BatteryFullChargedCapacity", ["FullChargedCapacity"]).ok()?;
    let new = number(&new).filter(|new| *new > 0)?;
    u8::try_from((number(&now)?.min(new)) * 100 / new).ok().filter(|left| *left > 0)
}

fn version() -> Option<Version> {
    const KEY: &str = r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let text = |name: &str| Some(value(KEY, name)?.as_str()?.to_string());
    let edition = text("EditionID")?;
    Some(Version {
        build: text("CurrentBuildNumber")?.parse().ok()?,
        name: text("DisplayVersion")?,
        // `ProfessionalEducation` is one of the others
        of_people: edition.starts_with("Core")
            || ["Professional", "ProfessionalN", "ProfessionalWorkstation"]
                .contains(&edition.as_str()),
        today: today(),
    })
}

pub(super) fn exists(path: &Path) -> bool {
    std::fs::exists(path).unwrap_or(true)
}
