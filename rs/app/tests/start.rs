//! The words of the command line.

use optieleven_app::start::{Does, Start};
use optieleven_app::state::{Page, Theme};

fn of(words: &str) -> Start {
    Start::of(words.split_whitespace().map(str::to_string))
}

#[test]
fn nothing_opens_the_window() {
    assert_eq!(of(""), Start::default());
    assert_eq!(of("--small"), Start { small: true, ..Start::default() });
    // the icon opens this one
    assert_eq!(of("--meter"), Start { meter: true, ..Start::default() });
}

#[test]
fn the_words_of_the_version_before_still_open_the_page() {
    for words in ["-Page canrun", "--page games", "-Asked -Page fps"] {
        assert_eq!(of(words), Start { page: Some(Page::Games), ..Start::default() }, "{words}");
    }
    assert_eq!(of("-Page nothing"), Start::default());
    assert_eq!(of("-Page"), Start::default());
}

#[test]
fn settings_of_windows_takes_it_out() {
    assert_eq!(of("-Uninstall").does, Does::Remove { quiet: false });
    assert_eq!(of("-Uninstall -Quiet").does, Does::Remove { quiet: true });
    assert_eq!(of("-Quiet").does, Does::Window);
}

#[test]
fn the_installer_says_where_it_is() {
    let path = r"C:\Mis cosas\OptiEleven-Setup.exe";
    let words = ["--setup".to_string(), path.to_string()];
    assert_eq!(Start::of(words).does, Does::Install(path.into()));
    assert_eq!(of("--setup").does, Does::Window);
    assert_eq!(of("--check").does, Does::Check);
}

#[test]
fn the_made_up_one_takes_a_language() {
    let start = of("--demo ar --page home");
    assert_eq!((start.demo, start.language.as_deref()), (true, Some("ar")));
    assert_eq!(of("--demo en --light").theme, Theme::Light);
}

#[test]
fn every_page_is_found_by_its_word() {
    for page in Page::ALL {
        assert_eq!(Page::named(page.word()), Some(page));
    }
}
