//! The tools on this PC.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use optieleven_core::clean::places::Places;
use optieleven_core::clean::{self, Junk, Side};
use optieleven_core::disk::bin::recycle;
use optieleven_core::disk::same::{Found, forgotten, same};
use optieleven_core::disk::{self, Drive, Going, Tree};
use optieleven_core::files::answer::Defender;
use optieleven_core::files::read::quick_scan;
use optieleven_core::folders::Folders;
use optieleven_core::fps::{self, Measure};
use optieleven_core::icon::{self as beside_clock, startup_folder};
use optieleven_core::install::Checks;
use optieleven_core::live::{self, Seen};
use optieleven_core::meter::{Meter, Pulse};
use optieleven_core::network::{self, Adapter, dns};
use optieleven_core::opening;
use optieleven_core::ours;
use optieleven_core::profile;
use optieleven_core::programs::carry;
use optieleven_core::programs::copies::{self, Copy};
use optieleven_core::programs::winget::{self, Update};
use optieleven_core::programs::{Programs, RealPrograms, installed, store};
use optieleven_core::real::RealSystem;
use optieleven_core::repair::battery::Battery;
use optieleven_core::repair::crashes::Report;
use optieleven_core::repair::{self, Ending, Repair};
use optieleven_core::sheet::Sheet;
use optieleven_core::tools::defaults::{self, App as Opener, Apps, Kind};
use optieleven_core::tools::running;
use optieleven_core::tools::toolbox::Tool;

use optieleven_core::session::person::{self, Closed, Mine, Running};
use optieleven_core::session::{self, App, Kept};
use optieleven_core::time;

use crate::boost::Running as OpenOne;
use crate::edition::STORE;
use crate::hands::{Hands, Opening};
use crate::net::NetError;
use crate::programs::{Installed, Origin};
use crate::space::Where;
use crate::speed::Speed;
use crate::spots::Spot;
use crate::updates::Around;
use crate::{icon, speed, this_pc};

const MEASURES: &str = "fps.json";

pub struct RealHands {
    /// Only what is of this person, without rights.
    programs: RealPrograms,
    /// Where the administrator program keeps its copies. Everyone can read them.
    windows: Option<PathBuf>,
    /// The folder of the preferences, where the window writes.
    own: Option<PathBuf>,
    /// The one where only the administrator program does.
    secure: Option<PathBuf>,
    /// And where it keeps the servers of names that the person had.
    names: Option<PathBuf>,
    /// The pictures of the programs that were seen open.
    icons: Mutex<BTreeMap<PathBuf, Option<icon::Icon>>>,
}

impl RealHands {
    pub fn open() -> Self {
        let folders = Folders::of_this_pc().ok();
        let of_person = folders.as_ref().map(|folders| folders.user.join("uninstall"));
        Self {
            programs: RealPrograms { side: Side::Person, copies: of_person.unwrap_or_default() },
            own: folders.as_ref().map(|folders| folders.user.clone()),
            secure: folders.as_ref().map(|folders| folders.secure.clone()),
            names: folders.as_ref().map(|folders| folders.secure.join("dns.json")),
            windows: folders.map(|folders| folders.secure.join("uninstall")),
            icons: Mutex::default(),
        }
    }
}

fn system() -> RealSystem {
    RealSystem::new(Box::new(|_, _| {}))
}

impl RealHands {
    /// The folder of OptiEleven in the profile, where 2.9 keeps what it knows of its updates.
    fn profile(&self) -> Option<&Path> {
        self.own.as_deref()?.parent()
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

    fn forgotten(&self, tree: &Tree) -> Vec<Found> {
        /// Windows counts from 1601, in parts of a second.
        const BEFORE_1970: Duration = Duration::from_secs(11_644_473_600);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() + BEFORE_1970;
        let downloads = disk::downloads();
        downloads.map_or_else(Vec::new, |it| forgotten(tree, &it, now.as_nanos() as u64 / 100))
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

    fn repair(&self, repair: Repair) -> Result<Ending, String> {
        repair::person::run(repair).map_err(|e| e.message)
    }

    fn battery(&self) -> Option<Battery> {
        repair::battery::read(&std::env::temp_dir())
    }

    fn adapters(&self) -> (Vec<Adapter>, Vec<IpAddr>) {
        let all = network::adapters();
        let kept = self.names.as_deref().map(dns::kept).unwrap_or_default();
        let had = all.first().and_then(|one| kept.get(&one.guid)).cloned();
        (all, had.unwrap_or_default())
    }

    fn ping(&self, to: IpAddr) -> Option<f64> {
        if let IpAddr::V4(to) = to { network::ping(to) } else { None }
    }

    fn dns_time(&self, server: IpAddr) -> Option<f64> {
        // the first question can wake up the network, and a single one can be chance
        let mut times: Vec<f64> = (0..5)
            .filter_map(|_| dns::answer_time((server, 53).into(), "www.microsoft.com"))
            .collect();
        network::middle(&mut times)
    }

    fn speed(&self, stop: &AtomicBool, say: &dyn Fn(Speed)) -> Result<Option<Speed>, String> {
        speed::test(stop, say).map_err(|e| {
            match e {
                NetError::Proxy => e.why(),
                NetError::Busy => {
                    "Cloudflare ha recibido demasiadas pruebas seguidas. Espera unos minutos."
                }
                _ => "No se pudo conectar con Cloudflare. Comprueba tu Internet y prueba otra vez.",
            }
            .into()
        })
    }

    fn crashes(&self) -> Option<Report> {
        repair::crashes::read()
    }

    fn starts(&self) -> bool {
        if STORE {
            return beside_clock::task_starts();
        }
        startup_folder().is_ok_and(|folder| beside_clock::starts(&system(), &folder))
    }

    fn set_start(&self, on: bool) {
        // how it ends is seen when it is looked at again
        if STORE {
            let _ = beside_clock::set_task(on);
        } else if let (Ok(folder), Some(program)) =
            (startup_folder(), this_pc::beside(this_pc::TRAY))
        {
            let _ = beside_clock::set_start(&mut system(), &folder, &program, on);
        }
    }

    fn open_window(&self, small: bool) {
        this_pc::open_window(small);
    }

    fn open_at(&self, spot: Spot) {
        this_pc::open_at(spot);
    }

    fn open_programs(&self) -> Vec<OpenOne> {
        let mut icons = self.icons.lock().unwrap_or_else(PoisonError::into_inner);
        let one = |open: running::Open| {
            let icon = icons.entry(open.program.clone()).or_insert_with(|| icon::of(&open.program));
            OpenOne { icon: icon.clone(), open }
        };
        running::all().into_iter().map(one).collect()
    }

    fn close_program(&self, program: &Path, wait: bool) -> bool {
        if wait { running::close(program) } else { running::end(program) }
    }

    fn quick_scan(&self, stop: &AtomicBool) -> Defender {
        quick_scan(&|| stop.load(Relaxed))
    }

    fn tools(&self) -> Vec<Tool> {
        Tool::ALL.into_iter().filter(|tool| tool.is_there()).collect()
    }

    fn open_tool(&self, tool: Tool) -> bool {
        tool.open()
    }

    fn notes(&self) -> Option<&Path> {
        self.own.as_deref()
    }

    fn apps(&self) -> Apps {
        defaults::read()
    }

    fn has_app(&self, app: &Opener) -> bool {
        defaults::is_there(app)
    }

    fn choose_app(&self, kind: Kind, app: Option<&Opener>) {
        defaults::choose(kind, app);
    }

    fn wake_icon(&self) {
        this_pc::open_icon();
    }

    fn tell_icon(&self) {
        ours::tell_icon();
    }

    fn sheet(&self) -> Sheet {
        optieleven_core::sheet::read()
    }

    fn around(&self) -> Around {
        this_pc::around(self.profile())
    }

    fn newest(&self) -> Result<Option<String>, String> {
        this_pc::newest(self.profile())
    }

    fn set_updates(&self, on: bool) {
        if let Some(folder) = self.profile() {
            let _ = Checks { enabled: on, ..Checks::load(folder) }.save(folder);
        }
    }

    fn installer(&self, say: &dyn Fn(u8)) -> Result<(), String> {
        this_pc::installer(self.profile(), say)
    }

    fn close_window(&self) {
        if let Some(window) = ours::find(ours::WINDOW) {
            window.close();
        }
    }

    fn copy(&self, text: &str) -> bool {
        this_pc::copy(text)
    }

    fn reliability(&self) {
        this_pc::reliability();
    }

    fn session(&self) -> (Vec<Running>, Option<Mine>, Option<Kept>) {
        let mine = self.own.as_ref().and_then(|own| Mine::load(&own.join(person::FILE)));
        let kept = self.secure.as_ref().and_then(|secure| Kept::load(&secure.join(session::FILE)));
        (person::running(), mine, kept)
    }

    fn close(&self, apps: &[&'static str]) -> Result<Mine, String> {
        let could_not = || "No se pudo guardar cómo estaba.".to_string();
        let file = self.own.as_ref().ok_or_else(could_not)?.join(person::FILE);
        let apps: Vec<_> = apps.iter().filter_map(|name| App::find(name)).collect();
        let mut mine = Mine { since: time::now(), ..Mine::default() };
        let before = live::memory().free;
        let keep = |closed: &[Closed]| Mine { apps: closed.into(), ..mine.clone() }.save(&file);
        mine.apps = person::close(&apps, &keep).map_err(|_| could_not())?;
        person::trim();
        mine.freed = live::memory().free.saturating_sub(before);
        mine.save(&file).map_err(|_| could_not())?;
        Ok(mine)
    }

    fn open_again(&self, apps: &[Closed]) -> Vec<String> {
        let problems = person::open_again(apps);
        if let Some(own) = &self.own {
            let _ = std::fs::remove_file(own.join(person::FILE));
        }
        problems
    }

    fn free(&self) -> u64 {
        let bytes = person::free();
        ours::tell_freed(bytes);
        bytes
    }

    fn measures(&self) -> Vec<Measure> {
        let own = self.own.as_ref().map(|own| own.join(MEASURES)).filter(|file| file.exists());
        // the first time, the ones of 2.9
        let old = || self.secure.as_ref().map(|secure| secure.join(MEASURES));
        own.or_else(old).map(|file| fps::load(&file)).unwrap_or_default()
    }

    fn keep(&self, all: &[Measure]) {
        if let Some(own) = &self.own {
            let _ = fps::save(&own.join(MEASURES), all);
        }
    }

    fn watch(&self, stop: &AtomicBool) -> Seen {
        live::watch(stop)
    }

    fn sound(&self, starts: bool) {
        live::sound(starts);
    }

    fn save_profile(&self, ids: &[String]) -> Option<Result<String, String>> {
        let file = this_pc::pick_new("optieleven-profile", "json")?;
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Some(profile::save(&file, ids).map(|()| name).map_err(|e| e.message))
    }

    fn save_apps(&self, ids: &[String]) -> Option<Result<String, String>> {
        let file = this_pc::pick_new("OptiEleven-Apps", "exe")?;
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let program = this_pc::beside("OptiEleven-Apps.exe").and_then(|it| std::fs::read(it).ok());
        let Some(program) = program else {
            return Some(Err("Falta un archivo de OptiEleven. Instálalo otra vez.".into()));
        };
        let saved = std::fs::write(&file, carry::with_list(&program, ids));
        Some(saved.map(|()| name).map_err(|e| optieleven_core::system::why(&e.into())))
    }

    fn load_profile(&self) -> Option<Result<Vec<String>, String>> {
        Some(profile::load(&this_pc::pick_profile()?).map_err(|e| e.message))
    }

    fn open_folder(&self) {
        self.own.iter().for_each(|folder| this_pc::open_folder(folder));
    }

    fn pulse(&self, stop: &AtomicBool, say: &dyn Fn(Pulse)) {
        const EACH: Duration = Duration::from_millis(1500);
        /// When the person is in another window, this one leaves the PC in peace.
        const FAR: Duration = Duration::from_secs(5);
        let mut meter = Meter::new();
        let mut wait = Duration::from_millis(250);
        loop {
            let start = Instant::now();
            while start.elapsed() < wait {
                if stop.load(Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            say(meter.read());
            let is_in_front = live::front() == Some(std::process::id());
            wait = if is_in_front { EACH } else { FAR };
        }
    }
}

/// The logo of an app is already a picture. Something larger than any logo is not one.
fn picture_of(path: &Path) -> Option<icon::Icon> {
    const LARGEST: u64 = 1 << 20;
    let small = std::fs::metadata(path).is_ok_and(|about| about.len() <= LARGEST);
    small.then(|| std::fs::read(path).ok()).flatten().map(Into::into)
}
