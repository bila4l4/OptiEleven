//! What was read of the PC. `None` is "Windows did not say", and is never taken for good.

use std::path::PathBuf;

pub const GB: u64 = 1 << 30;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub shape: Option<Shape>,
    pub windows: Option<Version>,
    pub cpu: Option<String>,
    pub cards: Option<Vec<Card>>,
    pub ram: Option<Ram>,
    pub disks: Option<Vec<Disk>>,
    pub screens: Option<Vec<Screen>>,
    /// How much of the battery is left of when it was new, in %.
    pub battery: Option<u8>,
    /// It is working with the charger. A tower always is.
    pub plugged: Option<bool>,
    pub crashes: Option<Crashes>,
    pub antivirus: Option<Antivirus>,
    /// Of the network in use.
    pub firewall: Option<bool>,
    pub updates: Option<Updates>,
    pub days_on: Option<u32>,
    pub startup: Option<Vec<Startup>>,
    pub odd: Option<Vec<Odd>>,
    /// The ones that have no driver or do not work.
    pub devices: Option<Vec<String>>,
    /// The speed of the network cable in use, in Mb/s.
    pub cable: Option<u64>,
    /// How many recommended settings are not applied.
    pub tweaks: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// It has a place for a graphics card.
    Tower,
    Laptop,
    /// All in one, a small box, or a machine inside another one.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub build: u32,
    /// `25H2`
    pub name: String,
    /// Home or Pro. The ones of companies have other dates.
    pub of_people: bool,
    /// Days since 1970.
    pub today: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    pub maker: Option<Maker>,
    /// Not the one inside the processor.
    pub own: bool,
    /// `None` also when its date is not to be trusted.
    pub driver_months: Option<u32>,
    pub heat: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    Nvidia,
    Amd,
    Intel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ram {
    pub bytes: u64,
    pub sticks: Vec<Stick>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stick {
    pub bytes: u64,
    /// What it runs at, in MT/s. 0: it does not say.
    pub speed: u32,
    /// The number of the maker, `CMK32GX5M2B6000C36`.
    pub part: String,
    pub kind: StickKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickKind {
    Desktop,
    Laptop,
    /// Soldered, or the maker does not say it.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub number: u32,
    pub name: String,
    pub health: Health,
    /// With plates that turn, not an SSD.
    pub hard: bool,
    pub size: u64,
    pub volumes: Vec<Volume>,
    /// Windows is in it.
    pub windows: bool,
}

/// What the disk says of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Good,
    Failing,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    pub letter: char,
    pub free: u64,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub main: bool,
    pub width: u32,
    pub height: u32,
    /// 0 or 1: Windows does not say it.
    pub hz: u32,
    /// The best one at this size.
    pub best: u32,
    /// The card it is plugged in.
    pub card: String,
    pub own_card: bool,
}

/// Of the last 30 days.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Crashes {
    /// Number of the disk and how many reads failed.
    pub reads: Vec<(u32, u32)>,
    /// The disks that said that they are going to fail.
    pub warned: Vec<u32>,
    pub blue: Vec<Blue>,
    /// It went off with no error before: the plug, the power supply or the button.
    pub power: u32,
    /// The driver of the graphics card stopped and Windows started it again.
    pub graphics: u32,
    /// Errors that the parts could not correct.
    pub hardware: u32,
    pub out_of_memory: u32,
    /// Program and times, from more to less.
    pub programs: Vec<(String, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blue {
    pub code: u32,
    pub cause: Cause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Graphics,
    Hardware,
    Memory,
    Disk,
    Other,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Antivirus {
    pub defender: bool,
    /// How old its list of threats is.
    pub defender_days: u32,
    /// Threats that are still in the PC.
    pub threats: Vec<String>,
    /// Another one that is on.
    pub other: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Updates {
    /// Since the last one that was installed.
    pub days: u32,
    /// One waits for a restart.
    pub restart: bool,
    /// The one that was tried and did not go in.
    pub failed: Option<Failed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    /// `KB5135566`.
    pub name: String,
    /// `0x800f081f`.
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Startup {
    pub from: From,
    /// The one it has in Windows: a value of the registry or a file.
    pub name: String,
    /// Its program is not there any more.
    pub gone: bool,
}

/// Where Windows has the programs that it opens when it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum From {
    User,
    Machine,
    /// Of the programs of 32 bits.
    Machine32,
    UserFolder,
    MachineFolder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Odd {
    pub path: PathBuf,
    pub why: OddWhy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OddWhy {
    /// `invoice.pdf.exe`
    Hides,
    /// It has the name of a part of Windows and is not in its folder.
    Impostor,
    /// It starts with Windows from a folder for downloads or temporary files.
    Starts,
    /// It is running from one of them, and nobody signed it.
    Runs,
}
