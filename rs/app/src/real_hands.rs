//! The tools on this PC.

use std::path::{Path, PathBuf};

use optieleven_core::clean::places::Places;
use optieleven_core::clean::{self, Junk, Side};
use optieleven_core::disk::bin::recycle;
use optieleven_core::disk::same::{Found, same};
use optieleven_core::disk::{self, Drive, Going, Tree};
use optieleven_core::folders::Folders;
use optieleven_core::opening;
use optieleven_core::programs::copies::{self, Copy};
use optieleven_core::programs::winget::{self, Update};
use optieleven_core::programs::{Programs, RealPrograms, installed, store};

use crate::hands::{Hands, Opening};
use crate::programs::{Installed, Origin};
use crate::space::Where;
use crate::{icon, this_pc};

pub struct RealHands {
    /// Only what is of this person, without rights.
    programs: RealPrograms,
    /// Where the administrator program keeps its copies. Everyone can read them.
    windows: Option<PathBuf>,
}

impl RealHands {
    pub fn open() -> Self {
        let folders = Folders::of_this_pc().ok();
        let of_person = folders.as_ref().map(|folders| folders.user.join("uninstall"));
        Self {
            programs: RealPrograms { side: Side::Person, copies: of_person.unwrap_or_default() },
            windows: folders.map(|folders| folders.secure.join("uninstall")),
        }
    }
}

impl Hands for RealHands {
    fn openings(&self) -> Vec<Opening> {
        let all = opening::all().into_iter();
        all.map(|opens| Opening { icon: opens.path.as_deref().and_then(icon::of), opens }).collect()
    }

    fn measure(&self, measured: &(dyn Fn(Junk, Option<u64>) + Sync)) {
        let Ok(places) = Places::of_this_pc() else {
            return Junk::ALL.into_iter().for_each(|junk| measured(junk, None));
        };
        // side by side: one with many files does not make the others wait
        std::thread::scope(|scope| {
            for junk in Junk::ALL {
                let places = &places;
                scope.spawn(move || {
                    let sides = [Side::Person, Side::Windows].into_iter();
                    let sides = sides.filter(|side| junk.is_of(*side));
                    let all: Vec<_> =
                        sides.map(|side| clean::measure(junk, side, places)).collect();
                    measured(junk, all.into_iter().sum());
                });
            }
        });
    }

    fn clean(&self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<(), String> {
        let places = Places::of_this_pc().map_err(|e| e.message)?;
        clean::clean(junk, Side::Person, &places, gone).map(drop).map_err(|e| e.message)
    }

    fn drives(&self) -> Vec<Drive> {
        disk::drives()
    }

    fn look(&self, place: &Where, going: &Going) -> Option<Tree> {
        let roots = match place {
            Where::Person => disk::of_the_person(),
            Where::Drive(path) => vec![path.clone()],
        };
        let mut tree = disk::scan(&roots, going)?;
        tree.guard(&disk::of_programs(), &disk::of_every_pc());
        Some(tree)
    }

    fn same(&self, tree: &Tree, going: &Going) -> Option<Vec<Vec<Found>>> {
        same(tree, &disk::downloads().unwrap_or_default(), going)
    }

    fn is_still(&self, file: &Found) -> bool {
        file.is_still()
    }

    fn recycle(&self, path: &Path) -> Result<(), String> {
        recycle(path).map_err(|e| e.message)
    }

    fn show(&self, path: &Path) {
        this_pc::show(path);
    }

    fn programs(&self) -> &dyn Programs {
        &self.programs
    }

    fn installed(&self) -> Vec<Installed> {
        let programs = installed::all().into_iter().map(|program| Installed {
            id: program.id(),
            name: program.name.clone(),
            maker: program.maker.clone(),
            version: program.version.clone(),
            bytes: program.bytes,
            date: program.date.clone(),
            icon: program.picture.as_ref().and_then(|(path, at)| icon::of_number(path, *at)),
            origin: Origin::Program(Box::new(program)),
        });
        let apps = store::all().into_iter().map(|app| Installed {
            icon: app.picture.and_then(|path| picture_of(&path)),
            origin: Origin::Store(app.id.clone()),
            id: app.id,
            name: app.name,
            maker: app.maker,
            version: String::new(),
            bytes: 0,
            date: String::new(),
        });
        programs.chain(apps).collect()
    }

    fn copies(&self) -> Vec<(Side, Copy)> {
        let of_person = self.programs.copies().into_iter().map(|copy| (Side::Person, copy));
        let of_windows = self.windows.iter().flat_map(|folder| copies::all(folder));
        let mut all: Vec<_> =
            of_person.chain(of_windows.map(|copy| (Side::Windows, copy))).collect();
        // the newest first
        all.sort_by(|a, b| b.1.id.cmp(&a.1.id));
        all
    }

    fn has(&self) -> Result<Vec<String>, String> {
        winget::installed().map_err(winget::Why::text)
    }

    fn updates(&self) -> Result<Vec<Update>, String> {
        winget::updates().map_err(winget::Why::text)
    }

    fn remove_app(&self, package: &str) -> Result<(), String> {
        store::remove(package).map_err(|e| e.message)
    }
}

/// The logo of an app is already a picture. Something larger than any logo is not one.
fn picture_of(path: &Path) -> Option<icon::Icon> {
    const LARGEST: u64 = 1 << 20;
    let small = std::fs::metadata(path).is_ok_and(|about| about.len() <= LARGEST);
    small.then(|| std::fs::read(path).ok()).flatten().map(Into::into)
}
