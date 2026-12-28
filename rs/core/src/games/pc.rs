//! The parts of this PC that a game cares about.

use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW};
use windows::Win32::System::SystemInformation::{
    GetPhysicallyInstalledSystemMemory, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::core::HSTRING;

use super::answer::Pc;
use super::parts;
use crate::real::RealSystem;
use crate::system::System;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    pub name: String,
    pub vendor: u32,
    /// Only its own, in bytes.
    pub vram: u64,
}

/// The one that plays: a card before the one inside the processor, and the one with more memory.
pub fn choose(adapters: &[Adapter]) -> Option<&Adapter> {
    const NVIDIA: u32 = 0x10de;
    const AMD: u32 = 0x1002;
    const INTEL: u32 = 0x8086;
    const QUALCOMM: u32 = 0x5143;
    let real =
        adapters.iter().filter(|adapter| [NVIDIA, AMD, INTEL, QUALCOMM].contains(&adapter.vendor));
    real.max_by_key(|adapter| {
        let inside = match parts::gpu(&adapter.name) {
            Some(card) => card.integrated,
            // "AMD Radeon(TM) Graphics" and "Intel(R) UHD Graphics"
            None => adapter.vendor != NVIDIA,
        };
        (!inside, adapter.vram)
    })
}

fn adapters() -> Vec<Adapter> {
    // SAFETY: no pointers of ours.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return Vec::new() };
    // SAFETY: the factory is alive, and it says when there are no more.
    let all = (0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok());
    // SAFETY: the adapter is alive.
    let described = all.filter_map(|adapter| unsafe { adapter.GetDesc1() }.ok());
    let adapter = described.map(|about| {
        let end = about.Description.iter().position(|c| *c == 0).unwrap_or(about.Description.len());
        Adapter {
            name: String::from_utf16_lossy(&about.Description[..end]).trim().into(),
            vendor: about.VendorId,
            vram: about.DedicatedVideoMemory as u64,
        }
    });
    adapter.collect()
}

/// What is not known stays empty.
pub fn read() -> Pc {
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let text = |path: &str, name: &str| {
        let value = sys.reg(path, name).ok().map(|state| state.value);
        value
            .and_then(|value| value.as_str().map(|text| text.trim().to_string()))
            .unwrap_or_default()
    };
    let build: u32 =
        text(r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber")
            .parse()
            .unwrap_or(0);
    let adapters = adapters();
    let card = choose(&adapters);
    Pc {
        gpu: card.map(|card| card.name.clone()).unwrap_or_default(),
        vram: card.map(|card| card.vram).filter(|vram| *vram > 0),
        cpu: text(r"HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"),
        ram: memory(),
        windows: if build >= 22000 { 11 } else { 10 },
    }
}

/// What is installed, or what Windows can use when the maker does not say it.
fn memory() -> u64 {
    let mut kilobytes = 0;
    // SAFETY: the number lives through the call.
    if unsafe { GetPhysicallyInstalledSystemMemory(&mut kilobytes) }.is_ok() && kilobytes > 0 {
        return kilobytes * 1024;
    }
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..MEMORYSTATUSEX::default()
    };
    // SAFETY: it knows its own size and lives through the call.
    match unsafe { GlobalMemoryStatusEx(&mut status) } {
        Ok(()) => status.ullTotalPhys,
        Err(_) => 0,
    }
}

/// The free space of the disk of this PC that has the most.
pub fn most_free() -> Option<u64> {
    const FIXED: u32 = 3;
    let free = ('A'..='Z').filter_map(|letter| {
        let disk = HSTRING::from(format!(r"{letter}:\"));
        let mut free = 0;
        // SAFETY: the text and the number live through the calls.
        let fixed = unsafe { GetDriveTypeW(&disk) } == FIXED;
        (fixed && unsafe { GetDiskFreeSpaceExW(&disk, Some(&mut free), None, None) }.is_ok())
            .then_some(free)
    });
    free.max()
}
