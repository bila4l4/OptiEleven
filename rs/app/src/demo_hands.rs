//! The tools on a made-up PC.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use optieleven_core::check::facts::From;
use optieleven_core::clean::{Junk, Side};
use optieleven_core::disk::kinds::Kind;
use optieleven_core::disk::same::{Found, first_the_one_that_stays, largest};
use optieleven_core::disk::{Drive, File, Folder, Going, Tree};
use optieleven_core::opening::{self, Opens};

use crate::hands::{Hands, Opening};
use crate::icon;
use crate::space::Where;

pub struct DemoHands {
    pace: Duration,
    cleaned: Mutex<BTreeSet<Junk>>,
}

impl DemoHands {
    pub fn new(pace: Duration) -> Self {
        Self { pace, cleaned: Mutex::default() }
    }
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
            tree.kinds[Kind::of(name) as usize] += bytes;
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
}
