//! The programs that are running.

use std::collections::BTreeSet;
use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_QUOTA, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    /// The one that opened it. It can have ended, and its number can be of another one now.
    pub parent: u32,
    /// In lower case, like `steam.exe`.
    pub name: String,
}

pub fn all() -> Vec<Process> {
    let mut all = Vec::new();
    // SAFETY: the structure says its size, and the list is closed at the end.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return all };
        let size = size_of::<PROCESSENTRY32W>() as u32;
        let mut entry = PROCESSENTRY32W { dwSize: size, ..Default::default() };
        let mut found = Process32FirstW(list, &mut entry);
        while found.is_ok() {
            let end = entry.szExeFile.iter().position(|unit| *unit == 0);
            let name = String::from_utf16_lossy(&entry.szExeFile[..end.unwrap_or(0)]);
            all.push(Process {
                id: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: name.to_lowercase(),
            });
            found = Process32NextW(list, &mut entry);
        }
        let _ = CloseHandle(list);
    }
    all
}

pub fn names() -> BTreeSet<String> {
    all().into_iter().map(|process| process.name).collect()
}

/// Closed when it goes.
pub struct Handle(pub HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened once and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Handle {
    pub fn open(process: u32, access: PROCESS_ACCESS_RIGHTS) -> Option<Self> {
        // SAFETY: no pointers.
        unsafe { OpenProcess(access, false, process) }.ok().map(Self)
    }

    pub fn to_look(process: u32) -> Option<Self> {
        Self::open(process, PROCESS_QUERY_LIMITED_INFORMATION)
    }

    pub fn to_trim(process: u32) -> Option<Self> {
        Self::open(process, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA)
    }

    pub fn path(&self) -> Option<PathBuf> {
        let mut path = vec![0_u16; 32_768];
        let mut size = path.len() as u32;
        let place = PWSTR(path.as_mut_ptr());
        // SAFETY: the call knows the size of the place.
        unsafe { QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, place, &mut size) }.ok()?;
        Some(String::from_utf16_lossy(&path[..size as usize]).into())
    }

    /// The memory that is only of it and is in the RAM, more or less.
    pub fn memory(&self) -> u64 {
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let mut memory = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() };
        // SAFETY: the place says its size.
        let done = unsafe { GetProcessMemoryInfo(self.0, &mut memory, size) };
        if done.is_ok() { memory.PagefileUsage.min(memory.WorkingSetSize) as u64 } else { 0 }
    }

    pub fn trim(&self) {
        // SAFETY: the handle is open.
        let _ = unsafe { EmptyWorkingSet(self.0) };
    }
}
