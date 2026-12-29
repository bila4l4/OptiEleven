//! The app that opens each thing: the browser, the PDF files... Windows does not let any program change it, only look.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::{
    AL_EFFECTIVE, ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, AT_FILEEXTENSION, AT_URLPROTOCOL,
    ApplicationAssociationRegistration, AssocQueryStringW, IApplicationAssociationRegistration,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PWSTR, w};

use crate::real::{RealSystem, subkeys, values};
use crate::system::{System, as_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Browser,
    Mail,
    Pdf,
    Photos,
    Videos,
    Music,
}

/// How Windows calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked<'a> {
    Scheme(&'a str),
    Extension(&'a str),
}

impl Kind {
    pub const ALL: [Self; 6] =
        [Self::Browser, Self::Mail, Self::Pdf, Self::Photos, Self::Videos, Self::Music];

    /// In Spanish, like all the texts in the code.
    pub fn name(self) -> &'static str {
        match self {
            Self::Browser => "Navegador",
            Self::Mail => "Correo",
            Self::Pdf => "Archivos PDF",
            Self::Photos => "Fotos",
            Self::Videos => "Vídeos",
            Self::Music => "Música",
        }
    }

    fn asked(self) -> Asked<'static> {
        match self {
            Self::Browser => Asked::Scheme("https"),
            Self::Mail => Asked::Scheme("mailto"),
            Self::Pdf => Asked::Extension(".pdf"),
            Self::Photos => Asked::Extension(".jpg"),
            Self::Videos => Asked::Extension(".mp4"),
            Self::Music => Asked::Extension(".mp3"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    /// How Windows calls it, like `ChromeHTML`.
    pub id: String,
    /// `Google Chrome`.
    pub name: String,
}

pub type Apps = BTreeMap<Kind, App>;

/// The ones of now. What nobody opens is not there.
pub fn read() -> Apps {
    let of = |kind: Kind| {
        let id = opener(kind.asked())?;
        let name = name_of(kind.asked()).unwrap_or_else(|| id.clone());
        Some((kind, App { id, name }))
    };
    Kind::ALL.into_iter().filter_map(of).collect()
}

/// The name that the app that opens it has in the registry.
pub(super) fn opener(asked: Asked) -> Option<String> {
    let (what, kind) = match asked {
        Asked::Scheme(scheme) => (scheme, AT_URLPROTOCOL),
        Asked::Extension(extension) => (extension, AT_FILEEXTENSION),
    };
    // SAFETY: the text that comes back is copied and freed once.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let known: IApplicationAssociationRegistration =
            CoCreateInstance(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER)
                .ok()?;
        let id = known.QueryCurrentDefault(&HSTRING::from(what), kind, AL_EFFECTIVE).ok()?;
        let text = id.to_string().ok();
        CoTaskMemFree(Some(id.0.cast()));
        text.filter(|text| !text.is_empty())
    }
}

fn name_of(asked: Asked) -> Option<String> {
    let (Asked::Scheme(what) | Asked::Extension(what)) = asked;
    let mut text = [0_u16; 260];
    let mut size = text.len() as u32;
    // SAFETY: the call knows the size of the place.
    let done = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_FRIENDLYAPPNAME,
            &HSTRING::from(what),
            None,
            Some(PWSTR(text.as_mut_ptr())),
            &mut size,
        )
    };
    done.ok().ok()?;
    let end = text.iter().position(|unit| *unit == 0).unwrap_or(text.len());
    let text = String::from_utf16_lossy(&text[..end]).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// The ones that the person had, to see if one changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The last time that it was looked at.
    pub known: Apps,
    /// The one of before, of each that changed and nobody said that it is fine.
    pub before: Apps,
}

const FILE: &str = "defaults.json";

impl Kept {
    pub fn load(folder: &Path) -> Self {
        super::load(folder, FILE)
    }

    pub fn save(&self, folder: &Path) -> std::io::Result<()> {
        super::save(folder, FILE, self)
    }

    pub fn forget(folder: &Path) {
        super::forget(folder, FILE);
    }

    /// Says which ones have just changed. `is_there`: the app is still in the PC. One that was taken out had to change.
    pub fn look(&mut self, now: &Apps, is_there: &dyn Fn(&App) -> bool) -> Vec<Kind> {
        let mut changed = Vec::new();
        for (kind, app) in now {
            let Some(last) = self.known.insert(*kind, app.clone()) else { continue };
            if last.id == app.id {
                continue;
            }
            // the first one of all is the one that the person chose
            let first = self.before.remove(kind).unwrap_or(last);
            if first.id != app.id && is_there(&first) {
                self.before.insert(*kind, first);
                changed.push(*kind);
            }
        }
        changed
    }

    /// The person says that the one of now is fine.
    pub fn accept(&mut self, kind: Kind) {
        self.before.remove(&kind);
    }
}

/// Its name is still in the registry.
pub fn is_there(app: &App) -> bool {
    let id = &app.id;
    // it comes from a file that anybody can write
    if id.is_empty() || id.contains(['\\', '/']) {
        return false;
    }
    [r"HKCU:\Software\Classes", r"HKLM:\SOFTWARE\Classes"].iter().any(|root| {
        let key = format!(r"{root}\{id}");
        !subkeys(&key).is_empty() || !values(&key).is_empty()
    })
}

/// Opens the page of Windows where the person chooses that app again.
pub fn choose(kind: Kind, app: Option<&App>) {
    let page = app.and_then(|app| registered(kind, app)).unwrap_or_default();
    let page = HSTRING::from(format!("ms-settings:defaultapps{page}"));
    // SAFETY: the texts live through the call.
    unsafe {
        ShellExecuteW(None, w!("open"), &page, None, None, SW_SHOWNORMAL);
    }
}

/// The page of that app, as Windows writes it in an address. `None`: the general one is opened.
fn registered(kind: Kind, app: &App) -> Option<String> {
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let text = |path: &str, name: &str| {
        sys.reg(path, name)
            .ok()
            .filter(|state| state.exists)
            .and_then(|state| as_text(&state.value))
    };
    let (folder, what) = match kind.asked() {
        Asked::Scheme(what) => ("URLAssociations", what),
        Asked::Extension(what) => ("FileAssociations", what),
    };
    for (root, word) in [("HKCU:", "registeredAppUser"), ("HKLM:", "registeredAppMachine")] {
        let list = format!(r"{root}\Software\RegisteredApplications");
        for name in values(&list) {
            let Some(place) = text(&list, &name) else { continue };
            let theirs = text(&format!(r"{root}\{place}\{folder}"), what);
            if theirs.is_some_and(|id| id.eq_ignore_ascii_case(&app.id)) {
                return Some(format!("?{word}={}", escaped(&name)));
            }
        }
    }
    None
}

/// As an address wants it.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte.into());
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str) -> App {
        App { id: id.into(), name: id.to_uppercase() }
    }

    fn now(id: &str) -> Apps {
        [(Kind::Browser, app(id))].into()
    }

    const YES: &dyn Fn(&App) -> bool = &|_| true;

    #[test]
    fn the_first_look_says_nothing() {
        let mut kept = Kept::default();
        assert_eq!(kept.look(&now("chrome"), YES), []);
        assert_eq!(kept.look(&now("chrome"), YES), []);
        assert!(kept.before.is_empty());
    }

    #[test]
    fn a_change_is_said_once_and_the_first_one_stays() {
        let mut kept = Kept::default();
        kept.look(&now("chrome"), YES);
        assert_eq!(kept.look(&now("edge"), YES), [Kind::Browser]);
        assert_eq!(kept.look(&now("edge"), YES), []);
        assert_eq!(kept.look(&now("other"), YES), [Kind::Browser]);
        assert_eq!(kept.before[&Kind::Browser].id, "chrome");
    }

    #[test]
    fn who_puts_it_back_has_nothing_pending() {
        let mut kept = Kept::default();
        kept.look(&now("chrome"), YES);
        kept.look(&now("edge"), YES);
        assert_eq!(kept.look(&now("chrome"), YES), []);
        assert!(kept.before.is_empty());
    }

    #[test]
    fn one_that_is_not_in_the_pc_any_more_is_no_news() {
        let mut kept = Kept::default();
        kept.look(&now("chrome"), YES);
        assert_eq!(kept.look(&now("edge"), &|_| false), []);
        assert!(kept.before.is_empty());
    }

    #[test]
    fn what_windows_did_not_say_is_no_change() {
        let mut kept = Kept::default();
        kept.look(&now("chrome"), YES);
        assert_eq!(kept.look(&Apps::new(), YES), []);
        assert_eq!(kept.look(&now("edge"), YES), [Kind::Browser]);
        kept.accept(Kind::Browser);
        assert!(kept.before.is_empty());
        assert_eq!(kept.look(&now("edge"), YES), []);
    }

    #[test]
    fn it_is_kept_in_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let mut kept = Kept::default();
        kept.look(&now("chrome"), YES);
        kept.look(&now("edge"), YES);
        kept.save(folder.path()).unwrap();
        assert_eq!(Kept::load(folder.path()), kept);
        Kept::forget(folder.path());
        assert_eq!(Kept::load(folder.path()), Kept::default());
    }

    #[test]
    fn a_name_goes_whole_in_the_address() {
        assert_eq!(escaped("Google Chrome"), "Google%20Chrome");
        assert_eq!(escaped("a&b=ñ"), "a%26b%3D%C3%B1");
    }

    #[test]
    fn a_name_with_a_path_is_of_nobody() {
        assert!(!is_there(&App { id: r"CLSID\x".into(), name: String::new() }));
        assert!(!is_there(&App { id: String::new(), name: String::new() }));
        assert!(!is_there(&app("optieleven-nobody")));
    }

    /// Only reads this Windows. A runner has no apps of the person, but something always opens a web page.
    #[test]
    fn reads_the_ones_of_this_pc() {
        let all = read();
        let browser = all.get(&Kind::Browser).expect("a browser");
        assert!(!browser.name.is_empty());
        assert!(is_there(browser), "{browser:?}");
    }
}
