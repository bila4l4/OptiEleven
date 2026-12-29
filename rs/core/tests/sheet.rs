//! What the PC is made of. Reading changes nothing.

use optieleven_core::sheet::{day, named, read};

#[test]
fn the_dates_of_windows() {
    assert_eq!(day("20261103000000.000000-000"), "2026-11-03");
    assert_eq!((day(""), day("no date ñ")), (String::new(), String::new()));
}

#[test]
fn what_the_factory_left_is_not_a_name() {
    let of = |parts: [&str; 2]| named(&parts.map(String::from));
    assert_eq!(of(["LENOVO", "21CRS13700"]), "LENOVO 21CRS13700");
    assert_eq!(of(["To Be Filled By O.E.M.", "System Product Name"]), "");
    assert_eq!(of(["ASUS", "ASUS"]), "ASUS");
}

#[test]
fn this_pc() {
    let sheet = read();
    assert!(sheet.windows.starts_with("Windows ") && sheet.windows.ends_with(')'), "{sheet:?}");
    assert!(!sheet.processor.is_empty(), "{sheet:?}");
    let (cores, threads) = sheet.cores.unwrap();
    assert!(cores > 0 && threads >= cores, "{sheet:?}");
    assert!(!sheet.plan.is_empty(), "{sheet:?}");
}
