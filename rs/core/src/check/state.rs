//! How Windows is: its protection, its updates, what opens with it and what it wrote when something failed.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, NET_FW_PROFILE_TYPE2, NetFwPolicy2,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance,
    CoInitializeEx,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::EventLog::{
    EVT_HANDLE, EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection,
    EvtRender, EvtRenderEventXml,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::System::UpdateAgent::{
    ISystemInformation, IUpdateSession, SystemInformation, UpdateSession, orcSucceeded,
};
use windows::Win32::UI::Shell::{
    FOLDERID_CommonStartup, FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads,
    FOLDERID_LocalAppData, FOLDERID_Startup,
};
use windows::core::{GUID, HSTRING, PWSTR};

use super::events::{self, Event};
use super::facts::{Antivirus, Crashes, From, Odd, OddWhy, Startup, Updates};
use super::fixes::{is_on, program};
use super::odd::{self, Folders};
use super::read::{exists, is, number, today, value, windows_folder, word};
use super::startup;
use crate::files::answer::Signature;
use crate::files::defender;
use crate::files::signature::signature;
use crate::folders::known;
use crate::real::{RealSystem, values};
use crate::wmi;

// ---------- the event log

pub(super) fn crashes() -> Option<Crashes> {
    Some(events::crashes(&events()?))
}

/// What went wrong in the last 30 days.
pub(crate) fn events() -> Option<Vec<Event>> {
    let mut events = Vec::new();
    for (provider, which) in [
        ("Microsoft-Windows-Kernel-Power", "EventID=41"),
        ("Microsoft-Windows-WER-SystemErrorReporting", "EventID=1001"),
        ("Display", "EventID=4101"),
        ("nvlddmkm", "EventID=153"),
        ("Microsoft-Windows-WHEA-Logger", "(Level=1 or Level=2)"),
        ("disk", "(EventID=7 or EventID=52)"),
        ("Microsoft-Windows-Resource-Exhaustion-Detector", "EventID=2004"),
    ] {
        events.extend(written("System", provider, which)?);
    }
    for (provider, id) in
        [("Application Error", "EventID=1000"), ("Application Hang", "EventID=1002")]
    {
        events.extend(written("Application", provider, id)?);
    }
    Some(events)
}

/// A question or an event of the log.
struct Log(EVT_HANDLE);

impl Drop for Log {
    fn drop(&mut self) {
        // SAFETY: opened by Windows for this type and closed only here.
        let _ = unsafe { EvtClose(self.0) };
    }
}

fn written(log: &str, provider: &str, which: &str) -> Option<Vec<Event>> {
    const MOST: usize = 500;
    const WAIT_MS: u32 = 5_000;
    const DAYS_30_MS: u64 = 30 * 24 * 60 * 60 * 1000;
    let query = HSTRING::from(format!(
        "*[System[Provider[@Name='{provider}'] and {which} and TimeCreated[timediff(@SystemTime) <= {DAYS_30_MS}]]]"
    ));
    let flags = EvtQueryChannelPath.0 | EvtQueryReverseDirection.0;
    // SAFETY: the texts live through the call.
    let found = Log(unsafe { EvtQuery(None, &HSTRING::from(log), &query, flags) }.ok()?);
    let mut events = Vec::new();
    while events.len() < MOST {
        let mut some = [0_isize; 32];
        let mut count = 0;
        // SAFETY: the list and the count live through the call. It fails when there are no more.
        if unsafe { EvtNext(found.0, &mut some, WAIT_MS, 0, &mut count) }.is_err() {
            break;
        }
        let some = some.into_iter().take(count as usize).map(|event| Log(EVT_HANDLE(event)));
        events.extend(some.filter_map(|event| events::read(&xml(&event)?)));
    }
    Some(events)
}

fn xml(event: &Log) -> Option<String> {
    let (mut size, mut count) = (0, 0);
    // SAFETY: without a place to write, it only says the size, in bytes. The second time the place has that size.
    unsafe {
        let kind = EvtRenderEventXml.0;
        let _ = EvtRender(None, event.0, kind, 0, None, &mut size, &mut count);
        let mut text = vec![0_u16; size as usize / 2 + 1];
        let place = Some(text.as_mut_ptr().cast());
        EvtRender(None, event.0, kind, size, place, &mut size, &mut count).ok()?;
        Some(super::read::text(&text))
    }
}

// ---------- protection

pub(super) fn antivirus() -> Option<Antivirus> {
    const DEFENDER: &str = r"ROOT\Microsoft\Windows\Defender";
    let names =
        ["AntivirusEnabled", "RealTimeProtectionEnabled", "AMRunningMode", "AntivirusSignatureAge"];
    let status = wmi::read(DEFENDER, "MSFT_MpComputerStatus", names).ok();
    let mut known = Antivirus::default();
    if let Some([enabled, watching, mode, days]) = &status {
        known.defender = defender::is_active(is(enabled), &word(mode)) && is(watching);
        known.defender_days = number(days).and_then(|d| u32::try_from(d).ok()).unwrap_or(0);
    }
    let threats = wmi::all(DEFENDER, "MSFT_MpThreat", ["ThreatName", "IsActive"]);
    let threats = threats.unwrap_or_default();
    known.threats =
        threats.iter().filter(|[_, active]| is(active)).map(|[name, _]| word(name)).collect();
    // the servers do not have it
    let others =
        wmi::all(r"ROOT\SecurityCenter2", "AntiVirusProduct", ["displayName", "productState"]);
    let others = others.unwrap_or_default();
    known.other = others.iter().find_map(|[name, state]| {
        const ON: u64 = 0x1000;
        let name = word(name);
        let is_on = number(state).is_some_and(|state| state & ON != 0);
        (is_on && !name.contains("Defender")).then_some(name)
    });
    (status.is_some() || known.other.is_some()).then_some(known)
}

/// Of every kind of network in use now.
pub(super) fn firewall() -> Option<bool> {
    // SAFETY: calls to objects of Windows that live until the end of the block.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let rules: INetFwPolicy2 =
            CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER).ok()?;
        let used = rules.CurrentProfileTypes().ok()?;
        let kinds = [1, 2, 4].into_iter().filter(|kind| used & kind != 0);
        let mut on = kinds.map(|kind| {
            Some(rules.get_FirewallEnabled(NET_FW_PROFILE_TYPE2(kind)).ok()?.as_bool())
        });
        on.try_fold(true, |all, one| Some(all && one?))
    }
}

// ---------- updates

pub(super) fn updates() -> Option<Updates> {
    const HISTORY_MOST: i32 = 200;
    let installed = value(r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "InstallDate");
    let installed = installed.and_then(|seconds| u32::try_from(seconds.as_i64()?).ok())?;
    // SAFETY: calls to objects of Windows that live until the end of the block.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let place = CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER;
        let session: IUpdateSession = CoCreateInstance(&UpdateSession, None, place).ok()?;
        let search = session.CreateUpdateSearcher().ok()?;
        let count = search.GetTotalHistoryCount().ok()?.min(HISTORY_MOST);
        let mut days = Vec::new();
        if count > 0 {
            let history = search.QueryHistory(0, count).ok()?;
            for index in 0..count {
                let Ok(one) = history.get_Item(index) else { continue };
                if one.ResultCode().is_ok_and(|code| code == orcSucceeded)
                    && let (Ok(title), Ok(date)) = (one.Title(), one.Date())
                    && is_of_windows(&String::from_utf16_lossy(&title))
                {
                    // the dates of OLE start on 1899-12-30
                    days.push((date - 25_569.0) as u32);
                }
            }
        }
        let system: windows::core::Result<ISystemInformation> =
            CoCreateInstance(&SystemInformation, None, place);
        let restart = system.and_then(|system| system.RebootRequired());
        // a new version starts its history again
        let last = days.into_iter().max().unwrap_or(0).max(installed / 86_400);
        Some(Updates {
            days: today().saturating_sub(last),
            restart: restart.is_ok_and(|restart| restart.as_bool()),
        })
    }
}

/// Not the ones of the antivirus, which come every day and also when the rest does not.
fn is_of_windows(title: &str) -> bool {
    const OF_ANTIVIRUS: [&str; 4] = ["KB2267602", "KB4052623", "KB890830", "KB5007651"];
    title.contains("KB") && !OF_ANTIVIRUS.iter().any(|number| title.contains(number))
}

pub(super) fn days_on() -> u32 {
    // SAFETY: only returns a number.
    (unsafe { GetTickCount64() } / 86_400_000) as u32
}

// ---------- what opens with Windows, and odd files

/// With the variables of the environment changed for what they say.
pub(crate) fn expand(text: &str) -> String {
    let mut out = vec![0_u16; 32_768]; // the longest that Windows allows
    // SAFETY: the texts live through the call, and it knows the size of the place.
    let size = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(text), Some(&mut out)) };
    if size == 0 { text.into() } else { super::read::text(&out) }
}

type Programs = (Option<Vec<Startup>>, Option<Vec<Odd>>);

pub(super) fn startup_and_odd() -> Programs {
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let folder = |id: &GUID| known(id).ok();
    let temporary = folder(&FOLDERID_LocalAppData).map(|local| local.join("Temp"));
    let windows = windows_folder();
    let downloads = folder(&FOLDERID_Downloads);
    let passing =
        [downloads.clone(), temporary.clone(), Some(windows.join("Temp"))].into_iter().flatten();
    let folders = Folders { passing: passing.collect(), windows };

    let mut all = Vec::new();
    let mut odd = Vec::new();
    for from in [From::User, From::Machine, From::Machine32] {
        let key = from.key().unwrap_or_default();
        for name in values(&key).into_iter().filter(|name| is_on(&sys, from, name)) {
            let program = program(&sys, from, &name);
            let gone = program.as_ref().is_some_and(|path| startup::is_gone(path, &exists));
            if let Some(path) = program.filter(|path| !gone && folders.is_passing(path)) {
                odd.push(Odd { path, why: OddWhy::Starts });
            }
            all.push(Startup { from, name, gone });
        }
    }
    for (from, id) in
        [(From::UserFolder, FOLDERID_Startup), (From::MachineFolder, FOLDERID_CommonStartup)]
    {
        let names = folder(&id).map(|folder| files(&folder)).unwrap_or_default();
        let names = names.into_iter().filter_map(|path| Some(path.file_name()?.to_str()?.into()));
        let names = names.filter(|name: &String| name != "desktop.ini" && is_on(&sys, from, name));
        all.extend(names.map(|name| Startup { from, name, gone: false }));
    }

    let is_signed = |path: &Path| matches!(signature(path), Signature::Valid(_));
    let mut running = programs();
    running.sort_unstable();
    running.dedup();
    for path in running {
        if let Some(why) = odd::running(&path, &folders, &is_signed) {
            odd.push(Odd { path, why });
        }
    }
    let places = [folder(&FOLDERID_Desktop), folder(&FOLDERID_Documents), downloads, temporary];
    for path in places.iter().flatten().flat_map(|place| files(place)) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if odd::hides(&name) {
            odd.push(Odd { path, why: OddWhy::Hides });
        }
    }
    // the worst first, and each file once
    odd.sort_by_key(|odd| match odd.why {
        OddWhy::Impostor => 0,
        OddWhy::Hides => 1,
        OddWhy::Starts => 2,
        OddWhy::Runs => 3,
    });
    let mut seen = Vec::new();
    odd.retain(|odd| {
        let is_new = !seen.contains(&odd.path);
        seen.push(odd.path.clone());
        is_new
    });
    (Some(all), Some(odd))
}

/// Right inside a folder, not the ones deeper.
fn files(folder: &Path) -> Vec<PathBuf> {
    const MOST: usize = 5000;
    let Ok(all) = std::fs::read_dir(folder) else { return Vec::new() };
    let files = all.flatten().take(MOST);
    let files = files.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()));
    files.map(|entry| entry.path()).collect()
}

struct Open(HANDLE);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened by Windows for this type and closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The programs that are open and that this account may see.
fn programs() -> Vec<PathBuf> {
    // SAFETY: only gives a list, that is closed when it ends.
    let Ok(list) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let list = Open(list);
    let mut entry =
        PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut programs = Vec::new();
    // SAFETY: the list is open, and the entry says its size and lives through the calls.
    unsafe {
        let mut more = Process32FirstW(list.0, &mut entry);
        while more.is_ok() {
            programs.extend(path_of(entry.th32ProcessID));
            more = Process32NextW(list.0, &mut entry);
        }
    }
    programs
}

fn path_of(process: u32) -> Option<PathBuf> {
    // SAFETY: the handle is closed when it ends, and the call knows the size of the place.
    unsafe {
        let process = Open(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?);
        let mut path = vec![0_u16; 32_768];
        let mut size = path.len() as u32;
        let place = PWSTR(path.as_mut_ptr());
        QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, place, &mut size).ok()?;
        Some(String::from_utf16_lossy(&path[..size as usize]).into())
    }
}

// ---------- the rest

pub(super) fn devices() -> Option<Vec<String>> {
    // turned off by somebody, not plugged in, or on its way out
    const NOT_WRONG: [u64; 5] = [21, 22, 24, 45, 47];
    let class = "Win32_PnPEntity WHERE ConfigManagerErrorCode <> 0";
    let all = wmi::all(r"ROOT\CIMV2", class, ["Name", "ConfigManagerErrorCode"]).ok()?;
    let wrong =
        all.iter().filter(|[_, code]| number(code).is_some_and(|c| !NOT_WRONG.contains(&c)));
    Some(wrong.map(|[name, _]| word(name)).collect())
}

/// The slowest one that is plugged in, in Mb/s.
pub(super) fn cable() -> Option<u64> {
    const PLUGGED: u64 = 1;
    /// A real network cable. Phones and Bluetooth say that they are a cable too.
    const CABLE: u64 = 14;
    let names = ["HardwareInterface", "MediaConnectState", "NdisPhysicalMedium", "Speed"];
    let all = wmi::all(r"ROOT\StandardCimv2", "MSFT_NetAdapter", names).ok()?;
    let speeds = all.iter().filter_map(|[real, state, medium, speed]| {
        let is_cable = is(real) && number(state) == Some(PLUGGED) && number(medium) == Some(CABLE);
        number(speed).filter(|speed| is_cable && *speed > 0)
    });
    speeds.min().map(|speed| speed / 1_000_000)
}
