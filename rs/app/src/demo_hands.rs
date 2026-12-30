//! The tools on a made-up PC.

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use optieleven_core::check::facts::From;
use optieleven_core::clean::{Junk, Side};
use optieleven_core::disk::kinds::Kind as FileKind;
use optieleven_core::disk::same::{Found, first_the_one_that_stays, largest};
use optieleven_core::disk::{Drive, File, Folder, Going, Tree};
use optieleven_core::fake::FakePrograms;
use optieleven_core::files::answer::Defender;
use optieleven_core::fps::{Drawn, Load, Measure};
use optieleven_core::live::{Memory, Seen};
use optieleven_core::meter::{Disk, Graphics, Pulse};
use optieleven_core::network::Adapter;
use optieleven_core::network::dns::Dns;
use optieleven_core::opening::{self, Opens};
use optieleven_core::programs::Programs;
use optieleven_core::programs::copies::Copy;
use optieleven_core::programs::installed::{Program, Root};
use optieleven_core::programs::left::{Kind as LeftKind, Left, Sure, What};
use optieleven_core::programs::list::find;
use optieleven_core::programs::winget::Update;
use optieleven_core::repair::battery::Battery;
use optieleven_core::repair::crashes::{Crash, DAYS, Kind, Level, Report};
use optieleven_core::repair::{Ending, Repair};
use optieleven_core::sheet::{self, Card, Module, Sheet};

use optieleven_core::session::Kept;
use optieleven_core::session::person::{Closed, Mine, Running};
use optieleven_core::time;
use optieleven_core::tools::defaults::{App, Apps, Kept as KeptApps, Kind as Opened};
use optieleven_core::tools::popups::{Blocked, Key, Notes, Seen as SeenWindow};
use optieleven_core::tools::running::Open;
use optieleven_core::tools::toolbox::Tool;
use tempfile::TempDir;

use crate::boost::Running as OpenOne;
use crate::hands::{Hands, Opening};
use crate::icon;
use crate::programs::{Installed, Origin, logo};
use crate::space::Where;
use crate::speed::{Phase, Speed};
use crate::spots::Spot;
use crate::updates::Around;

/// What the administrator program has changed.
#[derive(Default)]
pub struct Shared {
    /// The servers of names in use.
    pub dns: Mutex<Vec<IpAddr>>,
    /// The file where it writes what a game session paused.
    pub session: Mutex<Option<PathBuf>>,
}

const FREED: u64 = 870 << 20;

pub struct DemoHands {
    pace: Duration,
    cleaned: Mutex<BTreeSet<Junk>>,
    programs: FakePrograms,
    /// Of the administrator program. What it takes away is not in this PC any more.
    windows: Arc<FakePrograms>,
    apps: Mutex<Vec<&'static str>>,
    /// What the administrator program changes and is seen here.
    shared: Arc<Shared>,
    closed: Mutex<Option<Mine>>,
    measures: Mutex<Vec<Measure>>,
    /// So that the numbers that come and go are not always the same.
    beat: AtomicU64,
    /// The memory that was given back: it is seen in what is free.
    freed: AtomicU64,
    starts: AtomicBool,
    /// The programs that are open, with what they use.
    open: Mutex<Vec<Open>>,
    /// Where the icon would write what it notes.
    notes: TempDir,
}

impl DemoHands {
    pub fn new(pace: Duration, windows: Arc<FakePrograms>) -> Self {
        let apps = Mutex::new(vec!["Spotify", "WhatsApp", "Solitaire & Casual Games"]);
        let notes = tempfile::tempdir().expect("the temporary folder can be written");
        note(notes.path());
        Self {
            notes,
            open: Mutex::new(open_programs()),
            pace,
            cleaned: Mutex::default(),
            freed: AtomicU64::new(0),
            programs: programs(pace, true),
            windows,
            apps,
            shared: Arc::default(),
            closed: Mutex::default(),
            measures: Mutex::new(measures()),
            beat: AtomicU64::new(7),
            starts: AtomicBool::new(true),
        }
    }

    pub fn sharing(self, shared: Arc<Shared>) -> Self {
        Self { shared, ..self }
    }

    /// From 0 to 1, as if by chance.
    fn chance(&self) -> f64 {
        let mut now = self.beat.fetch_add(0x9E37_79B9_7F4A_7C15, Relaxed);
        now = (now ^ (now >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        now = (now ^ (now >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((now ^ (now >> 31)) % 1000) as f64 / 1000.0
    }
}

fn app(id: &str, name: &str) -> App {
    App { id: id.into(), name: name.into() }
}

/// Another window of the made-up PC, with the same words that opened this one. The tests have no window to open.
fn another(what: &[&str]) {
    let own = std::env::current_exe().ok().filter(|own| own.ends_with("OptiEleven.exe"));
    let Some(own) = own else { return };
    let language = std::env::args().skip(1).find(|word| !word.starts_with('-'));
    let _ = std::process::Command::new(own).arg("--demo").args(language).args(what).spawn();
}

fn open_programs() -> Vec<Open> {
    [
        ("Brave", "brave.exe", 1_430_000_000),
        ("Discord", "discord.exe", 612_000_000),
        ("Steam", "steam.exe", 388_000_000),
        ("Spotify", "spotify.exe", 274_000_000),
        ("Orbit Writer", "writer.exe", 121_000_000),
    ]
    .map(|(name, file, bytes)| Open {
        name: name.into(),
        program: Path::new(r"C:\Programs").join(file),
        bytes,
    })
    .into()
}

fn apps_of_now() -> Apps {
    [
        (Opened::Browser, app("MSEdgeHTM", "Microsoft Edge")),
        (Opened::Mail, app("Outlook.URL.mailto.15", "Outlook")),
        (Opened::Pdf, app("MSEdgePDF", "Microsoft Edge")),
        (Opened::Photos, app("AppX43hnxtbyyps62jhe9sqpdzxn1790zetc", "Fotos")),
        (Opened::Videos, app("VLC.mp4", "VLC media player")),
        (Opened::Music, app("Spotify", "Spotify")),
    ]
    .into()
}

/// What the icon would have noted: some windows, one of them blocked, and a browser that changed by itself.
fn note(folder: &Path) {
    let one = |program: &str, name: &str, title: &str, last: &str, times, closed, stays| {
        let key = Key { program: program.into(), class: "Popup".into(), title: title.into() };
        let last = match last.split_once('T') {
            Some(("today", hour)) => format!("{}T{hour}:00", &time::now()[..10]),
            _ => format!("2026-12-{last}:00"),
        };
        SeenWindow { key, name: name.into(), title: title.into(), last, times, closed, stays }
    };
    let seen = vec![
        one("cleaner.exe", "PC Cleaner Pro", "Oferta de fin de año", "todayT08:42", 6, 4, false),
        one("nova.exe", "Nova Antivirus", "Renueva hoy con un 60 %", "todayT08:15", 3, 0, false),
        one("turbo.exe", "Turbo Booster", "", "28T21:15", 9, 0, true),
        one("storehub.exe", "StoreHub", "Novedades", "27T19:30", 1, 0, false),
    ];
    let blocked = seen.iter().filter(|one| one.closed > 0 || one.stays);
    let blocked = Blocked { keys: blocked.map(|one| one.key.clone()).collect() };
    let known = apps_of_now();
    let before = [(Opened::Browser, app("FirefoxURL", "Firefox"))].into();
    let written = blocked.save(folder).and_then(|()| Notes { seen }.save(folder));
    written.and_then(|()| KeptApps { known, before }.save(folder)).expect("the folder is ours");
}

/// The Wi-Fi of the made-up PC.
pub fn adapter() -> Adapter {
    let router: IpAddr = [192, 168, 1, 1].into();
    Adapter {
        guid: "{demo}".into(),
        name: "Wi-Fi".into(),
        about: "Intel(R) Wi-Fi 6E AX211 160MHz".into(),
        wifi: true,
        speed: 1_201_000_000,
        gateway: Some(router),
        dns: vec![router],
        own: Vec::new(),
    }
}

fn crashes() -> Report {
    const DAY: u64 = 24 * 60;
    let today = 20_816 * DAY; // 2026-12-29
    let row = |kind, name: &str, module: Option<&str>, count, ago| Crash {
        kind,
        name: name.into(),
        module: module.map(Into::into),
        count,
        last: today - ago * DAY,
    };
    let rows = vec![
        row(Kind::Blue(0x7A), "", None, 1, 3),
        row(Kind::Graphics, "", None, 2, 3),
        row(Kind::Power, "", None, 1, 17),
        row(Kind::Program, "Baldurs Gate 3", Some("nvwgf2umx.dll"), 4, 3),
        row(Kind::Program, "explorer", None, 1, 11),
        row(Kind::Program, "Notas", Some("Notas.exe"), 1, 24),
    ];
    let mut days = vec![Level::Fine; DAYS];
    for (ago, level) in [
        (3, Level::Bad),
        (4, Level::Program),
        (9, Level::Warning),
        (11, Level::Program),
        (17, Level::Warning),
        (24, Level::Program),
    ] {
        days[DAYS - 1 - ago] = level;
    }
    Report { rows, days, ahead: 60 }
}

/// The pictures are of programs that are in every Windows.
fn picture(program: &str) -> Option<icon::Icon> {
    let windows = std::env::var_os("SystemRoot")?;
    icon::of(&std::path::Path::new(&windows).join(program))
}

pub fn openings() -> Vec<Opens> {
    let one = |from, name: &str, title: &str, maker: &str, on| Opens {
        from,
        name: name.into(),
        title: title.into(),
        maker: (!maker.is_empty()).then(|| maker.into()),
        path: None,
        on,
        gone: false,
    };
    let mut all = vec![
        one(From::User, "OneDrive", "Microsoft OneDrive", "Microsoft Corporation", true),
        one(From::User, "Discord", "Discord", "Discord Inc.", true),
        one(From::User, "Steam", "Steam", "Valve Corporation", true),
        one(From::Machine, "RtkAudUService", "Realtek HD Audio", "Realtek Semiconductor", true),
        one(From::Machine32, "AdobeGCInvoker", "Adobe GC Invoker Utility", "Adobe Inc.", false),
        one(From::UserFolder, "Notas.lnk", "Notas", "", false),
        Opens { gone: true, ..one(From::User, "Example", "Example", "", true) },
    ];
    opening::sort(&mut all);
    all
}

const MB: u64 = 1 << 20;

/// Name, maker, version, megas, date, and what makes it different.
const PROGRAMS: [(Root, &str, &str, &str, u64, &str); 12] = [
    (Root::Machine, "7-Zip 24.09 (x64)", "Igor Pavlov", "24.09", 6, "20250211"),
    (Root::Machine32, "Adobe Acrobat Reader", "Adobe Inc.", "24.4", 742, "20260114"),
    (Root::Person, "Discord", "Discord Inc.", "1.0.9180", 412, "20261102"),
    (Root::Machine32, "Epic Games Launcher", "Epic Games, Inc.", "1.3.128", 1180, "20260708"),
    (Root::Machine, "Google Chrome", "Google LLC", "143.0", 0, "20261218"),
    (Root::Machine32, "MSI Afterburner", "MSI Co., LTD", "4.6.6", 61, "20250920"),
    (
        Root::Machine32,
        "Microsoft Visual C++ 2015-2022 Redistributable (x64)",
        "Microsoft Corporation",
        "14.42",
        21,
        "20250603",
    ),
    (Root::Machine, "OBS Studio", "OBS Project", "31.0", 498, "20261005"),
    (Root::Machine32, "Steam", "Valve Corporation", "2.10", 389, "20250603"),
    (Root::Machine, "Toolbar Gratis", "Nadie", "", 0, "20240118"),
    (Root::Machine, "VLC media player", "VideoLAN", "3.0.21", 183, "20250611"),
    (Root::Person, "Zoom Workplace", "Zoom", "6.3", 301, "20260412"),
];

/// What Windows knows of the programs of this PC. `of_person`: the ones of the window.
pub fn programs(pace: Duration, of_person: bool) -> FakePrograms {
    let mut fake = FakePrograms { pace, ..FakePrograms::default() };
    for (root, name, maker, version, megas, date) in PROGRAMS {
        let command = if name == "Toolbar Gratis" { "" } else { "uninstall.exe" };
        let alone = if name == "MSI Afterburner" { "" } else { command };
        let program = Program {
            root,
            key: name.into(),
            name: name.into(),
            maker: maker.into(),
            version: version.into(),
            bytes: megas * MB,
            date: date.into(),
            folder: Some(format!(r"C:\Program Files\{name}").into()),
            picture: None,
            command: command.into(),
            quiet: alone.into(),
            msi: false,
        };
        fake.left.insert(program.id(), left(name, maker, of_person));
        fake.all.push(program);
    }
    fake.busy.insert(r"C:\ProgramData\OBS Studio".into());
    fake
}

fn left(name: &str, maker: &str, of_person: bool) -> Vec<Left> {
    let one = |kind, path: String, sure, what, megas: u64| Left {
        kind,
        path,
        name: None,
        sure,
        what,
        bytes: megas * MB,
    };
    if of_person {
        let data = r"C:\Users\Alex\AppData";
        return vec![
            one(LeftKind::Folder, format!(r"{data}\Roaming\{name}"), Sure::Its, What::Folder, 214),
            one(LeftKind::Folder, format!(r"{data}\Local\{name}"), Sure::Maybe, What::Name, 38),
            one(LeftKind::Key, format!(r"HKCU:\Software\{maker}"), Sure::Other, What::Maker, 0),
        ];
    }
    let programs = format!(r"C:\Program Files\{name}");
    vec![
        one(LeftKind::Folder, programs, Sure::Its, What::Folder, 12),
        one(LeftKind::Folder, format!(r"C:\ProgramData\{name}"), Sure::Maybe, What::Name, 5),
        one(LeftKind::Task, format!(r"\{name} Update"), Sure::Its, What::Task, 0),
    ]
}

/// What there is to clean. `None`: only the administrator program sees it.
const JUNK: [(Junk, Option<u64>); 11] = [
    (Junk::Temp, Some(1434 * MB)),
    (Junk::WindowsTemp, None),
    (Junk::Updates, Some(2355 * MB)),
    (Junk::Delivery, Some(410 * MB)),
    (Junk::Shaders, Some(890 * MB)),
    (Junk::Browsers, Some(1126 * MB)),
    (Junk::Apps, Some(318 * MB)),
    (Junk::Thumbnails, Some(96 * MB)),
    (Junk::Dumps, Some(0)),
    (Junk::Logs, Some(44 * MB)),
    (Junk::Bin, Some(5325 * MB)),
];

/// What the administrator program finds.
pub fn junk_of_windows() -> BTreeMap<Junk, u64> {
    let all = JUNK.into_iter().filter(|(junk, _)| junk.is_of(Side::Windows));
    all.map(|(junk, bytes)| (junk, bytes.unwrap_or(260 * MB))).collect()
}

/// In megas. What ends in `*` is many small files.
const DISK: &[(&str, u64)] = &[
    (r"C:\Windows\WinSxS\*", 9800),
    (r"C:\Windows\System32\*", 14200),
    (r"C:\Windows\Installer\*", 5100),
    (r"C:\pagefile.sys", 9728),
    (r"C:\hiberfil.sys", 6500),
    (r"C:\Program Files\Adobe\*", 11200),
    (r"C:\Program Files\Microsoft Office\*", 3900),
    (r"C:\Program Files\NVIDIA Corporation\*", 1700),
    (r"C:\Program Files (x86)\Steam\steamapps\common\Baldurs Gate 3\Gustav.pak", 78200),
    (r"C:\Program Files (x86)\Steam\steamapps\common\Baldurs Gate 3\Models.pak", 64100),
    (r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike\pak01.vpk", 35600),
    (r"C:\Program Files (x86)\Steam\steamapps\shadercache\*", 6200),
    (r"C:\ProgramData\Epic\*", 2100),
    (r"C:\Users\Alex\AppData\Local\*", 38700),
    (r"C:\Users\Alex\AppData\Roaming\*", 9100),
    (r"C:\Users\Alex\Videos\Partidas\Final del torneo.mp4", 24300),
    (r"C:\Users\Alex\Videos\Partidas\Noche del viernes.mp4", 18800),
    (r"C:\Users\Alex\Videos\Partidas\Mejores jugadas.mp4", 9400),
    (r"C:\Users\Alex\Videos\Boda de Ana.mkv", 7300),
    (r"C:\Users\Alex\Videos\*", 2100),
    (r"C:\Users\Alex\Downloads\Win11_Spanish_x64.iso", 6100),
    (r"C:\Users\Alex\Downloads\Boda de Ana (1).mkv", 7300),
    (r"C:\Users\Alex\Downloads\Fotos Lisboa.zip", 3450),
    (r"C:\Users\Alex\Downloads\Fotos Lisboa (1).zip", 3450),
    (r"C:\Users\Alex\Downloads\Fotos Lisboa (2).zip", 3450),
    (r"C:\Users\Alex\Downloads\Presupuesto.iso", 1200),
    (r"C:\Users\Alex\Downloads\*", 5200),
    (r"C:\Users\Alex\Documents\Proyecto final.psd", 1900),
    (r"C:\Users\Alex\Documents\Proyecto final - copia.psd", 1900),
    (r"C:\Users\Alex\Documents\*", 4200),
    (r"C:\Users\Alex\Pictures\2025\*", 21400),
    (r"C:\Users\Alex\Pictures\2026\*", 17800),
    (r"C:\Users\Alex\Music\*", 11900),
    (r"C:\Windows.old\*", 18300),
    (r"D:\Copias\Copia de diciembre.vhdx", 312000),
    (r"D:\Copias\Copia de junio.vhdx", 287000),
    (r"D:\Juegos\*", 74000),
];

fn tree(files: &[&(&str, u64)]) -> Tree {
    let mut tree = Tree::default();
    tree.folders.push(Folder::default());
    let put = |tree: &mut Tree, at: u32, name: &str| {
        let inside = tree.folders[at as usize].folders.iter().copied();
        let found = inside.into_iter().find(|id| &*tree.folders[*id as usize].name == name);
        if let Some(id) = found {
            return id;
        }
        let id = tree.folders.len() as u32;
        tree.folders[at as usize].folders.push(id);
        let folder = Folder { name: name.into(), parent: Some(at), ..Folder::default() };
        tree.folders.push(folder);
        id
    };
    for (path, megas) in files.iter().map(|one| (one.0, one.1)) {
        let mut parts = path.split('\\').collect::<Vec<_>>();
        let name = parts.pop().expect("a path has a name");
        let drive = format!(r"{}\", parts.remove(0));
        let mut at = put(&mut tree, 0, &drive);
        for part in parts {
            at = put(&mut tree, at, part);
        }
        let bytes = megas * MB;
        let folder = &mut tree.folders[at as usize];
        if name == "*" {
            folder.small_bytes += bytes;
            folder.small += (megas * 7) as u32;
        } else {
            let file = File { name: name.into(), bytes, length: bytes, written: 0, made: 0 };
            folder.files.push(file);
            tree.kinds[FileKind::of(name) as usize] += bytes;
        }
        let count = if name == "*" { megas * 7 } else { 1 };
        let mut at = Some(at);
        while let Some(id) = at {
            let folder = &mut tree.folders[id as usize];
            folder.bytes += bytes;
            folder.count += count;
            at = folder.parent;
        }
    }
    let closed = [
        r"C:\Windows",
        r"C:\Program Files",
        r"C:\Program Files (x86)",
        r"C:\ProgramData",
        r"C:\Users\Alex\AppData",
    ];
    let kept = ["Downloads", "Documents", "Pictures", "Videos", "Music"];
    let kept = kept.map(|name| format!(r"C:\Users\Alex\{name}").into());
    tree.guard(&closed.map(Into::into), &kept);
    tree
}

impl Hands for DemoHands {
    fn openings(&self) -> Vec<Opening> {
        std::thread::sleep(self.pace / 2);
        let pictures = ["explorer.exe", "notepad.exe", "regedit.exe", r"System32\mspaint.exe"];
        let all = openings().into_iter().zip(pictures.into_iter().cycle());
        all.map(|(opens, program)| Opening {
            icon: picture(program).filter(|_| !opens.gone),
            opens,
        })
        .collect()
    }

    fn measure(&self, measured: &(dyn Fn(Junk, Option<u64>) + Sync)) {
        for (junk, bytes) in JUNK {
            std::thread::sleep(self.pace / 8);
            let is_gone = self.cleaned.lock().expect("nobody panics").contains(&junk);
            measured(junk, if is_gone { bytes.map(|_| 0) } else { bytes });
        }
    }

    fn clean(&self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<(), String> {
        let bytes = JUNK.iter().find(|one| one.0 == junk).and_then(|one| one.1).unwrap_or(0);
        for part in 1..=8 {
            std::thread::sleep(self.pace / 6);
            gone(bytes * part / 8);
        }
        self.cleaned.lock().expect("nobody panics").insert(junk);
        Ok(())
    }

    fn drives(&self) -> Vec<Drive> {
        let one = |path: &str, size: u64, free: u64| Drive {
            path: path.into(),
            size: size * 1024 * MB,
            free: free * 1024 * MB,
        };
        vec![one(r"C:\", 931, 142), one(r"D:\", 1863, 1204)]
    }

    fn look(&self, place: &Where, going: &Going) -> Option<Tree> {
        let files: Vec<_> = match place {
            Where::Person => DISK.iter().filter(|(path, _)| path.contains("Alex")).collect(),
            Where::Drive(drive) => {
                let drive = drive.to_string_lossy();
                DISK.iter().filter(|(path, _)| path.starts_with(&*drive)).collect()
            }
        };
        for (_, megas) in &files {
            std::thread::sleep(self.pace / 12);
            going.files.fetch_add(megas * 7 + 311, Relaxed);
            going.bytes.fetch_add(megas * MB, Relaxed);
            if going.stop.load(Relaxed) {
                return None;
            }
        }
        Some(tree(&files))
    }

    fn forgotten(&self, tree: &Tree) -> Vec<Found> {
        let mut all = largest(tree, usize::MAX);
        all.retain(|file| {
            ["Win11_Spanish_x64.iso", "Presupuesto.iso"].iter().any(|it| file.path.ends_with(it))
        });
        all
    }

    fn same(&self, tree: &Tree, going: &Going) -> Option<Vec<Vec<Found>>> {
        for _ in 0..10 {
            std::thread::sleep(self.pace / 6);
            going.bytes.fetch_add(310 * MB, Relaxed);
            if going.stop.load(Relaxed) {
                return None;
            }
        }
        let mut sizes: BTreeMap<u64, Vec<Found>> = BTreeMap::new();
        for file in largest(tree, usize::MAX) {
            sizes.entry(file.bytes).or_default().push(file);
        }
        let mut groups: Vec<_> = sizes.into_values().rev().filter(|all| all.len() > 1).collect();
        for group in &mut groups {
            first_the_one_that_stays(group, Path::new(r"C:\Users\Alex\Downloads"));
        }
        Some(groups)
    }

    fn is_still(&self, _: &Found) -> bool {
        true
    }

    fn recycle(&self, path: &Path) -> Result<(), String> {
        std::thread::sleep(self.pace / 3);
        let is_open = path.ends_with("Presupuesto.iso");
        if is_open { Err("Está en uso, o Windows no deja quitarlo.".into()) } else { Ok(()) }
    }

    fn show(&self, _: &Path) {}

    fn programs(&self) -> &dyn Programs {
        &self.programs
    }

    fn installed(&self) -> Vec<Installed> {
        std::thread::sleep(self.pace / 2);
        let logos = [
            ("7-Zip", "7zip.7zip"),
            ("Discord", "Discord.Discord"),
            ("Google", "Google.Chrome"),
            ("OBS", "OBSProject.OBSStudio"),
            ("Steam", "Valve.Steam"),
            ("VLC", "VideoLAN.VLC"),
            ("Zoom", "Zoom.Zoom"),
        ];
        let logo_of = |name: &str| {
            let one = logos.iter().find(|(start, _)| name.starts_with(start));
            one.and_then(|(_, id)| logo(id)).or_else(|| picture("notepad.exe"))
        };
        let gone =
            |fake: &FakePrograms, id: &str| fake.gone.lock().expect("nobody panics").contains(id);
        let all = self.programs.all.iter();
        let all = all.filter(|one| {
            let id = one.id();
            !gone(&self.programs, &id) && !gone(&self.windows, &id)
        });
        let programs = all.map(|program| Installed {
            id: program.id(),
            name: program.name.clone(),
            maker: program.maker.clone(),
            version: program.version.clone(),
            bytes: program.bytes,
            date: program.date.clone(),
            icon: logo_of(&program.name),
            origin: Origin::Program(Box::new(program.clone())),
        });
        let apps = self.apps.lock().expect("nobody panics").clone();
        let apps = apps.into_iter().map(|name| Installed {
            id: name.into(),
            name: name.into(),
            maker: "Microsoft Store".into(),
            version: String::new(),
            bytes: 0,
            date: String::new(),
            icon: if name == "Spotify" { logo("Spotify.Spotify") } else { None },
            origin: Origin::Store(name.into()),
        });
        programs.chain(apps).collect()
    }

    fn copies(&self) -> Vec<(Side, Copy)> {
        let of = |side: Side, fake: &FakePrograms| {
            fake.copies().into_iter().map(move |copy| (side, copy)).collect::<Vec<_>>()
        };
        [of(Side::Person, &self.programs), of(Side::Windows, &self.windows)].concat()
    }

    fn has(&self) -> Result<Vec<String>, String> {
        std::thread::sleep(self.pace);
        let all = ["7zip.7zip", "Google.Chrome", "Valve.Steam", "VideoLAN.VLC", "Discord.Discord"];
        Ok(all.map(Into::into).into())
    }

    fn updates(&self) -> Result<Vec<Update>, String> {
        std::thread::sleep(self.pace * 2);
        let all = [
            ("7zip.7zip", "24.09", "25.01"),
            ("Google.Chrome", "143.0.7499.40", "143.0.7499.110"),
            ("OBSProject.OBSStudio", "31.0.0", "32.0.2"),
            ("VideoLAN.VLC", "3.0.21", "3.0.23"),
        ];
        let done = self.windows.changed.lock().expect("nobody panics").clone();
        let all = all.into_iter().filter(|(id, ..)| !done.iter().any(|(_, one)| one == id));
        Ok(all
            .map(|(id, from, to)| Update {
                id: id.into(),
                name: find(id).map_or(id, |app| app.name).into(),
                from: from.into(),
                to: to.into(),
            })
            .collect())
    }

    fn remove_app(&self, package: &str) -> Result<(), String> {
        std::thread::sleep(self.pace * 2);
        self.apps.lock().expect("nobody panics").retain(|name| *name != package);
        Ok(())
    }

    fn repair(&self, _: Repair) -> Result<Ending, String> {
        std::thread::sleep(self.pace * 4);
        Ok(Ending::Done)
    }

    fn battery(&self) -> Option<Battery> {
        let past = (0..24_u8).map(|week| {
            let (month, day) = (week / 4 + 7, week % 4 * 7 + 1);
            (format!("2026-{month:02}-{day:02}"), 100 - week / 2)
        });
        Some(Battery { design: 57_000, full: 50_730, cycles: Some(98), past: past.collect() })
    }

    fn adapters(&self) -> (Vec<Adapter>, Vec<IpAddr>) {
        let own = self.shared.dns.lock().expect("nobody panics").clone();
        let dns = if own.is_empty() { adapter().dns } else { own.clone() };
        (vec![Adapter { own, dns, ..adapter() }], Vec::new())
    }

    fn ping(&self, to: IpAddr) -> Option<f64> {
        let (usual, jump, lost) =
            if to == IpAddr::from([192, 168, 1, 1]) { (2.0, 6.0, 0.0) } else { (14.0, 28.0, 0.03) };
        let time = usual + self.chance().powi(6) * jump + self.chance() * 2.0;
        (self.chance() >= lost).then_some(time)
    }

    fn dns_time(&self, server: IpAddr) -> Option<f64> {
        std::thread::sleep(self.pace / 2);
        let known = Dns::ALL.into_iter().find(|dns| dns.servers().contains(&server));
        Some(match known {
            Some(Dns::Cloudflare) => 9.0,
            Some(Dns::Google) => 17.0,
            Some(Dns::Quad9) => 23.0,
            _ => 31.0,
        })
    }

    fn speed(&self, stop: &AtomicBool, say: &dyn Fn(Speed)) -> Result<Option<Speed>, String> {
        let mut speed = Speed { phase: Phase::Ping, ..Speed::default() };
        for i in 0..76_u8 {
            if stop.load(Relaxed) {
                return Ok(None);
            }
            say(speed.clone());
            std::thread::sleep(self.pace / 6);
            speed.done = f64::from(i) / 76.0;
            (speed.ping, speed.jitter) = (Some(14.0), Some(2.1));
            let full = |from: u8| 1.0 - (-f64::from(i - from) / 5.0).exp() * 0.9;
            let now = 0.92 + self.chance() * 0.1;
            match i {
                0..6 => {}
                6..42 => {
                    speed.phase = Phase::Down;
                    speed.down = Some(612.0 * now * full(6));
                }
                _ => {
                    speed.phase = Phase::Up;
                    speed.down = Some(604.0);
                    speed.up = Some(318.0 * now * full(42));
                }
            }
        }
        Ok(Some(Speed { done: 1.0, up: Some(311.0), busy: Some(52.0), ..speed }))
    }

    fn crashes(&self) -> Option<Report> {
        std::thread::sleep(self.pace);
        Some(crashes())
    }

    fn starts(&self) -> bool {
        self.starts.load(Relaxed)
    }

    fn set_start(&self, on: bool) {
        self.starts.store(on, Relaxed);
    }

    fn open_window(&self, small: bool) {
        another(if small { &["--small"] } else { &[] });
    }

    fn open_at(&self, spot: Spot) {
        another(&["--page", spot.word()]);
    }

    fn open_programs(&self) -> Vec<OpenOne> {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let id = |name: &str| match name {
            "Brave" => "Brave.Brave",
            "Discord" => "Discord.Discord",
            "Steam" => "Valve.Steam",
            "Spotify" => "Spotify.Spotify",
            _ => "",
        };
        open.into_iter().map(|open| OpenOne { icon: logo(id(&open.name)), open }).collect()
    }

    /// One stays, as if it asked whether something is saved.
    fn close_program(&self, program: &Path, wait: bool) -> bool {
        std::thread::sleep(self.pace * 2);
        if wait && program.ends_with("writer.exe") {
            return false;
        }
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        open.retain(|one| one.program != program);
        true
    }

    fn quick_scan(&self, stop: &AtomicBool) -> Defender {
        for _ in 0..12 {
            if stop.load(Relaxed) {
                break;
            }
            std::thread::sleep(self.pace);
        }
        Defender::Clean
    }

    fn tools(&self) -> Vec<Tool> {
        Tool::ALL.into()
    }

    /// Only the calculator does not open, to see how that looks.
    fn open_tool(&self, tool: Tool) -> bool {
        tool != Tool::Calculator
    }

    fn notes(&self) -> Option<&Path> {
        Some(self.notes.path())
    }

    fn apps(&self) -> Apps {
        apps_of_now()
    }

    fn has_app(&self, _: &App) -> bool {
        true
    }

    fn choose_app(&self, _: Opened, _: Option<&App>) {}

    /// The icon would start to note.
    fn wake_icon(&self) {
        note(self.notes.path());
    }

    fn tell_icon(&self) {}

    fn around(&self) -> Around {
        let version = env!("CARGO_PKG_VERSION").into();
        Around { version, installed: true, enabled: true, ..Around::default() }
    }

    fn newest(&self) -> Result<Option<String>, String> {
        std::thread::sleep(self.pace);
        Ok(Some("3.1.0".into()))
    }

    fn set_updates(&self, _: bool) {}

    fn installer(&self, _: &dyn Fn(u8)) -> Result<(), String> {
        Ok(())
    }

    fn close_window(&self) {}

    fn sheet(&self) -> Sheet {
        let module = Module { bytes: 16 << 30, kind: "DDR5", speed: 4800 };
        let disk =
            |name: &str, bytes| sheet::Disk { name: name.into(), bytes, kind: "SSD", bus: "NVMe" };
        std::thread::sleep(self.pace);
        Sheet {
            windows: "Windows 11 Home 25H2 (26200.7462)".into(),
            pc: String::new(),
            board: "MSI MAG B650 TOMAHAWK WIFI".into(),
            bios: "1.L0 · 2026-08-19".into(),
            processor: "AMD Ryzen 7 7800X3D 8-Core Processor".into(),
            cores: Some((8, 16)),
            cards: vec![
                Card {
                    name: "NVIDIA GeForce RTX 4070".into(),
                    driver: "32.0.15.9180".into(),
                    date: "2026-11-24".into(),
                },
                Card {
                    name: "AMD Radeon(TM) Graphics".into(),
                    driver: "32.0.21025.1024".into(),
                    date: "2026-05-06".into(),
                },
            ],
            memory: vec![module; 2],
            disks: vec![
                disk("Samsung SSD 990 PRO 1TB", 1_000_204_886_016),
                disk("WD_BLACK SN770 2TB", 2_000_398_934_016),
            ],
            secure_boot: Some(true),
            tpm: "2.0".into(),
            isolation: Some(true),
            card_orders: Some(true),
            plan: "Equilibrado".into(),
        }
    }

    fn copy(&self, _: &str) -> bool {
        true
    }

    fn reliability(&self) {}

    fn session(&self) -> (Vec<Running>, Option<Mine>, Option<Kept>) {
        let mine = self.closed.lock().expect("nobody panics").clone();
        let is_closed = |name: &str| mine.iter().flat_map(|m| &m.apps).any(|one| one.name == name);
        let all = OPEN.iter().filter(|(name, _)| !is_closed(name));
        let running = all.map(|(name, mega)| Running { name, bytes: mega << 20 }).collect();
        let file = self.shared.session.lock().expect("nobody panics").clone();
        (running, mine, file.and_then(|file| Kept::load(&file)))
    }

    fn close(&self, apps: &[&'static str]) -> Result<Mine, String> {
        std::thread::sleep(self.pace * 3);
        let one = |name: &&str| Closed { name: (*name).into(), opens: Vec::new() };
        let mine =
            Mine { since: time::now(), apps: apps.iter().map(one).collect(), freed: 1_640 << 20 };
        *self.closed.lock().expect("nobody panics") = Some(mine.clone());
        Ok(mine)
    }

    fn open_again(&self, _: &[Closed]) -> Vec<String> {
        std::thread::sleep(self.pace * 3);
        *self.closed.lock().expect("nobody panics") = None;
        Vec::new()
    }

    fn free(&self) -> u64 {
        std::thread::sleep(self.pace * 2);
        self.freed.store(FREED, Relaxed);
        FREED
    }

    fn measures(&self) -> Vec<Measure> {
        self.measures.lock().expect("nobody panics").clone()
    }

    fn keep(&self, all: &[Measure]) {
        *self.measures.lock().expect("nobody panics") = all.into();
    }

    fn watch(&self, stop: &AtomicBool) -> Seen {
        while !stop.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let times = |antivirus: f64| {
            [((7, "MsMpEng.exe".into()), antivirus), ((8, "chrome.exe".into()), antivirus / 2.0)]
        };
        Seen {
            time: time::now(),
            front: [(GAME, 110), (1, 4)].into(),
            before: times(100.0).into(),
            after: times(130.0).into(),
            seconds: 60.0,
            cores: 8,
            load: Load { card: Some((71.0, 8.0)), heat: Some(68), free: Some(5.2) },
            screens: vec![165.0],
            own: 1,
        }
    }

    fn sound(&self, _: bool) {}

    fn save_apps(&self, _: &[String]) -> Option<Result<String, String>> {
        std::thread::sleep(self.pace);
        Some(Ok("OptiEleven-Apps.exe".into()))
    }

    fn save_profile(&self, _: &[String]) -> Option<Result<String, String>> {
        std::thread::sleep(self.pace);
        Some(Ok("optieleven-profile.json".into()))
    }

    fn load_profile(&self) -> Option<Result<Vec<String>, String>> {
        std::thread::sleep(self.pace);
        Some(Ok(["ui-ext", "ui-endtask", "ui-dark"].map(String::from).into()))
    }

    fn open_folder(&self) {}

    fn pulse(&self, stop: &AtomicBool, say: &dyn Fn(Pulse)) {
        const GB: u64 = 1 << 30;
        for turn in 0_u32.. {
            let wave = |fast: f64, high: f64| (f64::from(turn) * fast).sin() * high;
            say(Pulse {
                processor: Some(24.0 + wave(0.9, 11.0)),
                card: Some(Graphics {
                    name: "NVIDIA GeForce GTX 1660 SUPER".into(),
                    busy: Some(38.0 + wave(0.6, 17.0)),
                    heat: Some(52 + turn % 4),
                }),
                memory: Memory {
                    total: 16 * GB,
                    free: 7 * GB - u64::from(turn % 5) * GB / 10 + self.freed.load(Relaxed),
                },
                disk: Some(Disk { letter: 'C', free: 212 * GB, size: 931 * GB }),
            });
            for _ in 0..30 {
                if stop.load(Relaxed) {
                    return;
                }
                std::thread::sleep((self.pace / 14).max(Duration::from_millis(5)));
            }
        }
    }
}

/// Open, and how many MB they use.
const OPEN: [(&str, u64); 5] = [
    ("OneDrive", 184),
    ("Microsoft Teams", 912),
    ("Widgets", 61),
    ("Navegadores", 1_730),
    ("Discord", 402),
];

const GAME: u32 = 4242;

/// What PresentMon would have written of a minute.
pub fn drawn() -> Vec<Drawn> {
    let second = |second: u16| 138 + (second * 7) % 13 - if second % 17 == 5 { 41 } else { 0 };
    let line: Vec<u16> = (0..60).map(second).collect();
    let images: u32 = line.iter().copied().map(u32::from).sum();
    vec![Drawn {
        program: "Cyberpunk2077.exe".into(),
        process: GAME,
        images,
        seconds: 60.0,
        fps: f64::from(images) / 60.0,
        low: 91.3,
        gpu: Some(97.0),
        line,
    }]
}

fn measures() -> Vec<Measure> {
    let one = |time: &str, game: &str, fps: f64, low: f64| Measure {
        time: time.into(),
        game: game.into(),
        fps,
        low,
        ..Measure::default()
    };
    vec![
        one("2026-12-27T19:40:00", "Cyberpunk2077.exe", 124.8, 80.2),
        one("2026-12-27T19:22:00", "Cyberpunk2077.exe", 123.9, 78.8),
        one("2026-12-21T22:05:00", "cs2.exe", 288.0, 141.5),
    ]
}
