//! What only an administrator can do with OptiEleven itself: its task, its new versions, and taking it out.

use std::io::Write;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use optieleven_core::install::folders::{remove_ours, tidy};
use optieleven_core::install::removal::take_out;
use optieleven_core::install::update::{go_in, opens, prepare, source, waiting};
use optieleven_core::install::{Ended, Paths, installed_app, is_installed, running, task};
use optieleven_core::link::{Event, Request, new_pipe_name, send};
use optieleven_core::ours::Lock;
use optieleven_core::pipe::{person_at_the_desk, this_account};
use optieleven_core::real::RealSystem;
use optieleven_core::system::{Error, Result, System};
use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
use windows::core::{HSTRING, PCWSTR};

/// The words of the command line. The window never says a folder: there is only one.
pub const SWAP: &str = "--swap";
pub const WITH_WINDOW: &str = "--window";
pub const FIRST: &str = "--first";

/// Only one program at a time puts new versions in this copy.
const ONLY_ONE: &str = "update";

fn own_paths() -> Option<Paths> {
    Paths::of(std::env::current_exe().ok()?.parent()?)
}

fn system() -> RealSystem {
    RealSystem::new(Box::new(|_, _| {}))
}

/// The part of a window that is open. The rest of what it asks for waits its turn, but a download does not stop it.
pub struct Updates<W> {
    pub person: String,
    pub to: Arc<Mutex<W>>,
    /// The window wants to open again with the new version.
    pub restart: Arc<AtomicBool>,
    /// The window wants the new versions: who turned them off gets none, not even one that waited.
    pub wanted: Arc<AtomicBool>,
    /// What brings a new version. It goes on when the window closes: who opens it for a moment gets the updates too.
    pub bringing: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl<W> Clone for Updates<W> {
    fn clone(&self) -> Self {
        Self {
            person: self.person.clone(),
            to: self.to.clone(),
            restart: self.restart.clone(),
            wanted: self.wanted.clone(),
            bringing: self.bringing.clone(),
        }
    }
}

impl<W: Write + Send + 'static> Updates<W> {
    fn say(&self, event: &Event) {
        if let Ok(mut to) = self.to.lock() {
            let _ = send(&mut *to, event);
        }
    }

    fn is_same_account(&self) -> bool {
        this_account().is_ok_and(|me| me == self.person)
    }

    /// The window is open, so this version is good. Puts the task as it has to be, and takes away what is left of others.
    pub fn settle(&self) {
        let Some(paths) = own_paths().filter(|paths| is_installed(&paths.app)) else { return };
        let _ = task::sync(&mut system(), &paths.app, &self.person, self.is_same_account());
        if let Some(_only) = Lock::take(ONLY_ONE) {
            let _ = std::fs::remove_file(paths.trial());
            tidy(&paths);
        }
    }

    /// `false`: it is for another part of the program.
    pub fn answer(&self, request: &Request) -> bool {
        match request {
            Request::Update => {
                self.wanted.store(true, Relaxed);
                if let Ok(mut bringing) = self.bringing.lock()
                    && bringing.as_ref().is_none_or(JoinHandle::is_finished)
                {
                    let this = self.clone();
                    *bringing = Some(std::thread::spawn(move || this.say(&this.bring())));
                }
            }
            Request::Restart => {
                self.restart.store(true, Relaxed);
                self.say(&Event::Restarts);
            }
            Request::Ask { on } => self.ask(*on),
            _ => return false,
        }
        true
    }

    fn bring(&self) -> Event {
        let Some(paths) = own_paths().filter(|paths| is_installed(&paths.app)) else {
            return Event::NoNews;
        };
        // the one that tidies up when this program starts takes a moment
        let only = (0..20).find_map(|_| {
            let only = Lock::take(ONLY_ONE);
            if only.is_none() {
                std::thread::sleep(Duration::from_millis(250));
            }
            only
        });
        let Some(_only) = only else { return Event::NoNews };
        let mut say = |percent| self.say(&Event::Bringing { percent });
        match prepare(&source(), &paths, &opens, &mut say) {
            Ok(Some(version)) => Event::Waits { version: version.to_string() },
            Ok(None) => Event::NoNews,
            Err(e) => Event::NotBrought { why: e.message },
        }
    }

    fn ask(&self, on: bool) {
        let mut sys = system();
        let done = task::set_asks(&mut sys, &self.person, on).and_then(|()| {
            let app = installed_app()?;
            task::sync(&mut sys, &app, &self.person, self.is_same_account())
        });
        self.say(&Event::Asks { on: if done.is_ok() { on } else { !on } });
    }

    /// The window is closed: if a new version waits, a copy of this program puts it in.
    pub fn go_in(&self) {
        let bringing = self.bringing.lock().ok().and_then(|mut one| one.take());
        if let Some(bringing) = bringing {
            let _ = bringing.join();
        }
        let Some(paths) = own_paths().filter(|paths| is_installed(&paths.app)) else { return };
        if !self.wanted.load(Relaxed) || waiting(&paths).is_none() {
            return;
        }
        let folder = paths.home.join(format!("update-{}", new_pipe_name()));
        let program = folder.join("OptiEleven-Admin.exe");
        let copied = std::fs::create_dir(&folder)
            .and_then(|()| std::fs::copy(paths.app.join("OptiEleven-Admin.exe"), &program));
        if copied.is_ok() {
            let mut helper = Command::new(program);
            helper.arg(SWAP);
            if self.restart.load(Relaxed) {
                helper.arg(WITH_WINDOW);
            }
            let _ = helper.spawn();
        }
    }
}

/// The copy of this program that is outside the folder of the app.
pub fn swap(window: bool) -> bool {
    installed_app().ok().and_then(|app| Paths::of(&app)).is_some_and(|paths| go_in(&paths, window))
}

/// The updater of 2.9 has just put this version, and waits: if this ends and the mark is there, 2.9 comes back.
pub fn first(arguments: &str) -> bool {
    let Some(paths) = own_paths() else { return false };
    if !paths.trial().exists() {
        return true;
    }
    if !opens(&paths.app) || std::fs::remove_file(paths.trial()).is_err() {
        return false;
    }
    let _ = remove_ours(&paths.previous);
    if let Ok(person) = person_at_the_desk().or_else(|_| this_account()) {
        let same = this_account().is_ok_and(|me| me == person);
        let _ = task::sync(&mut system(), &paths.app, &person, same);
    }
    let _ = running::open_as_person(&paths.app.join("OptiEleven.exe"), arguments);
    true
}

/// Takes OptiEleven out of the PC. Who asked for it says how it went. The undo copies stay, because the changes of Windows stay too.
pub fn remove() -> Ended {
    let done = own_paths()
        .filter(|paths| is_installed(&paths.app))
        .ok_or_else(|| Error::new("Esta copia de OptiEleven no está instalada."))
        .and_then(|paths| remove_all(&paths));
    Ended::of(&done)
}

fn remove_all(paths: &Paths) -> Result<()> {
    let outside = optieleven_core::games::library::windows_folder().join("Temp");
    let own = HSTRING::from(take_out(paths, &outside)?.as_path());
    // Windows deletes it when it starts again
    // SAFETY: the text lives through the call.
    let _ = unsafe { MoveFileExW(&own, PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    tidy(paths);
    let _ = std::fs::remove_dir(&paths.home);
    let mut sys = system();
    for (task, _) in sys.tasks_with_programs() {
        if task.starts_with(r"\OptiEleven\") {
            sys.delete_task(&task)?;
        }
    }
    for name in task::choices() {
        sys.delete_reg(task::CHOICE, &name)?;
    }
    Ok(())
}
