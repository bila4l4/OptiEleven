//! The menu of the icon.

use optieleven_core::words::Words;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCSTR, PCWSTR, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Small,
    Whole,
    /// To open with Windows, or not.
    Start,
    Exit,
}

impl Choice {
    const ALL: [Self; 4] = [Self::Small, Self::Whole, Self::Start, Self::Exit];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub choice: Choice,
    pub text: String,
    pub checked: bool,
}

/// `starts`: it opens with Windows.
pub fn lines(words: &Words, starts: bool) -> Vec<Line> {
    let line = |choice, text: &str| Line {
        choice,
        text: words.t(text),
        checked: choice == Choice::Start && starts,
    };
    vec![
        line(Choice::Small, "Liberar memoria y más"),
        line(Choice::Whole, "Abrir OptiEleven"),
        line(Choice::Start, "Abrir al iniciar Windows"),
        line(Choice::Exit, "Salir de OptiEleven"),
    ]
}

pub fn open(window: HWND, lines: &[Line], right_to_left: bool, x: i32, y: i32) -> Option<Choice> {
    follow_the_theme();
    // SAFETY: the menu is made and taken away here, and the texts live through their calls.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for line in lines {
            if matches!(line.choice, Choice::Start | Choice::Exit) {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            }
            let checked = if line.checked { MF_CHECKED } else { MF_UNCHECKED };
            let id = line.choice as usize + 1;
            let _ = AppendMenuW(menu, MF_STRING | checked, id, &HSTRING::from(&line.text));
        }
        // what a click on the icon does
        let _ = SetMenuDefaultItem(menu, Choice::Small as u32 + 1, 0);
        // without this, the menu does not close with a click somewhere else
        let _ = SetForegroundWindow(window);
        let side = if right_to_left { TPM_LAYOUTRTL | TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | side;
        let chosen = TrackPopupMenu(menu, how, x, y, None, window, None).0;
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let chosen = usize::try_from(chosen).ok()?.checked_sub(1)?;
        Choice::ALL.get(chosen).copied()
    }
}

/// Dark when Windows is. These two have no name and no documentation, only a number: without them the menu is always white.
fn follow_the_theme() {
    const ALLOW_DARK: i32 = 1;
    // SAFETY: the library is of Windows and stays loaded, and both have had these arguments since Windows 10 1903.
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
        else {
            return;
        };
        let number = |number| GetProcAddress(library, PCSTR(std::ptr::without_provenance(number)));
        if let (Some(prefer), Some(again)) = (number(135), number(136)) {
            let prefer: extern "system" fn(i32) -> i32 = std::mem::transmute(prefer);
            let again: extern "system" fn() = std::mem::transmute(again);
            prefer(ALLOW_DARK);
            again();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_where_its_number_says() {
        let lines = lines(&Words::new("es"), true);
        assert_eq!(lines.len(), Choice::ALL.len());
        for (at, line) in lines.iter().enumerate() {
            assert_eq!(line.choice as usize, at);
            assert_eq!(line.choice, Choice::ALL[at]);
        }
        let checked: Vec<_> = lines.iter().filter(|line| line.checked).collect();
        assert_eq!(checked.len(), 1);
        assert_eq!(checked[0].choice, Choice::Start);
    }

    #[test]
    fn it_is_in_the_four_languages() {
        for language in ["en", "fr", "ar"] {
            let words = Words::new(language);
            for line in lines(&Words::new("es"), false) {
                assert!(words.has(&line.text), "{language}: {}", line.text);
            }
        }
    }
}
