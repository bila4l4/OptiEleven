//! Tools that Windows already has, and that are hard to find. A fixed list: nothing from outside is opened.

use std::path::PathBuf;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR_COMMAND, AssocQueryStringW, FOLDERID_Screenshots, IShellItem,
    SHCreateItemFromParsingName, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

use crate::folders::known;
use crate::real::system_folder;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tool {
    Cut,
    /// The folder with the pictures of the screen.
    Pictures,
    Recorder,
    Translator,
    Store,
    Calculator,
    Tasks,
    Volume,
    NightLight,
    Notes,
    Magnifier,
    Captions,
    Keyboard,
    Info,
    Monitor,
    Devices,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opens {
    /// An address that Windows knows.
    Page(&'static str),
    /// An app of the Store, by its name for Windows.
    App(&'static str),
    Folder(&'static windows::core::GUID),
    /// A file of the folder of the system.
    File(&'static str),
}

impl Tool {
    pub const ALL: [Self; 16] = [
        Self::Cut,
        Self::Pictures,
        Self::Recorder,
        Self::Translator,
        Self::Store,
        Self::Calculator,
        Self::Tasks,
        Self::Volume,
        Self::NightLight,
        Self::Notes,
        Self::Magnifier,
        Self::Captions,
        Self::Keyboard,
        Self::Info,
        Self::Monitor,
        Self::Devices,
    ];

    fn opens(self) -> Opens {
        match self {
            Self::Cut => Opens::Page("ms-screenclip:"),
            Self::Pictures => Opens::Folder(&FOLDERID_Screenshots),
            Self::Recorder => Opens::App("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe!App"),
            // Windows 11 does not have one of its own any more. Nothing is sent: the person writes there
            Self::Translator => Opens::Page("https://www.bing.com/translator"),
            Self::Store => Opens::Page("ms-windows-store:"),
            Self::Calculator => Opens::Page("calculator:"),
            Self::Volume => Opens::Page("ms-settings:apps-volume"),
            Self::NightLight => Opens::Page("ms-settings:nightlight"),
            Self::Tasks => Opens::File("taskmgr.exe"),
            Self::Notes => Opens::File("notepad.exe"),
            Self::Magnifier => Opens::File("magnify.exe"),
            Self::Captions => Opens::File("livecaptions.exe"),
            Self::Keyboard => Opens::File("osk.exe"),
            Self::Info => Opens::File("msinfo32.exe"),
            Self::Monitor => Opens::File("resmon.exe"),
            Self::Devices => Opens::File("devmgmt.msc"),
        }
    }

    /// Some can be taken out of Windows, or are not in every version.
    pub fn is_there(self) -> bool {
        match self.opens() {
            Opens::Page(page) if page.starts_with("ms-settings:") => true,
            Opens::Page(page) => page.split(':').next().is_some_and(knows),
            Opens::App(name) => has_app(name),
            Opens::Folder(id) => known(id).is_ok_and(|folder| folder.is_dir()),
            Opens::File(name) => file(name).is_some(),
        }
    }

    /// Says if Windows opened it.
    pub fn open(self) -> bool {
        match self.opens() {
            Opens::Page(page) => open(page),
            Opens::App(name) => has_app(name) && open(&place_of(name)),
            Opens::Folder(id) => known(id).is_ok_and(|folder| open(&folder.to_string_lossy())),
            Opens::File(name) => file(name).is_some_and(|file| open(&file.to_string_lossy())),
        }
    }
}

fn file(name: &str) -> Option<PathBuf> {
    system_folder().ok().map(|folder| folder.join(name)).filter(|file| file.is_file())
}

fn place_of(app: &str) -> String {
    format!(r"shell:AppsFolder\{app}")
}

fn has_app(app: &str) -> bool {
    // SAFETY: no pointers. The folder of the apps needs it in this thread.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    // SAFETY: the text lives through the call.
    unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(place_of(app)), None) }
        .is_ok()
}

/// Some app opens these addresses.
fn knows(scheme: &str) -> bool {
    let mut size = 0;
    // an app of the Store has no command, and Windows says so with another answer than for a missing one
    // SAFETY: only the size is asked.
    let command = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_COMMAND,
            &HSTRING::from(scheme),
            None,
            None,
            &mut size,
        )
    };
    command.is_ok() || super::defaults::opener(super::defaults::Asked::Scheme(scheme)).is_some()
}

/// `what`: one of the fixed ones.
fn open(what: &str) -> bool {
    // SAFETY: the texts live through the call.
    let done =
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
    done.0 as usize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_only_a_name() {
        for tool in Tool::ALL {
            match tool.opens() {
                Opens::File(name) => assert!(!name.contains(['\\', '/', ':', ' ']), "{name}"),
                Opens::Page(page) if tool == Tool::Translator => {
                    assert!(page.starts_with("https://www.bing.com/"), "{page}");
                }
                Opens::Page(page) => assert!(page.contains(':') && !page.contains("//"), "{page}"),
                Opens::App(name) => assert!(!name.contains(['\\', '/', ':', ' ']), "{name}"),
                Opens::Folder(_) => {}
            }
        }
    }

    #[test]
    fn none_is_twice() {
        let mut all = Tool::ALL.to_vec();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), Tool::ALL.len());
    }

    /// These are in every Windows 11.
    #[test]
    fn windows_has_the_usual_ones() {
        for tool in [Tool::Tasks, Tool::Magnifier, Tool::Info, Tool::Monitor, Tool::Devices] {
            assert!(tool.is_there(), "{tool:?}");
        }
        assert!(!knows("optieleven-nobody"));
        assert!(knows("https"));
    }

    /// Only reads. The ones of the Store can be taken out, so it only says what it found.
    #[test]
    #[ignore = "of this PC"]
    fn what_this_pc_has() {
        let there: Vec<_> = Tool::ALL.into_iter().filter(|tool| tool.is_there()).collect();
        println!("{there:?}");
        assert!(there.contains(&Tool::Tasks) && there.contains(&Tool::Devices));
        assert!(!has_app("OptiEleven.Nothing_0000000000000!App"));
    }
}
