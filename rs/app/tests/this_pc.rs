//! What the window asks to Windows. It only reads.

use std::path::Path;
use std::process::Command;

use optieleven_app::doctor::Doctor;
use optieleven_app::guard::Tools;
use optieleven_app::icon;
use optieleven_app::this_pc::{RealDoctor, RealTools, installation, long_date, target};
use optieleven_core::check::ai;
use optieleven_core::check::rules::report;
use optieleven_core::words::Words;
use optieleven_core::words::windows_language;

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

#[test]
fn a_shortcut_is_followed_only_when_it_is_harmless() {
    let folder = tempfile::tempdir().unwrap();
    let _com = RealTools::open();
    let notepad = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\notepad.exe");
    let file = folder.path().join("make.ps1");
    std::fs::write(
        &file,
        "param($folder, $target)
$shell = New-Object -ComObject WScript.Shell
foreach ($one in @('good', ''), @('orders', '/c calc'), @('gone', '')) {
    $link = $shell.CreateShortcut((Join-Path $folder ($one[0] + '.lnk')))
    $link.TargetPath = if ($one[0] -eq 'gone') { 'C:\\not\\here.exe' } else { $target }
    $link.Arguments = $one[1]
    $link.Save()
}",
    )
    .unwrap();
    let made = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .args([&file, folder.path(), &notepad])
        .status()
        .unwrap();
    assert!(made.success());
    let link = |name: &str| folder.path().join(name);
    let good = target(&link("good.lnk")).unwrap();
    assert!(good.as_os_str().eq_ignore_ascii_case(&notepad), "{good:?}");
    assert_eq!(target(&link("orders.lnk")), None);
    assert_eq!(target(&link("gone.lnk")), None);
    assert_eq!(target(&notepad), None);
    // one that came from the Internet is looked at as it is
    std::fs::write(link("good.lnk:Zone.Identifier"), "[ZoneTransfer]\nZoneId=3\n").unwrap();
    assert_eq!(target(&link("good.lnk")), None);
}

#[test]
fn the_real_tools_look_at_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a.txt");
    std::fs::write(&file, "abc").unwrap();
    let tools = RealTools::open();
    assert_eq!(tools.read(&file, &|| false).unwrap().size, 3);
    assert_eq!(tools.signed(&file).origin, None);
}

#[test]
fn the_real_doctor_reads_this_pc() {
    let doctor = RealDoctor::open();
    let looked = std::sync::Mutex::new(Vec::new());
    let facts = doctor.look(&|part| looked.lock().unwrap().push(part));
    assert!(facts.windows.is_some() && facts.ram.is_some(), "{facts:?}");
    assert!(!looked.lock().unwrap().is_empty());
    // the report that goes out does not have the names of the person and of the PC
    let private = doctor.private();
    assert!(private.iter().any(|name| !name.is_empty()));
    let words = Words::new("es");
    let text = ai::sent(&report(&facts), &facts, &words, "", &private).to_lowercase();
    for name in private.iter().filter(|name| name.len() > 3) {
        let is_there =
            text.split(|c: char| !c.is_alphanumeric()).any(|word| word == name.to_lowercase());
        assert!(!is_there, "a private name goes out");
    }
}

#[test]
fn the_number_of_the_installation_stays() {
    let folder = tempfile::tempdir().unwrap();
    let one = installation(folder.path()).unwrap();
    assert!(one.len() == 32 && one.bytes().all(|b| b.is_ascii_hexdigit()), "{one}");
    assert_eq!(installation(folder.path()).as_deref(), Some(one.as_str()));
    // one that somebody has changed is made again
    std::fs::write(folder.path().join("installation.txt"), "hola").unwrap();
    assert_ne!(installation(folder.path()).unwrap(), "hola");
    assert_ne!(installation(folder.path()).unwrap(), one);
}

#[test]
fn a_program_has_a_picture() {
    let windows = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let png = icon::of(&windows.join("explorer.exe")).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.len() > 200);
    assert!(icon::of(&windows.join("nobody.exe")).is_none());
    assert!(icon::of(std::path::Path::new("explorer.exe")).is_none());
}
