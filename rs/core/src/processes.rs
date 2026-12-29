//! The programs that are running.

use std::collections::BTreeSet;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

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
