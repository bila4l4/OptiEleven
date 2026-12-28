//! What the window asks to Windows. It only reads.

use optieleven_app::this_pc::{long_date, windows_language};

#[test]
fn dates_in_the_language_of_the_window() {
    let spanish = long_date("2026-12-28", "es");
    assert!(spanish.contains("28") && spanish.contains("diciembre"), "{spanish}");
    assert!(long_date("2026-12-28", "fr").contains("décembre"));
    assert!(long_date("2026-12-28", "en").contains("December"));
    // not the year 1448 of the Islamic calendar
    let arabic = long_date("2026-12-28", "ar");
    assert!(arabic.contains("2026"), "{arabic}");
    assert_eq!(long_date("ayer", "es"), "ayer");
}

#[test]
fn windows_has_a_language() {
    assert!(windows_language().len() >= 2, "{:?}", windows_language());
}
