//! The list of programs at the end of the installer for another PC.

use optieleven_core::programs::carry::{carried, with_list};

fn names(file: &[u8]) -> Vec<&'static str> {
    carried(file).iter().map(|app| app.name).collect()
}

fn made(ids: &[&str]) -> Vec<u8> {
    with_list(b"MZ the program", &ids.iter().map(|id| (*id).to_string()).collect::<Vec<_>>())
}

#[test]
fn gives_back_the_programs_in_their_order() {
    let file = made(&["Mozilla.Firefox", "Valve.Steam"]);
    assert!(file.starts_with(b"MZ the program"));
    assert_eq!(names(&file), ["Firefox", "Steam"]);
}

#[test]
fn only_the_programs_of_our_list_and_each_one_once() {
    let file = made(&["Valve.Steam", "Evil.Program", "--override x", "Valve.Steam", ""]);
    assert_eq!(names(&file), ["Steam"]);
}

#[test]
fn a_file_without_a_list_or_with_a_broken_one_has_no_programs() {
    let whole = made(&["Valve.Steam"]);
    assert!(names(b"").is_empty());
    assert!(names(b"MZ the program").is_empty());
    assert!(names(&whole[..whole.len() - 1]).is_empty());
    assert!(names(b"OPTIELEVEN-APPS3").is_empty());
    // a length that is more than the file
    assert!(names(b"Valve.Steam\xff\xff\xff\xffOPTIELEVEN-APPS3").is_empty());
}
