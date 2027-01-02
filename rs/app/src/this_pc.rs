//! The real PC: the window reads it by itself, and the administrator program makes the changes.

use std::ffi::OsString;
use std::fs::File;
use std::io::BufReader;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use optieleven_core::catalog::{Tweak, built_in};
use optieleven_core::check::ai::{Left, Model, Trouble as AiTrouble};
use optieleven_core::check::facts::{Facts, Maker, Shape};
use optieleven_core::check::fixes;
use optieleven_core::check::read;
use optieleven_core::check::rules::{Part, Place as Settings11};
use optieleven_core::engine::Engine;
use optieleven_core::files::answer::Defender;
use optieleven_core::files::read::{ReadError, Seen, fingerprint, origin, scan};
use optieleven_core::files::signature::signature;
use optieleven_core::files::virustotal::{Known, Trouble, reply};
use optieleven_core::folders::Folders;
use optieleven_core::history::{Entry, History};
use optieleven_core::install::folders::{in_use, is_accepted, remove_ours};
use optieleven_core::install::release::SETUP;
use optieleven_core::install::running::{is_administrator, open_as_administrator};
use optieleven_core::install::{
    self, Checks, Ended, Paths, Version, installed_app, is_installed, place, removal, task, update,
    user_copy,
};
use optieleven_core::link::{Request, new_pipe_name, receive, send};
use optieleven_core::ours;
use optieleven_core::pipe::{Connection, Listener, Writer, this_account};
use optieleven_core::real::RealSystem;
use optieleven_core::special::special;
use optieleven_core::store::Store;
use optieleven_core::system::Error;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GlobalFree, HANDLE};
use windows::Win32::Globalization::{DATE_LONGDATE, GetDateFormatEx};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, IPersistFile, STGM_READ,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FileOpenDialog, FileSaveDialog,
    IFileOpenDialog, IFileSaveDialog, IShellLinkW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW, SHOpenFolderAndSelectItems, SHParseDisplayName, SIGDN_FILESYSPATH,
    ShellExecuteExW, ShellExecuteW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SW_HIDE, SW_SHOWNORMAL};
use windows::core::{HSTRING, Interface, PCWSTR, w};

use crate::check::Brain;
use crate::doctor::Doctor;
use crate::files::Signed;
use crate::games::START;
use crate::guard::Tools;
use crate::key::{self, Key, Whose};
use crate::net;
use crate::shelf::{self, Asker, Shelf};
use crate::spots::Spot;
use crate::state::{Gone, Message, Page, Settings};
use crate::updates::Around;
use crate::worker::{Place, Say};

pub struct ThisPc {
    /// `None`: Windows does not say where they are, so there is nothing to read or write.
    folders: Option<Folders>,
    sys: RealSystem,
    catalog: Vec<Tweak>,
    admin: Option<Writer>,
    /// The preferences, as this window knows them.
    settings: Settings,
}

impl ThisPc {
    /// In the thread that will use it.
    pub fn open() -> Self {
        // SAFETY: no pointers. The question of Windows for administrator needs it.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            folders: Folders::of_this_pc().ok(),
            sys: RealSystem::new(Box::new(|_, _| {})),
            catalog: built_in().tweaks,
            admin: None,
            settings: settings(),
        }
    }
}

/// The program of the icon next to the clock.
pub const TRAY: &str = "OptiEleven-Tray.exe";

/// A program of OptiEleven, that is always in the folder of this one.
pub fn beside(name: &str) -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name(name))
}

fn open_beside(name: &str, arguments: &[&str]) {
    let folder = optieleven_core::real::system_folder().ok();
    if let Some((program, folder)) = beside(name).filter(|program| program.is_file()).zip(folder) {
        // not in our folder: an update could not change its name
        let _ = std::process::Command::new(program).args(arguments).current_dir(folder).spawn();
    }
}

/// If it is open already, the new one leaves at once.
pub fn open_icon() {
    open_beside(TRAY, &[]);
}

/// If it is open already, it comes to the front.
pub fn open_window(small: bool) {
    ours::let_others_show();
    open_beside("OptiEleven.exe", if small { &["--small"] } else { &[] });
}

/// The whole one, there. One that is open already hears it from the new one, which leaves at once.
pub fn open_at(spot: Spot) {
    ours::let_others_show();
    open_beside("OptiEleven.exe", &["--page", spot.word()]);
}

/// The preferences, also the ones of older versions.
pub fn settings() -> Settings {
    match Folders::of_this_pc() {
        Ok(folders) => Settings::load(&folders.user, &[folders.data]),
        Err(_) => Settings::default(),
    }
}

/// The games of this PC. In the thread that will use it.
pub fn shelf() -> Shelf {
    // SAFETY: no pointers. The window that asks for a file needs it.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let folders = Folders::of_this_pc().ok();
    let secure = folders.as_ref().map(|folders| folders.secure.clone());
    shelf::this_pc(folders.map(|folders| folders.user), secure)
}

/// The store of Steam.
pub fn asker() -> Asker {
    // Steam lets about 200 in five minutes
    const PACE: Duration = Duration::from_millis(1600);
    let folder = Folders::of_this_pc().ok().map(|folders| folders.user.join("games"));
    Asker::new(Box::new(net::get), folder, PACE)
}

pub fn pick_profile() -> Option<PathBuf> {
    // SAFETY: no pointers. The window that asks for a file needs it.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    pick(&[COMDLG_FILTERSPEC { pszName: w!("*.json"), pszSpec: w!("*.json") }])
}

/// Where to save a file. Windows asks before it takes the place of another.
pub fn pick_new(name: &str, kind: &str) -> Option<PathBuf> {
    let all = HSTRING::from(format!("*.{kind}"));
    let kinds =
        [COMDLG_FILTERSPEC { pszName: PCWSTR(all.as_ptr()), pszSpec: PCWSTR(all.as_ptr()) }];
    // SAFETY: the texts live through the calls, and the path is freed once.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let window: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        window.SetFileTypes(&kinds).ok()?;
        window.SetDefaultExtension(&HSTRING::from(kind)).ok()?;
        window.SetFileName(&HSTRING::from(name)).ok()?;
        let options = window.GetOptions().ok()?;
        window.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT).ok()?;
        window.Show(Some(GetForegroundWindow())).ok()?;
        let path = window.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast_const().cast()));
        text.map(PathBuf::from)
    }
}

pub fn open_folder(folder: &Path) {
    // before the first change of a preference it may not be there
    if std::fs::create_dir_all(folder).is_ok() {
        // SAFETY: the texts live through the call.
        unsafe {
            let folder = HSTRING::from(folder);
            ShellExecuteW(None, w!("explore"), &folder, None, None, SW_SHOWNORMAL);
        }
    }
}

/// The window of Windows that asks for a file. `None`: the person closed it.
pub fn pick_program() -> Option<PathBuf> {
    pick(&[COMDLG_FILTERSPEC { pszName: w!("*.exe"), pszSpec: w!("*.exe") }])
}

/// No kinds: any file.
fn pick(kinds: &[COMDLG_FILTERSPEC]) -> Option<PathBuf> {
    // SAFETY: the texts live through the calls, and the path is freed once.
    unsafe {
        let window: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        if !kinds.is_empty() {
            window.SetFileTypes(kinds).ok()?;
        }
        let options = window.GetOptions().ok()?;
        window.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).ok()?;
        window.Show(Some(GetForegroundWindow())).ok()?;
        let path = window.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast_const().cast()));
        text.map(PathBuf::from)
    }
}

/// Only a page of the web: this also opens programs.
pub fn browse(url: &str) {
    let is_game = url.strip_prefix(START).is_some_and(|id| id.parse::<u32>().is_ok());
    if url.starts_with("https://") || is_game {
        // SAFETY: the texts live through the call.
        unsafe {
            ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
        }
    }
}

/// The folder of the file, with the file marked. It does not open the file.
pub(crate) fn show(path: &Path) {
    // SAFETY: the text lives through the call, and the list is freed once.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut item = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(path), None, &mut item, 0, None).is_ok() {
            let _ = SHOpenFolderAndSelectItems(item, None, 0);
            CoTaskMemFree(Some(item.cast_const().cast()));
        }
    }
}

/// The program that a shortcut opens. One with orders inside is not followed: `cmd.exe` is a good file, and what the
/// shortcut asks it to do may not be. The caller has started COM.
pub fn target(path: &Path) -> Option<PathBuf> {
    const LONGEST: usize = 32 * 1024;
    if !path.extension()?.eq_ignore_ascii_case("lnk") || origin(path).is_some() {
        return None;
    }
    let mut text = vec![0; LONGEST];
    let long = |text: &[u16]| text.iter().position(|c| *c == 0).unwrap_or(text.len());
    // SAFETY: the texts live through their calls, and Windows knows the size of the one that it writes.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path), STGM_READ).ok()?;
        link.GetArguments(&mut text).ok()?;
        if long(&text) > 0 {
            return None;
        }
        link.GetPath(&mut text, std::ptr::null_mut(), 0).ok()?;
    }
    let found = PathBuf::from(OsString::from_wide(&text[..long(&text)]));
    found.is_file().then_some(found)
}

/// What looks at a file of this PC.
pub struct RealTools {
    /// Where the key is kept.
    folder: Option<PathBuf>,
}

impl RealTools {
    /// In the thread that will use it.
    pub fn open() -> Self {
        // SAFETY: no pointers. The window that asks for a file needs it.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self { folder: Folders::of_this_pc().ok().map(|folders| folders.user) }
    }
}

impl Tools for RealTools {
    fn choose(&self) -> Option<PathBuf> {
        pick(&[])
    }

    fn target(&self, path: &Path) -> Option<PathBuf> {
        target(path)
    }

    fn read(&self, path: &Path, stop: &dyn Fn() -> bool) -> Result<Seen, ReadError> {
        fingerprint(path, stop)
    }

    fn signed(&self, path: &Path) -> Signed {
        Signed { signature: signature(path), origin: origin(path) }
    }

    fn scan(&self, path: &Path, stop: &dyn Fn() -> bool) -> Defender {
        scan(path, stop)
    }

    fn ask(&self, sha256: &str, key: &Key) -> Result<Option<Known>, Trouble> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        let (status, text) = net::virustotal(sha256, key)?;
        reply(status, &text, now)
    }

    fn show(&self, path: &Path) {
        show(path);
    }

    fn browse(&self, url: &str) {
        browse(url);
    }

    fn load_key(&self) -> Option<Key> {
        key::load(self.folder.as_deref()?, Whose::VirusTotal)
    }

    fn save_key(&self, key: Option<&Key>) -> std::io::Result<()> {
        let folder = self.folder.as_deref().ok_or(std::io::ErrorKind::NotFound)?;
        match key {
            Some(key) => key::save(folder, key),
            None => key::forget(folder, Whose::VirusTotal),
        }
    }
}

/// What checks this PC.
pub struct RealDoctor {
    folder: Option<PathBuf>,
}

impl RealDoctor {
    /// In the thread that will use it.
    pub fn open() -> Self {
        // SAFETY: no pointers. Opening a page of Windows needs it.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self { folder: Folders::of_this_pc().ok().map(|folders| folders.user) }
    }

    fn key(&self) -> Option<Key> {
        key::load(self.folder.as_deref()?, Whose::Claude)
    }
}

impl Doctor for RealDoctor {
    fn shape(&self) -> Option<Shape> {
        read::shape()
    }

    fn look(&self, looked: &dyn Fn(Part)) -> Facts {
        read::read(looked)
    }

    fn private(&self) -> Vec<String> {
        let folder = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let folder = folder.and_then(|f| Some(f.file_name()?.to_string_lossy().into_owned()));
        let names = ["USERNAME", "COMPUTERNAME", "USERDOMAIN"];
        names.into_iter().filter_map(|name| std::env::var(name).ok()).chain(folder).collect()
    }

    fn brain(&self) -> Brain {
        match net::SERVER {
            _ if self.key().is_some() => Brain::Own,
            Some(_) => Brain::Ours,
            None => Brain::None,
        }
    }

    fn ask(&self, text: &str, model: Model) -> Result<(String, Option<Left>), AiTrouble> {
        if let Some(key) = self.key() {
            return net::claude(&key, model, text).map(|said| (said, None));
        }
        let server = net::SERVER.ok_or(AiTrouble::Key)?;
        let installation = self.folder.as_deref().and_then(installation);
        let (said, left) = net::ours(server, &installation.ok_or(AiTrouble::Down)?, text)?;
        Ok((said, Some(left)))
    }

    fn open(&self, place: Settings11) {
        open_settings(place);
    }

    fn site(&self, maker: Maker) {
        browse(match maker {
            Maker::Nvidia => "https://www.nvidia.com/en-us/drivers/",
            Maker::Amd => "https://www.amd.com/en/support/download/drivers.html",
            Maker::Intel => "https://www.intel.com/content/www/us/en/support/detect.html",
        });
    }

    fn browse(&self, url: &str) {
        browse(url);
    }

    fn copy(&self, text: &str) -> bool {
        copy(text)
    }

    fn save_key(&self, key: Option<&Key>) -> std::io::Result<()> {
        let folder = self.folder.as_deref().ok_or(std::io::ErrorKind::NotFound)?;
        match key {
            Some(key) => key::save(folder, key),
            None => key::forget(folder, Whose::Claude),
        }
    }
}

/// A random number, made the first time, with which our server counts the questions of the week. It says nothing of the PC.
pub fn installation(folder: &Path) -> Option<String> {
    let file = folder.join("installation.txt");
    let is_one = |text: &str| text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit());
    if let Some(known) = std::fs::read_to_string(&file).ok().filter(|text| is_one(text)) {
        return Some(known);
    }
    let new = new_pipe_name().rsplit('-').next()?.to_string();
    std::fs::create_dir_all(folder).ok()?;
    std::fs::write(file, &new).ok()?;
    Some(new)
}

/// Only these pages of Windows.
fn open_settings(place: Settings11) {
    let page = match place {
        Settings11::Updates => w!("ms-settings:windowsupdate"),
        Settings11::Drivers => w!("ms-settings:windowsupdate-optionalupdates"),
        Settings11::Security => w!("windowsdefender:"),
        Settings11::Storage => w!("ms-settings:storagesense"),
        Settings11::Screen => w!("ms-settings:display-advanced"),
        Settings11::StartupApps => w!("ms-settings:startupapps"),
    };
    // SAFETY: the texts are constants.
    unsafe {
        ShellExecuteW(None, w!("open"), page, None, None, SW_SHOWNORMAL);
    }
}

impl Place for ThisPc {
    fn read(&mut self, ids: &[String], say: &Say) {
        // the first ones are on the screen while a slow one is read
        const PAUSE: Duration = Duration::from_millis(120);
        let copies = self.folders.as_ref().map(|folders| folders.secure.join("backup.json"));
        let copies = copies.unwrap_or_else(|| PathBuf::from(r"\\.\NUL\none"));
        let Ok(mut store) = Store::open(&copies) else { return };
        let engine = Engine {
            sys: &mut self.sys,
            store: &mut store,
            other_account: false,
            specials: special,
        };
        let mut states = Vec::new();
        let mut said = Instant::now();
        // the ones of the check are not in the catalogue
        let more = ids.iter().filter_map(|id| fixes::startup_of(id));
        let more: Vec<_> = more.filter_map(|(from, name)| fixes::startup(from, name)).collect();
        let known = self.catalog.iter().filter(|t| ids.contains(&t.id));
        let sys = &*engine.sys;
        for t in known.chain(&more) {
            // the Task Manager writes its own value to turn one off
            let on = match fixes::startup_of(&t.id) {
                Some((from, name)) => Some(!fixes::is_on(sys, from, name)),
                None => engine.check(t).ok().flatten(),
            };
            states.push((t.id.clone(), on));
            if said.elapsed() > PAUSE {
                say(Message::Read(std::mem::take(&mut states)));
                said = Instant::now();
            }
        }
        say(Message::Read(states));
    }

    fn history(&mut self) -> Vec<Entry> {
        let Some(folders) = &self.folders else { return Vec::new() };
        let file = |folder: &PathBuf| folder.join("history.jsonl");
        History::open(&file(&folders.data), &[file(&folders.user)]).all()
    }

    fn note(&mut self, entry: &Entry) {
        if let Some(folders) = &self.folders {
            History::open(&folders.user.join("history.jsonl"), &[]).add(entry);
        }
    }

    fn save(&mut self, settings: &Settings) {
        // a preference that cannot be kept is not worth a message: it counts until the window closes
        if let Some(folders) = &self.folders {
            let _ = settings.save_changes(&self.settings, &folders.user);
            self.settings = settings.clone();
            ours::tell_icon();
        }
    }

    fn send(&mut self, request: Request, say: &Say) {
        if let Some(admin) = &mut self.admin
            && send(admin, &request).is_ok()
        {
            return;
        }
        self.admin = None;
        // there is nothing to stop, and it is not worth a question of Windows
        if request == Request::Stop {
            return;
        }
        let (from, mut to) = match launch(&request) {
            Ok(connection) => connection.split(),
            Err(gone) => return say(Message::AdminGone(gone)),
        };
        let heard = say.clone();
        std::thread::spawn(move || {
            let mut from = BufReader::new(from);
            while let Ok(Some(event)) = receive(&mut from) {
                heard(Message::Admin(event));
            }
            heard(Message::AdminGone(Gone::Lost));
        });
        // if it cannot be sent, the other thread says that it is lost
        let _ = send(&mut to, &request);
        self.admin = Some(to);
    }
}

/// The task of Windows starts it without a question. If there is none, Windows asks the person. It connects to a pipe that this
/// window makes.
pub(crate) fn launch(request: &Request) -> Result<Connection, Gone> {
    /// From when Windows says yes until it connects.
    const LIMIT: Duration = Duration::from_secs(30);
    let name = new_pipe_name();
    let program = std::env::current_exe().map_err(|_| Gone::NotFound)?;
    let program = program.with_file_name("OptiEleven-Admin.exe");
    let listener = Listener::new(&name).map_err(|_| Gone::NotFound)?;
    let folder = program.parent().unwrap_or(&program);
    if this_account().is_ok_and(|person| task::run(folder, &person, &name)) {
        /// It has nothing to ask, so it takes less than a second.
        const SOON: Duration = Duration::from_secs(8);
        match listener.wait(SOON) {
            Ok(connection) => return Ok(connection),
            // the person did not ask for this one: Windows does not ask for it either
            Err(_) if matches!(request, Request::Update | Request::Live) => return Err(Gone::Lost),
            Err(_) => {}
        }
    }
    // the meter opens with Windows: a question then would come from nowhere
    if *request == Request::Live {
        return Err(Gone::Refused);
    }
    // the one of before could still come late: this is another name
    let name = new_pipe_name();
    let listener = Listener::new(&name).map_err(|_| Gone::NotFound)?;
    let (file, parameters) = (HSTRING::from(program.as_path()), HSTRING::from(name));
    let mut what = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        // SAFETY: no pointers.
        hwnd: unsafe { GetForegroundWindow() },
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: the texts live until the call ends, and the handle is closed once.
    unsafe {
        ShellExecuteExW(&mut what).map_err(|e| {
            if e.code() == ERROR_CANCELLED.to_hresult() { Gone::Refused } else { Gone::NotFound }
        })?;
        let _ = CloseHandle(what.hProcess);
    }
    listener.wait(LIMIT).map_err(|_| Gone::Lost)
}

/// `2026-12-28` as it is written in that language, or as it is if it is not a date.
pub fn long_date(date: &str, language: &str) -> String {
    // the calendar of the bare "ar" is another one
    let place = if language == "ar" { "ar-MA" } else { language };
    let mut parts = date.split('-').map(|part| part.parse::<u16>().ok());
    let (Some(Some(year)), Some(Some(month)), Some(Some(day))) =
        (parts.next(), parts.next(), parts.next())
    else {
        return date.into();
    };
    let day = SYSTEMTIME { wYear: year, wMonth: month, wDay: day, ..Default::default() };
    let mut text = [0; 128];
    // SAFETY: the texts and the date live until the call ends.
    let long = unsafe {
        GetDateFormatEx(
            &HSTRING::from(place),
            DATE_LONGDATE,
            Some(&day),
            PCWSTR::null(),
            Some(&mut text),
            PCWSTR::null(),
        )
    };
    match usize::try_from(long) {
        Ok(long) if long > 1 => String::from_utf16_lossy(&text[..long - 1]),
        _ => date.into(),
    }
}

/// Puts a text where the person can paste it from.
pub fn copy(text: &str) -> bool {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: the memory has the size of the text, and it belongs to Windows only when `SetClipboardData` takes it.
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let put = || -> windows::core::Result<()> {
            EmptyClipboard()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2)?;
            let place = GlobalLock(memory).cast::<u16>();
            if place.is_null() {
                let _ = GlobalFree(Some(memory));
                return Err(windows::core::Error::from_thread());
            }
            place.copy_from_nonoverlapping(text.as_ptr(), text.len());
            let _ = GlobalUnlock(memory);
            SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memory.0))).map(drop).inspect_err(
                |_| {
                    let _ = GlobalFree(Some(memory));
                },
            )
        };
        let done = put().is_ok();
        let _ = CloseClipboard();
        done
    }
}

/// The page of Windows with what failed each day.
pub fn reliability() {
    if let Ok(folder) = optieleven_core::real::system_folder() {
        let _ = std::process::Command::new(folder.join("perfmon.exe")).arg("/rel").spawn();
    }
}

/// The folders of this copy, with what waits beside it.
fn own_paths() -> Option<Paths> {
    Paths::of(std::env::current_exe().ok()?.parent()?)
}

/// `own`: the folder of OptiEleven in the profile of the person.
pub fn around(own: Option<&Path>) -> Around {
    let Some(paths) = own_paths() else { return Around::default() };
    let version = Version::at(&paths.app).map(|version| version.to_string());
    let checks = own.map(Checks::load).unwrap_or_default();
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let person = this_account().unwrap_or_default();
    Around {
        // one that is not of a release has no file that says it
        version: version.clone().unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()),
        installed: is_installed(&paths.app),
        silent: task::is_ready(&sys, &paths.app, &person),
        asks: task::asks(&sys, &person),
        windows_asks: task::windows_always_asks(&sys),
        enabled: checks.enabled,
        due: version.is_some() && checks.is_due(install::now()),
        waiting: update::waiting(&paths).map(|version| version.to_string()),
    }
}

/// The newest version, if it is newer than this one. It is written down when it looked.
pub fn newest(own: Option<&Path>) -> Result<Option<String>, String> {
    let paths = own_paths().ok_or("Falta un archivo de OptiEleven.")?;
    let found = update::newer(&update::source(), &paths);
    if let Some(own) = own {
        let mut checks = Checks::load(own);
        if found.is_ok() {
            checks.done(install::now())
        } else {
            checks.failed(install::now())
        }
        let _ = checks.save(own);
    }
    found.map(|release| release.map(|one| one.version.to_string())).map_err(|e| e.message)
}

/// The installer of the newest version, for a copy that is not in Program Files.
pub fn installer(own: Option<&Path>, say: &dyn Fn(u8)) -> Result<(), String> {
    let missing = || "Falta un archivo de OptiEleven.".to_string();
    let (own, paths) = own.zip(own_paths()).ok_or_else(missing)?;
    let source = update::source();
    let bring = || {
        let Some(release) = update::newer(&source, &paths)? else { return Ok(None) };
        let failed = |e: std::io::Error| Error::new(e.to_string());
        std::fs::create_dir_all(own).map_err(failed)?;
        let program = own.join(SETUP);
        let mut file = File::create(&program).map_err(failed)?;
        update::download(&source, &release.sums, &release.setup, &mut file, &mut |p| say(p))?;
        drop(file);
        let mine = signature(&paths.app.join("OptiEleven.exe"));
        if !is_accepted(Some(&mine), &[signature(&program)]) {
            let _ = std::fs::remove_file(&program);
            return Err(Error::new(
                "La versión nueva de OptiEleven no está firmada por quien firmó esta.",
            ));
        }
        std::process::Command::new(&program).current_dir(own).spawn().map_err(failed)?;
        Ok(Some(()))
    };
    bring().map(drop).map_err(|e: Error| e.message)
}

/// The updater of 2.9 put this version and opened it with administrator rights: the administrator program tries it, and
/// opens the window of the person. If it does not end well, that updater puts 2.9 back.
pub fn first_time(page: Option<Page>) -> Option<ExitCode> {
    let paths = own_paths().filter(|paths| paths.trial().exists())?;
    if !is_administrator() {
        // a copy in a folder of the person: the updater of 2.9 looks at this program
        if !update::opens(&paths.app) {
            return Some(ExitCode::FAILURE);
        }
        if std::fs::remove_file(paths.trial()).is_ok() {
            let _ = remove_ours(&paths.previous);
        }
        return None;
    }
    let mut admin = std::process::Command::new(paths.app.join("OptiEleven-Admin.exe"));
    admin.arg("--first");
    if let Some(page) = page {
        admin.args(["--page", page.word()]);
    }
    let done = admin.status().is_ok_and(|ended| ended.success());
    Some(if done { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The same button as the shortcut that the person fixed there.
pub fn name_in_the_taskbar() {
    // SAFETY: the text lives through the call.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(place::ID)) };
}

/// Behind: the shortcuts and the entry of Settings > Apps, of this account.
pub fn settle() {
    std::thread::spawn(|| own_paths().map(|paths| place::refresh(&paths.app)));
}

/// There is a copy in Program Files.
pub fn is_there_a_copy() -> bool {
    installed_app().is_ok_and(|app| app.join("OptiEleven.exe").is_file())
}

/// The installer itself does it: this window only shows how it goes.
pub fn install(setup: &Path, for_me: bool) -> Ended {
    /// Of a slow disk with an update of Windows going on.
    const LONGEST: Duration = Duration::from_mins(15);
    let ended = if for_me {
        let ended = std::process::Command::new(setup).arg("--for-me").status();
        Ended::from(ended.ok().and_then(|ended| ended.code()).map(|code| code as u32))
    } else {
        match open_as_administrator(setup, "--elevated") {
            Ok(started) => Ended::from(started.wait(LONGEST)),
            Err(true) => Ended::Refused,
            Err(false) => Ended::Failed,
        }
    };
    if ended == Ended::Done {
        let _ = newest_copy().map(|app| place::refresh(&app));
    }
    ended
}

fn newest_copy() -> Option<PathBuf> {
    let copies = [installed_app(), user_copy()].into_iter().flatten();
    copies.into_iter().find(|app| app.join("OptiEleven.exe").is_file())
}

pub fn open_installed() {
    if let (Some(app), Ok(folder)) = (newest_copy(), optieleven_core::real::system_folder()) {
        ours::let_others_show();
        let mut window = std::process::Command::new(app.join("OptiEleven.exe"));
        let _ = window.current_dir(folder).spawn();
    }
}

/// A copy outside of the folder takes OptiEleven out.
pub fn step_out(quiet: bool) -> Ended {
    let app = own_paths().map(|paths| paths.app);
    Ended::of(&app.ok_or_else(in_use).and_then(|app| removal::step_out(&app, quiet)))
}
