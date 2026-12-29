//! What this account has of OptiEleven outside its folder: the entry of Settings > Apps, Win+R, and the shortcuts. The same as
//! in 2.9. It is written by a program without administrator rights.

use std::path::{Path, PathBuf};

use serde_json::Value;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData,
    FOLDERID_Startup,
};

use super::folders::{is_ours, remove_ours, weight};
use super::{Paths, Version, user_copy};
use crate::folders::known;
use crate::icon::{LINK, save_link, set_start};
use crate::programs::run::target;
use crate::real::RealSystem;
use crate::secure::is_link;
use crate::system::{Error, Kind, Result, System, why};
use crate::time;

const ENTRY: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OptiEleven";
const RUN: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\OptiEleven.exe";
const MENU: &str = "OptiEleven.lnk";
/// The same button in the taskbar for the window and for its shortcut.
pub const ID: &str = "OptiEleven.Panel";

/// The entry of Settings > Apps, with this version, and what Win+R opens.
pub fn register(sys: &mut dyn System, app: &Path) -> Result<()> {
    let Some(version) = Version::at(app).map(|version| version.to_string()) else { return Ok(()) };
    let program = app.join("OptiEleven.exe");
    let is = |name: &str, wanted: &str| sys.reg(ENTRY, name).is_ok_and(|s| s.value == *wanted);
    if is("DisplayVersion", &version) && is("InstallLocation", &app.to_string_lossy()) {
        return Ok(());
    }
    // without the day Windows shows the last time that this was written
    let day = sys.reg(ENTRY, "InstallDate")?.value;
    let is_day =
        day.as_str().is_some_and(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()));
    let day = if is_day { day } else { time::now()[..10].replace('-', "").into() };
    let quoted = format!("\"{}\"", program.display());
    let texts = [
        ("DisplayName", "OptiEleven".into()),
        ("DisplayVersion", version.into()),
        ("Publisher", "OptiEleven".into()),
        ("URLInfoAbout", "https://optieleven.app".into()),
        ("HelpLink", "https://github.com/bila4l4/OptiEleven/issues".into()),
        ("InstallDate", day),
        ("DisplayIcon", Value::from(program.to_string_lossy())),
        ("InstallLocation", Value::from(app.to_string_lossy())),
        ("UninstallString", format!("{quoted} -Uninstall").into()),
        ("QuietUninstallString", format!("{quoted} -Uninstall -Quiet").into()),
    ];
    for (name, text) in &texts {
        sys.set_reg(ENTRY, name, text, Kind::String)?;
    }
    for (name, number) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", weight(app))] {
        sys.set_reg(ENTRY, name, &number.into(), Kind::DWord)?;
    }
    sys.set_reg(RUN, "", &program.to_string_lossy().into(), Kind::String)?;
    sys.set_reg(RUN, "Path", &app.to_string_lossy().into(), Kind::String)
}

/// Where the shortcuts of a person are.
pub struct Links {
    pub programs: PathBuf,
    pub others: Vec<PathBuf>,
    /// The folder of OptiEleven in the profile, with the note that the shortcut was already put once.
    pub data: PathBuf,
}

impl Links {
    pub fn of_this_person() -> Result<Self> {
        let pinned = r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar";
        Ok(Self {
            programs: known(&FOLDERID_Programs)?,
            others: vec![
                known(&FOLDERID_Startup)?,
                known(&FOLDERID_Desktop)?,
                known(&FOLDERID_RoamingAppData)?.join(pinned),
            ],
            data: known(&FOLDERID_LocalAppData)?.join("OptiEleven"),
        })
    }

    /// The shortcuts of these folders that go to a program of OptiEleven in `app`.
    fn to(&self, app: &Path) -> Vec<(PathBuf, PathBuf)> {
        let mut found = Vec::new();
        for folder in self.others.iter().chain([&self.programs]) {
            for link in links_in(folder) {
                if let Some(to) = target(&link)
                    && to.parent().is_some_and(|own| same(own, app))
                {
                    found.push((link, to));
                }
            }
        }
        found
    }

    /// In the Start menu, only the first time: one that the person deleted does not come back.
    pub fn put(&self, app: &Path) -> Result<()> {
        let program = app.join("OptiEleven.exe");
        let note = self.data.join("startmenu.txt");
        let there = links_in(&self.programs)
            .into_iter()
            .find(|link| link.file_name().is_some_and(|name| name.eq_ignore_ascii_case(MENU)));
        let link = match there {
            // it works, for this copy or for another one
            Some(link) if target(&link).is_some_and(|to| to.is_file()) => {
                let _ = link;
                return Ok(());
            }
            Some(link) => link,
            None if note.is_file() => return Ok(()),
            None => self.programs.join(MENU),
        };
        let write = |file: &Path, text: &str| {
            std::fs::create_dir_all(&self.data).and_then(|()| std::fs::write(file, text))
        };
        // first the note: if it cannot be kept, the shortcut would come back each time
        write(&note, &program.to_string_lossy()).map_err(|e| Error::new(e.to_string()))?;
        save(&link, &program)
    }

    /// The icon next to the clock opens with Windows from the first time on. One that was turned off stays off.
    pub fn start_once(&self, sys: &mut dyn System, startup: &Path, app: &Path) -> Result<()> {
        let note = self.data.join("startup.txt");
        if note.is_file() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.data)
            .and_then(|()| std::fs::write(note, ""))
            .map_err(|e| Error::new(e.to_string()))?;
        if startup.join(LINK).exists() {
            return Ok(());
        }
        set_start(sys, startup, &app.join("OptiEleven-Tray.exe"), true)
    }

    /// The shortcuts of the copy `from` go now to the same program of `app`.
    pub fn move_to(&self, from: &Path, app: &Path) {
        for (link, to) in self.to(from) {
            let new = app.join(to.file_name().unwrap_or_default());
            if new.is_file() {
                let _ = save(&link, &new);
            }
        }
    }

    fn remove(&self, app: &Path) {
        for (link, _) in self.to(app) {
            let _ = std::fs::remove_file(link);
        }
    }
}

fn save(link: &Path, program: &Path) -> Result<()> {
    if let Some(folder) = link.parent() {
        std::fs::create_dir_all(folder).map_err(|e| Error::new(e.to_string()))?;
    }
    let is_icon =
        program.file_name().is_some_and(|name| name.eq_ignore_ascii_case("OptiEleven-Tray.exe"));
    let (says, id) = if is_icon { ("OptiEleven Boost", None) } else { ("OptiEleven", Some(ID)) };
    save_link(link, program, says, id)
        .map_err(|e| Error { message: why(&e), code: Some(e.code().0) })
}

fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

/// Also the ones inside folders that the person made.
fn links_in(folder: &Path) -> Vec<PathBuf> {
    const DEEP: usize = 3;
    let (mut found, mut left) = (Vec::new(), vec![(folder.to_path_buf(), 0)]);
    while let Some((folder, deep)) = left.pop() {
        for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
            if path.is_dir() {
                if deep < DEEP && !is_link(&path) {
                    left.push((path, deep + 1));
                }
            } else if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("lnk")) {
                found.push(path);
            }
        }
    }
    found
}

/// Each time that the window opens. Only for a copy that was installed: one that the person unpacked leaves nothing in Windows.
pub fn refresh(app: &Path) -> Result<()> {
    let old = user_copy()?;
    let is_installed = super::is_installed(app);
    if !is_installed && !same(app, &old) {
        return Ok(());
    }
    let links = Links::of_this_person()?;
    if is_installed && is_ours(&old) {
        // the one of before, that this one replaces
        links.move_to(&old, app);
        if super::running::from(&old).is_empty() {
            let _ = remove_ours(&old);
            if let Some(paths) = Paths::of(&old) {
                let _ = remove_ours(&paths.next);
                let _ = remove_ours(&paths.previous);
            }
        }
    }
    links.put(app)?;
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    if is_installed {
        let _ = links.start_once(&mut sys, &known(&FOLDERID_Startup)?, app);
    }
    register(&mut sys, app)
}

/// Everything that this account has of it, with its preferences. The changes of Windows and their undo copies stay.
pub fn remove(app: &Path) -> Result<()> {
    let links = Links::of_this_person()?;
    links.remove(app);
    let _ = std::fs::remove_file(known(&FOLDERID_Startup)?.join(LINK));
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    sys.delete_key(ENTRY)?;
    sys.delete_key(RUN)?;
    // a copy that is in the folder of the preferences is not deleted here: it is running
    for entry in std::fs::read_dir(&links.data).into_iter().flatten().flatten() {
        let path = entry.path();
        if same(&path, app) {
            continue;
        }
        let _ = if path.is_dir() && !is_link(&path) {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
    }
    let _ = std::fs::remove_dir(&links.data);
    Ok(())
}
