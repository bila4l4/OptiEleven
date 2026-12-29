//! The windows that programs open by themselves: which ones they are, and which ones the person does not want.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::OpenProcessToken;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GW_OWNER, GWL_STYLE, GetAncestor, GetClassNameW, GetWindow, GetWindowLongW,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    WM_CLOSE, WS_MAXIMIZEBOX, WS_THICKFRAME,
};

use crate::processes::Handle;

/// A window that has just appeared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub program: PathBuf,
    pub title: String,
    pub class: String,
    pub size: (i32, i32),
    /// Of the screen where it is.
    pub screen: (i32, i32),
    /// It can be made larger, like the main window of a program.
    pub grows: bool,
    /// It belongs to another window that is on the screen.
    pub has_owner: bool,
    /// The person was using that program, or has just opened something.
    pub in_use: bool,
}

/// What makes a window the same as one of another day.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Key {
    /// The file of the program, in lower case and without its folder: an update can change the folder.
    pub program: String,
    pub class: String,
    pub title: String,
}

impl Shown {
    pub fn key(&self) -> Key {
        Key {
            program: file_name(&self.program),
            class: shape(&self.class),
            title: shape(&self.title),
        }
    }

    /// `windows`: the folder of Windows. `ours`: the one of this program.
    pub fn is_popup(&self, windows: &Path, ours: &Path) -> bool {
        const LEAST: (i32, i32) = (140, 60);
        let (width, height) = self.size;
        let area = |(width, height): (i32, i32)| i64::from(width) * i64::from(height);
        let is_small = area(self.size) * 5 <= area(self.screen) * 2;
        let is_menu = matches!(self.class.as_str(), "#32768" | "tooltips_class32" | "SysShadow");
        is_small
            && width >= LEAST.0
            && height >= LEAST.1
            && !self.grows
            && !self.has_owner
            && !self.in_use
            && !is_menu
            && !is_inside(&self.program, windows)
            && !is_inside(&self.program, ours)
    }
}

fn file_name(program: &Path) -> String {
    program.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
}

pub(super) fn is_inside(file: &Path, folder: &Path) -> bool {
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    lower(file).starts_with(lower(folder))
}

/// Without what changes from one time to another: numbers, and the long names that some programs make up each time.
fn shape(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_inclusive(|letter: char| !letter.is_alphanumeric()) {
        let bare = word.trim_end_matches(|letter: char| !letter.is_alphanumeric());
        let is_made_up = bare.len() >= 4
            && bare.chars().all(|letter| letter.is_ascii_hexdigit())
            && bare.chars().any(|letter| letter.is_ascii_digit());
        if is_made_up {
            out.push('#');
        } else {
            for letter in bare.chars() {
                if !letter.is_numeric() {
                    out.push(letter);
                } else if !out.ends_with('#') {
                    out.push('#');
                }
            }
        }
        out.push_str(&word[bare.len()..]);
    }
    out.trim().to_string()
}

/// One that opened by itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    pub key: Key,
    /// The one of the program, for the person.
    pub name: String,
    pub title: String,
    /// `2026-12-29 18:05`.
    pub last: String,
    pub times: u32,
    /// How many times it was closed for the person.
    pub closed: u32,
    /// It did not close when it was asked.
    pub stays: bool,
}

/// What the icon writes, and the page shows. The newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    pub seen: Vec<Seen>,
}

const NOTES: &str = "popups-seen.json";

impl Notes {
    const MOST: usize = 30;

    pub fn load(folder: &Path) -> Self {
        super::load(folder, NOTES)
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        super::save(folder, NOTES, self)
    }

    pub fn forget(folder: &Path) {
        super::forget(folder, NOTES);
    }

    /// `name`: the one of the program. The blocked ones are never lost for being old.
    pub fn note(&mut self, shown: &Shown, name: &str, now: &str, blocked: &Blocked) {
        let key = shown.key();
        let place = self.seen.iter().position(|one| one.key == key);
        let mut one = place.map(|place| self.seen.remove(place)).unwrap_or_default();
        one.key = key;
        one.name = name.to_string();
        one.title.clone_from(&shown.title);
        one.last = now.to_string();
        one.times += 1;
        self.seen.insert(0, one);
        while self.seen.len() > Self::MOST {
            let old = self.seen.iter().rposition(|one| !blocked.has(&one.key));
            self.seen.remove(old.unwrap_or(self.seen.len() - 1));
        }
    }

    /// How it went when it was asked to close.
    pub fn closed(&mut self, key: &Key, went: bool) {
        if let Some(one) = self.seen.iter_mut().find(|one| one.key == *key) {
            one.closed += u32::from(went);
            one.stays = !went;
        }
    }
}

/// What the person chose. The page writes it, and the icon reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blocked {
    pub keys: Vec<Key>,
}

const BLOCKED: &str = "popups.json";

impl Blocked {
    pub fn load(folder: &Path) -> Self {
        super::load(folder, BLOCKED)
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        super::save(folder, BLOCKED, self)
    }

    pub fn forget(folder: &Path) {
        super::forget(folder, BLOCKED);
    }

    pub fn has(&self, key: &Key) -> bool {
        self.keys.contains(key)
    }

    pub fn set(&mut self, key: &Key, on: bool) {
        self.keys.retain(|one| one != key);
        if on {
            self.keys.push(key.clone());
        }
    }
}

/// The windows that the person has been using: when one appears it is often in front already, and the one of before counts.
#[derive(Debug, Default)]
pub struct Fronts {
    now: Option<(isize, PathBuf)>,
    before: Option<(isize, PathBuf)>,
}

impl Fronts {
    pub fn came(&mut self, window: isize, program: PathBuf) {
        if self.now.as_ref().is_none_or(|(now, _)| *now != window) {
            self.before = self.now.replace((window, program));
        }
    }

    /// `idle`: seconds since the person pressed something.
    pub fn is_in_use(&self, window: isize, program: &Path, idle: u64) -> bool {
        const JUST: u64 = 3;
        // where programs are opened from
        const SHELL: [&str; 4] = [
            "explorer.exe",
            "startmenuexperiencehost.exe",
            "searchhost.exe",
            "shellexperiencehost.exe",
        ];
        let is_it = |front: &&(isize, PathBuf)| front.0 != window;
        let front = self.now.as_ref().filter(is_it).or(self.before.as_ref().filter(is_it));
        let Some((_, front)) = front else { return false };
        let front = file_name(front);
        front == file_name(program) || (idle < JUST && SHELL.contains(&front.as_str()))
    }
}

/// The program of a window. `None`: it has administrator rights, is protected or is not there any more.
pub fn program_of(window: HWND) -> Option<PathBuf> {
    let mut id = 0;
    // SAFETY: the places live through the calls, and the token is closed when it goes.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = Handle::to_look(id).filter(|_| id != 0)?;
        let mut token = Default::default();
        OpenProcessToken(process.0, TOKEN_QUERY, &mut token).ok()?;
        let token = Handle(token);
        let mut rights = TOKEN_ELEVATION::default();
        let mut size = size_of::<TOKEN_ELEVATION>() as u32;
        let place = std::ptr::from_mut(&mut rights).cast();
        GetTokenInformation(token.0, TokenElevation, Some(place), size, &mut size).ok()?;
        if rights.TokenIsElevated != 0 {
            return None;
        }
        process.path()
    }
}

/// `None`: it is not a whole window, or it is not on the screen any more.
pub fn look(window: HWND, fronts: &Fronts, idle: u64) -> Option<Shown> {
    // SAFETY: the places live through the calls, and a window that is gone only gives errors.
    unsafe {
        if GetAncestor(window, GA_ROOT) != window || !IsWindowVisible(window).as_bool() {
            return None;
        }
        let program = program_of(window)?;
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        let owner = GetWindow(window, GW_OWNER).ok().filter(|owner| !owner.is_invalid());
        let mut place = RECT::default();
        GetWindowRect(window, &mut place).ok()?;
        let mut screen =
            MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut screen).ok().ok()?;
        let size = |place: RECT| (place.right - place.left, place.bottom - place.top);
        let mut text = [0_u16; 256];
        let length = GetWindowTextW(window, &mut text).max(0) as usize;
        let title = String::from_utf16_lossy(&text[..length]).trim().to_string();
        let length = GetClassNameW(window, &mut text).max(0) as usize;
        let class = String::from_utf16_lossy(&text[..length]);
        Some(Shown {
            in_use: fronts.is_in_use(window.0 as isize, &program, idle),
            program,
            title,
            class,
            size: size(place),
            screen: size(screen.rcMonitor),
            grows: style & (WS_THICKFRAME.0 | WS_MAXIMIZEBOX.0) != 0,
            has_owner: owner.is_some_and(|owner| IsWindowVisible(owner).as_bool()),
        })
    }
}

/// Like its own X. Nothing is forced.
pub fn close(window: HWND) {
    // SAFETY: no pointers.
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

pub fn is_on_screen(window: HWND) -> bool {
    // SAFETY: no pointers.
    unsafe { IsWindowVisible(window) }.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advert() -> Shown {
        Shown {
            program: r"C:\Program Files\Vendor\Offers.exe".into(),
            title: "3 offers for you".into(),
            class: "HwndWrapper[Offers.exe;;5f1c2a77-90ab-4cde-8f01-23456789abcd]".into(),
            size: (420, 260),
            screen: (1920, 1080),
            grows: false,
            has_owner: false,
            in_use: false,
        }
    }

    fn is_popup(shown: &Shown) -> bool {
        shown.is_popup(Path::new(r"C:\Windows"), Path::new(r"C:\Program Files\OptiEleven"))
    }

    #[test]
    fn a_small_window_that_came_alone_is_one() {
        assert!(is_popup(&advert()));
    }

    #[test]
    fn what_the_person_uses_is_never_one() {
        for shown in [
            Shown { in_use: true, ..advert() },
            Shown { grows: true, ..advert() },
            Shown { has_owner: true, ..advert() },
            Shown { size: (1500, 900), ..advert() },
            Shown { size: (90, 24), ..advert() },
            Shown { class: "#32768".into(), ..advert() },
        ] {
            assert!(!is_popup(&shown), "{shown:?}");
        }
    }

    #[test]
    fn the_ones_of_windows_and_ours_are_never_one() {
        for program in [r"c:\WINDOWS\System32\rundll32.exe", r"C:\Program Files\optieleven\x.exe"] {
            assert!(!is_popup(&Shown { program: program.into(), ..advert() }), "{program}");
        }
        // only looks like it
        let program = r"C:\WindowsApps\x.exe".into();
        assert!(is_popup(&Shown { program, ..advert() }));
    }

    #[test]
    fn it_is_the_same_another_day() {
        let other = Shown {
            program: r"C:\Program Files\Vendor\2.0\offers.exe".into(),
            title: "12 offers for you".into(),
            class: "HwndWrapper[Offers.exe;;0a1b2c3d-1111-4eee-9f9f-abcdefabcde1]".into(),
            ..advert()
        };
        assert_eq!(advert().key(), other.key());
        let news = Shown { title: "News".into(), ..advert() };
        assert_ne!(advert().key(), news.key());
    }

    #[test]
    fn words_stay_in_the_shape() {
        assert_eq!(shape("Added face 2026"), "Added face #");
        assert_eq!(shape("Qt5152QWindowToolSaveBits"), "Qt#QWindowToolSaveBits");
        assert_eq!(shape("Únete ya: -50 %"), "Únete ya: -# %");
        assert_eq!(shape(""), "");
    }

    #[test]
    fn the_newest_goes_first_and_the_blocked_stay() {
        let (mut notes, mut blocked) = (Notes::default(), Blocked::default());
        let named = |title: String| Shown { title, ..advert() };
        // without digits, that would make them the same one
        let title = |n: usize| "x".repeat(n + 1);
        notes.note(&named(title(0)), "Vendor", "1", &blocked);
        blocked.set(&notes.seen[0].key.clone(), true);
        for n in 1..60 {
            notes.note(&named(title(n)), "Vendor", "2", &blocked);
        }
        assert_eq!(notes.seen.len(), Notes::MOST);
        assert_eq!(notes.seen[0].title, title(59));
        assert_eq!(notes.seen.last().unwrap().title, title(0));
        notes.note(&named(title(0)), "Vendor", "3", &blocked);
        assert_eq!((notes.seen[0].times, notes.seen[0].last.as_str()), (2, "3"));
        assert_eq!(notes.seen.len(), Notes::MOST);
    }

    #[test]
    fn one_that_does_not_close_is_said() {
        let mut notes = Notes::default();
        notes.note(&advert(), "Vendor", "1", &Blocked::default());
        let key = advert().key();
        notes.closed(&key, true);
        assert_eq!((notes.seen[0].closed, notes.seen[0].stays), (1, false));
        notes.closed(&key, false);
        assert_eq!((notes.seen[0].closed, notes.seen[0].stays), (1, true));
    }

    #[test]
    fn a_choice_is_there_once() {
        let folder = tempfile::tempdir().unwrap();
        let mut blocked = Blocked::default();
        blocked.set(&advert().key(), true);
        blocked.set(&advert().key(), true);
        blocked.save(folder.path()).unwrap();
        let mut blocked = Blocked::load(folder.path());
        assert_eq!(blocked.keys.len(), 1);
        assert!(blocked.has(&advert().key()));
        blocked.set(&advert().key(), false);
        assert!(blocked.keys.is_empty());
    }

    #[test]
    fn the_program_in_front_is_in_use() {
        let mut fronts = Fronts::default();
        let (game, offers) = (PathBuf::from("game.exe"), PathBuf::from(r"C:\a\offers.exe"));
        assert!(!fronts.is_in_use(7, &offers, 0));
        fronts.came(1, game.clone());
        assert!(!fronts.is_in_use(7, &offers, 0));
        assert!(fronts.is_in_use(7, &game, 100));
        // it put itself in front
        fronts.came(7, offers.clone());
        fronts.came(7, offers.clone());
        assert!(!fronts.is_in_use(7, &offers, 0));
        // and opens another one from there
        assert!(fronts.is_in_use(8, &offers, 0));
    }

    #[test]
    fn what_was_just_opened_from_windows_is_in_use() {
        let mut fronts = Fronts::default();
        fronts.came(1, r"C:\Windows\Explorer.EXE".into());
        assert!(fronts.is_in_use(7, Path::new("offers.exe"), 1));
        assert!(!fronts.is_in_use(7, Path::new("offers.exe"), 60));
    }
}
