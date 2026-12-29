//! What opens with Windows. It only reads.

use optieleven_core::about::about;
use optieleven_core::opening::{all, title};

#[test]
fn a_name_that_a_person_knows() {
    assert_eq!(title("Discord", Some("Update")), "Discord");
    assert_eq!(title("MicrosoftEdgeAutoLaunch_3A7B", Some("Microsoft Edge")), "Microsoft Edge");
    assert_eq!(title("Steam", None), "Steam");
    assert_eq!(title("Steam", Some("  ")), "Steam");
    // letters that turn the text around could hide what it is
    assert!(!title("a\u{202e}exe.\nb", None).contains(['\u{202e}', '\n']));
}

#[test]
fn a_program_says_what_it_is() {
    let windows = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let said = about(&windows.join("explorer.exe"));
    assert_eq!(said.maker.as_deref(), Some("Microsoft Corporation"));
    assert!(said.name.is_some_and(|name| !name.is_empty()));
    assert_eq!(about(&windows.join("win.ini")), Default::default());
    assert_eq!(about(&windows.join("nobody.exe")), Default::default());
}

#[test]
fn reads_the_ones_of_this_pc() {
    let all = all();
    assert!(all.iter().all(|one| !one.title.trim().is_empty() && !one.name.is_empty()));
    // first the ones that are on
    assert!(all.is_sorted_by_key(|one| !one.on));
}
