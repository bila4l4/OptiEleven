//! What the PC is made of. It only reads, and needs no administrator. What Windows does not say stays empty.

use windows::Win32::Foundation::TBS_E_TPM_NOT_FOUND;
use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::System::Power::{PowerGetActiveScheme, PowerReadFriendlyName};
use windows::Win32::System::TpmBaseServices::{TPM_DEVICE_INFO, Tbsi_GetDeviceInfo};

use crate::check::read::{number, value, word};
use crate::wmi;

const CIM: &str = r"ROOT\CIMV2";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    /// `Windows 11 Pro 25H2 (26200.7462)`
    pub windows: String,
    /// Who made the whole PC, and its name. Empty in most of the ones built by hand.
    pub pc: String,
    pub board: String,
    pub bios: String,
    pub processor: String,
    /// Cores and threads.
    pub cores: Option<(u32, u32)>,
    pub cards: Vec<Card>,
    pub memory: Vec<Module>,
    pub disks: Vec<Disk>,
    pub secure_boot: Option<bool>,
    /// `2.0`. `–`: it has none, or it is off. Empty: Windows does not say.
    pub tpm: String,
    /// The security that runs beside Windows, which takes a bit of speed.
    pub isolation: Option<bool>,
    /// The graphics card orders its own work.
    pub card_orders: Option<bool>,
    /// The name of the power plan, in the language of Windows.
    pub plan: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    pub driver: String,
    /// `2026-11-03`
    pub date: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub bytes: u64,
    /// `DDR5`
    pub kind: &'static str,
    /// In MT/s. 0: it does not say.
    pub speed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub name: String,
    pub bytes: u64,
    /// `SSD` or `HDD`
    pub kind: &'static str,
    /// `NVMe`
    pub bus: &'static str,
}

/// All at once: each group takes its time, and one that fails leaves the rest.
pub fn read() -> Sheet {
    std::thread::scope(|all| {
        let machine = all.spawn(machine);
        let processor = all.spawn(processor);
        let cards = all.spawn(cards);
        let memory = all.spawn(memory);
        let disks = all.spawn(disks);
        let isolation = all.spawn(isolation);
        let [windows, pc, board, bios] = machine.join().unwrap_or_default();
        let (processor, cores) = processor.join().unwrap_or_default();
        Sheet {
            windows,
            pc,
            board,
            bios,
            processor,
            cores,
            cards: cards.join().unwrap_or_default(),
            memory: memory.join().unwrap_or_default(),
            disks: disks.join().unwrap_or_default(),
            secure_boot: flag(
                r"HKLM:\SYSTEM\CurrentControlSet\Control\SecureBoot\State",
                "UEFISecureBootEnabled",
            )
            .map(|on| on == 1),
            tpm: tpm(),
            isolation: isolation.join().unwrap_or_default(),
            card_orders: flag(
                r"HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
                "HwSchMode",
            )
            .map(|mode| mode == 2),
            plan: plan().unwrap_or_default(),
        }
    })
}

fn flag(path: &str, name: &str) -> Option<u64> {
    value(path, name)?.as_u64()
}

/// The words that are there, once each. Some makers leave the text of the factory.
pub fn named(parts: &[String]) -> String {
    const FACTORY: [&str; 6] = [
        "to be filled by o.e.m.",
        "system manufacturer",
        "system product name",
        "default string",
        "not applicable",
        "o.e.m.",
    ];
    let mut said: Vec<&str> = Vec::new();
    for part in parts.iter().map(|part| part.trim()) {
        if !part.is_empty() && !FACTORY.contains(&&*part.to_lowercase()) && !said.contains(&part) {
            said.push(part);
        }
    }
    said.join(" ")
}

/// `2026-11-03`, of `20261103000000.000000-000`.
pub fn day(date: &str) -> String {
    match date.get(..8) {
        Some(day) if day.bytes().all(|byte| byte.is_ascii_digit()) => {
            format!("{}-{}-{}", &day[..4], &day[4..6], &day[6..])
        }
        _ => String::new(),
    }
}

fn machine() -> [String; 4] {
    const KEY: &str = r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let text = |name: &str| {
        value(KEY, name).and_then(|value| value.as_str().map(String::from)).unwrap_or_default()
    };
    let one = |class, names: [&str; 2]| {
        wmi::read(CIM, class, names).map(|both| both.map(|value| word(&value))).unwrap_or_default()
    };
    // the registry still says 10 in Windows 11
    let [name, _] = one("Win32_OperatingSystem", ["Caption", "Version"]);
    let name = name.trim_start_matches("Microsoft ").trim().to_string();
    let build = format!("({}.{})", text("CurrentBuild"), flag(KEY, "UBR").unwrap_or(0));
    let [version, date] = one("Win32_BIOS", ["SMBIOSBIOSVersion", "ReleaseDate"]);
    [
        named(&[name, text("DisplayVersion"), build]),
        named(&one("Win32_ComputerSystem", ["Manufacturer", "Model"])),
        named(&one("Win32_BaseBoard", ["Manufacturer", "Product"])),
        [version.trim(), &day(&date)]
            .into_iter()
            .filter(|it| !it.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
    ]
}

fn processor() -> (String, Option<(u32, u32)>) {
    let names = ["Name", "NumberOfCores", "NumberOfLogicalProcessors"];
    let Ok([name, cores, threads]) = wmi::read(CIM, "Win32_Processor", names) else {
        return Default::default();
    };
    let small = |value| number(value).and_then(|count| u32::try_from(count).ok());
    (word(&name).trim().into(), small(&cores).zip(small(&threads)))
}

fn cards() -> Vec<Card> {
    let names = ["Name", "DriverVersion", "DriverDate"];
    let all = wmi::all(CIM, "Win32_VideoController", names).unwrap_or_default();
    let cards = all.iter().map(|[name, driver, date]| Card {
        name: word(name),
        driver: word(driver),
        date: day(&word(date)),
    });
    cards.filter(|card| !card.name.is_empty()).collect()
}

fn memory() -> Vec<Module> {
    let names = ["Capacity", "SMBIOSMemoryType", "ConfiguredClockSpeed"];
    let all = wmi::all(CIM, "Win32_PhysicalMemory", names).unwrap_or_default();
    let modules = all.iter().filter_map(|[bytes, kind, speed]| {
        let kind = match number(kind) {
            Some(24) => "DDR3",
            Some(26) => "DDR4",
            Some(29) => "LPDDR3",
            Some(30) => "LPDDR4",
            Some(34) => "DDR5",
            Some(35) => "LPDDR5",
            _ => "",
        };
        Some(Module { bytes: number(bytes)?, kind, speed: number(speed).unwrap_or(0) })
    });
    modules.collect()
}

fn disks() -> Vec<Disk> {
    let names = ["FriendlyName", "Size", "MediaType", "BusType"];
    let all = wmi::all(r"ROOT\Microsoft\Windows\Storage", "MSFT_PhysicalDisk", names);
    let all = all.unwrap_or_default();
    let disks = all.iter().filter_map(|[name, size, media, bus]| {
        Some(Disk {
            name: word(name).trim().into(),
            bytes: number(size)?,
            kind: match number(media) {
                Some(3) => "HDD",
                Some(4) => "SSD",
                _ => "",
            },
            bus: match number(bus) {
                Some(7) => "USB",
                Some(8) => "RAID",
                Some(10) => "SAS",
                Some(3 | 11) => "SATA",
                Some(12) => "SD",
                Some(17) => "NVMe",
                _ => "",
            },
        })
    });
    disks.collect()
}

fn isolation() -> Option<bool> {
    let place = r"ROOT\Microsoft\Windows\DeviceGuard";
    let [state] =
        wmi::read(place, "Win32_DeviceGuard", ["VirtualizationBasedSecurityStatus"]).ok()?;
    Some(number(&state)? == 2)
}

fn tpm() -> String {
    let mut info = TPM_DEVICE_INFO::default();
    let size = size_of::<TPM_DEVICE_INFO>() as u32;
    // SAFETY: the place has the size that is said, and lives through the call.
    let answer = unsafe { Tbsi_GetDeviceInfo(size, (&raw mut info).cast()) };
    match (answer, info.tpmVersion) {
        (0, 1) => "1.2".into(),
        (0, 2) => "2.0".into(),
        (code, _) if code == TBS_E_TPM_NOT_FOUND.0.cast_unsigned() => "–".into(),
        _ => String::new(),
    }
}

fn plan() -> Option<String> {
    let mut plan = std::ptr::null_mut();
    // SAFETY: Windows gives the memory of the plan, which is given back below. The size is the one of the text.
    unsafe {
        if PowerGetActiveScheme(None, &mut plan) != ERROR_SUCCESS || plan.is_null() {
            return None;
        }
        let mut text = [0_u16; 256];
        let mut bytes = size_of_val(&text) as u32;
        let answer = PowerReadFriendlyName(
            None,
            Some(plan),
            None,
            None,
            Some(text.as_mut_ptr().cast()),
            &mut bytes,
        );
        LocalFree(Some(HLOCAL(plan.cast())));
        (answer == ERROR_SUCCESS).then(|| {
            let end = text.iter().position(|letter| *letter == 0).unwrap_or(text.len());
            String::from_utf16_lossy(&text[..end])
        })
    }
}
