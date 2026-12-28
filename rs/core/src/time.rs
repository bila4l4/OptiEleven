//! The date and time of this PC.

use windows::Win32::System::SystemInformation::GetLocalTime;

/// `2026-12-28T15:04:05`, as the undo copies and the history have it.
pub fn now() -> String {
    // SAFETY: only returns a structure.
    let t = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
