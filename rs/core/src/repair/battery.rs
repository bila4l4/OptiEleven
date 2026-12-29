//! How the battery of a laptop is, from the report that Windows makes.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use regex_lite::Regex;

use crate::real::system_folder;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Battery {
    /// When it was new, in mWh.
    pub design: u64,
    pub full: u64,
    pub cycles: Option<u32>,
    /// Date and how much was left of it then, in %. The oldest first.
    pub past: Vec<(String, u8)>,
}

impl Battery {
    /// In %. A new one can hold a little more than what it says.
    pub fn left(&self) -> u8 {
        share(self.full, self.design)
    }
}

fn share(full: u64, design: u64) -> u8 {
    (full * 100 / design.max(1)).min(100) as u8
}

/// `None`: this PC has none. The file is of the person, and it is not left there.
pub fn read(folder: &Path) -> Option<Battery> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let file = folder.join(format!("optieleven-battery-{}.xml", std::process::id()));
    let made = Command::new(system_folder().ok()?.join("powercfg.exe"))
        .args(["/batteryreport", "/xml", "/duration", "1", "/output"])
        .arg(&file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .status();
    let text = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    made.ok().filter(std::process::ExitStatus::success)?;
    parse(&String::from_utf8_lossy(&text.ok()?))
}

pub fn parse(xml: &str) -> Option<Battery> {
    let inside = |name: &str| {
        let pattern = format!(r"<{name}>\s*(\d+)\s*</{name}>");
        let found = Regex::new(&pattern).expect("a constant").captures(xml)?;
        found[1].parse::<u64>().ok()
    };
    let design = inside("DesignCapacity").filter(|design| *design > 0)?;
    let entries = Regex::new(r"<HistoryEntry\s[^>]*>").expect("a constant");
    let part = |entry: &str, name: &str| {
        let pattern = format!(r#"\s{name}="([^"]*)""#);
        let found = Regex::new(&pattern).expect("a constant").captures(entry)?;
        Some(found[1].to_string())
    };
    let past = entries.find_iter(xml).filter_map(|entry| {
        let number = |name| part(entry.as_str(), name)?.parse::<u64>().ok().filter(|n| *n > 0);
        let date = part(entry.as_str(), "LocalStartDate")?.get(..10)?.to_string();
        Some((date, share(number("FullChargeCapacity")?, number("DesignCapacity")?)))
    });
    Some(Battery {
        design,
        full: inside("FullChargeCapacity")?,
        cycles: inside("CycleCount").filter(|cycles| *cycles > 0).map(|cycles| cycles as u32),
        past: past.collect(),
    })
}
