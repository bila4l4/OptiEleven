//! The folders of each thing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_ProgramFilesX86,
    FOLDERID_RoamingAppData, FOLDERID_Windows,
};

use super::{Junk, Side};
use crate::folders::known;
use crate::processes;
use crate::system::Result;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// All that is inside.
    Folder(PathBuf),
    /// Only the files right there with a name that starts and ends so, in lower case.
    Files { folder: PathBuf, starts: &'static str, ends: &'static str },
}

impl Place {
    pub fn folder(&self) -> &Path {
        match self {
            Self::Folder(folder) | Self::Files { folder, .. } => folder,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Places {
    pub temp: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub windows: PathBuf,
    /// `C:\ProgramData`.
    pub shared: PathBuf,
    pub programs: PathBuf,
    /// Nothing is deleted from a folder that has one of these inside, whatever a variable of the environment says.
    pub never: Vec<PathBuf>,
    /// The programs that are open, like `chrome.exe`: theirs is not touched.
    pub open: BTreeSet<String>,
}

const CHROMIUM: [&str; 3] = [r"Cache\Cache_Data", "Code Cache", "GPUCache"];

impl Places {
    pub fn of_this_pc() -> Result<Self> {
        let (profile, windows) = (known(&FOLDERID_Profile)?, known(&FOLDERID_Windows)?);
        Ok(Self {
            temp: std::env::temp_dir(),
            local: known(&FOLDERID_LocalAppData)?,
            roaming: known(&FOLDERID_RoamingAppData)?,
            shared: known(&FOLDERID_ProgramData)?,
            programs: known(&FOLDERID_ProgramFilesX86)?,
            never: vec![windows.join("System32"), profile],
            windows,
            open: processes::names(),
        })
    }

    fn is_open(&self, program: &str) -> bool {
        self.open.contains(program)
    }

    pub fn of(&self, junk: Junk, side: Side) -> Vec<Place> {
        let (local, roaming, windows) = (&self.local, &self.roaming, &self.windows);
        let person = side == Side::Person;
        let folders = match junk {
            _ if !junk.is_of(side) => Vec::new(),
            Junk::Temp => vec![self.temp.clone()],
            Junk::WindowsTemp => vec![windows.join("Temp")],
            Junk::Updates => vec![super::downloads_of_windows(self)],
            Junk::Delivery => vec![windows.join(
                r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache",
            )],
            Junk::Dumps if person => vec![local.join("CrashDumps")],
            Junk::Dumps => vec![
                windows.join("Minidump"),
                self.shared.join(r"Microsoft\Windows\WER\ReportArchive"),
                self.shared.join(r"Microsoft\Windows\WER\ReportQueue"),
            ],
            Junk::Shaders => {
                let all = [
                    "D3DSCache",
                    r"AMD\DxCache",
                    r"AMD\DxcCache",
                    r"AMD\VkCache",
                    r"AMD\GLCache",
                    r"NVIDIA\DXCache",
                    r"NVIDIA\GLCache",
                ];
                all.map(|folder| local.join(folder)).into()
            }
            Junk::Browsers => self.browsers(),
            Junk::Apps => {
                let mut all = Vec::new();
                if !self.is_open("discord.exe") {
                    all.extend(CHROMIUM.map(|cache| roaming.join("discord").join(cache)));
                }
                if !self.is_open("steam.exe") {
                    all.push(local.join(r"Steam\htmlcache"));
                    all.push(self.programs.join(r"Steam\appcache\httpcache"));
                }
                all
            }
            Junk::Logs => {
                ["CBS", "DISM", "WindowsUpdate"].map(|name| windows.join("Logs").join(name)).into()
            }
            Junk::Thumbnails => {
                return vec![Place::Files {
                    folder: local.join(r"Microsoft\Windows\Explorer"),
                    starts: "thumbcache_",
                    ends: ".db",
                }];
            }
            Junk::Bin => Vec::new(),
        };
        folders.into_iter().map(Place::Folder).collect()
    }

    /// An open browser would be left with half a cache: its list of files is locked, and the files are not.
    fn browsers(&self) -> Vec<PathBuf> {
        let mut all = Vec::new();
        let chromium = [
            ("chrome.exe", self.local.join(r"Google\Chrome\User Data")),
            ("msedge.exe", self.local.join(r"Microsoft\Edge\User Data")),
            ("brave.exe", self.local.join(r"BraveSoftware\Brave-Browser\User Data")),
        ];
        for (program, folder) in chromium {
            if !self.is_open(program) {
                let caches = |profile: PathBuf| CHROMIUM.map(|cache| profile.join(cache));
                all.extend(folders_in(&folder).into_iter().flat_map(caches));
            }
        }
        if !self.is_open("opera.exe") {
            for kind in ["Opera Stable", "Opera GX Stable"] {
                let profile = self.roaming.join("Opera Software").join(kind);
                all.extend(CHROMIUM.map(|cache| profile.join(cache)));
            }
        }
        if !self.is_open("firefox.exe") {
            let profiles = folders_in(&self.local.join(r"Mozilla\Firefox\Profiles"));
            all.extend(profiles.into_iter().map(|profile| profile.join("cache2")));
        }
        all.retain(|folder| folder.is_dir());
        all
    }
}

fn folders_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(all) = std::fs::read_dir(folder) else { return Vec::new() };
    let folders = all.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
    folders.map(|entry| entry.path()).collect()
}
