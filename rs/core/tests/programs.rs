//! The programs: what can be known without changing anything. What moves or deletes is in `programs_change.rs`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use optieleven_core::clean::Side;
use optieleven_core::programs::copies::{self, is_copy, only_writes};
use optieleven_core::programs::installed::{self, Program, Root, is_guid, whole};
use optieleven_core::programs::left::{Facts, Places, Sure, facts, find, plain};
use optieleven_core::programs::limits::{Limits, is_inside, key_can_go, value_can_go};
use optieleven_core::programs::quiet::{file_of, quiet, split};
use optieleven_core::programs::winget::{Outcome, Why, exported, is_id, outcome, table};
use optieleven_core::programs::{list, store};
use serde_json::{Value, json};

#[test]
fn every_program_of_the_list_is_there_once_and_winget_can_get_its_id() {
    let mut ids: Vec<&str> = list::all().map(|app| app.id).collect();
    assert_eq!(ids.len(), 107);
    assert!(ids.iter().all(|id| is_id(id)));
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 107);
    assert!(list::find("Valve.Steam").is_some() && list::find("valve.steam").is_none());
}

#[test]
fn an_id_can_never_be_an_order() {
    for bad in ["", "-e", "--all", "a b", "a\"b", "a&b", "..", "a\\b", "a/b"] {
        assert!(!is_id(bad), "{bad}");
    }
    assert!(is_id("Notepad++.Notepad++") && is_id("7zip.7zip"));
}

#[test]
fn the_codes_of_winget_say_what_happened() {
    for (code, wanted) in [
        (0, Outcome::Done),
        (-1978335189, Outcome::Already),
        (-1978334967, Outcome::Reboot),
        (-1978335146, Outcome::AsPerson),
        (-1978334975, Outcome::Failed(Why::InUse)),
        (-1978335215, Outcome::Failed(Why::Hash)),
        (1603, Outcome::Failed(Why::Code(1603))),
    ] {
        assert_eq!(outcome(code), wanted, "{code}");
    }
    assert_eq!(Why::Code(-1978335231).text(), "0x8A150001");
}

#[test]
fn reads_the_table_of_updates_in_any_language() {
    let text = "\r   - \r   \\ \r                    \rNombre                 Id                  Versión   Disponible\r\n\
                ---------------------------------------------------------------\r\n\
                7-Zip 24.08 (x64)      7zip.7zip           24.08     25.01\r\n\
                Un nombre muy largo q… Editor.Producto     1.0       < 2.0\r\n\
                Vídeo                  VideoLAN.VLC        3.0.20    3.0.21\r\n\
                3 actualizaciones disponibles.\r\n";
    let found = table(text);
    let ids: Vec<&str> = found.iter().map(|one| one.id.as_str()).collect();
    assert_eq!(ids, ["7zip.7zip", "Editor.Producto", "VideoLAN.VLC"]);
    assert_eq!((found[0].from.as_str(), found[0].to.as_str()), ("24.08", "25.01"));
    assert_eq!(found[2].name, "Vídeo");
    assert_eq!(table("No se encontró ninguna actualización.\r\n"), []);
}

/// The second table is of the ones that winget does not update by itself.
#[test]
fn reads_two_tables_and_never_the_text_between_them() {
    let text = "Name   Id        Version Available Source\n\
                -----------------------------------------\n\
                Seven  7zip.7zip 1       2         winget\n\
                1 upgrades available.\n\
                The following packages have an upgrade available, but require explicit targeting:\n\
                Name    Id              Version Available Source\n\
                ------------------------------------------------\n\
                Discord Discord.Discord 1.0     2.0       winget\n";
    let ids: Vec<String> = table(text).into_iter().map(|one| one.id).collect();
    assert_eq!(ids, ["7zip.7zip", "Discord.Discord"]);
}

#[test]
fn reads_what_winget_says_that_is_installed() {
    let text = br#"{"Sources":[{"Packages":[{"PackageIdentifier":"Valve.Steam"},{"PackageIdentifier":"7zip.7zip"}]}]}"#;
    assert_eq!(exported(text), ["Valve.Steam", "7zip.7zip"]);
    assert!(exported(b"nothing").is_empty() && exported(b"{}").is_empty());
}

fn program_of(root: Root, key: &str, values: &[(&str, Value)]) -> Option<(Program, bool)> {
    let values: BTreeMap<&str, Value> = values.iter().cloned().collect();
    installed::of(root, key, &|name| values.get(name).cloned())
}

#[test]
fn reads_a_program_as_windows_writes_it() {
    let (program, hidden) = program_of(
        Root::Machine32,
        "Steam",
        &[
            ("DisplayName", json!("Steam")),
            ("Publisher", json!("Valve Corporation")),
            ("DisplayIcon", json!(r"C:\Program Files (x86)\Steam\uninstall.exe,0")),
            ("UninstallString", json!(r"C:\Program Files (x86)\Steam\uninstall.exe")),
            ("EstimatedSize", json!(2048)),
            ("InstallDate", json!("20260102")),
        ],
    )
    .unwrap();
    assert!(!hidden);
    assert_eq!(program.bytes, 2 << 20);
    assert_eq!(program.folder, Some(PathBuf::from(r"C:\Program Files (x86)\Steam")));
    assert_eq!(program.id(), "program|machine32|Steam");
    assert_eq!(program.date, "20260102");
}

#[test]
fn does_not_show_parts_updates_nor_what_has_no_name() {
    assert!(program_of(Root::Machine, "x", &[]).is_none());
    for (name, value) in [
        ("SystemComponent", json!(1)),
        ("ParentKeyName", json!("Office")),
        ("ReleaseType", json!("Security Update")),
    ] {
        let found =
            program_of(Root::Machine, "x", &[("DisplayName", json!("Algo")), (name, value)]);
        assert!(found.unwrap().1, "{name}");
    }
}

#[test]
fn the_name_of_a_key_cannot_go_to_another_place() {
    for bad in ["", r"..\Run", "a/b", r"a\b"] {
        assert!(installed::read(Root::Machine, bad).is_none(), "{bad}");
    }
}

#[test]
fn a_whole_path_has_no_way_back() {
    assert_eq!(whole("\"C:/App/x.exe\""), Some(PathBuf::from(r"C:\App\x.exe")));
    assert_eq!(whole(r"C:\App\..\Windows\"), Some(PathBuf::from(r"C:\Windows")));
    assert_eq!(whole(r"C:\"), Some(PathBuf::from(r"C:\")));
    for bad in ["", "App", r"\\server\x", r"C:App", r"C:\a*", r"\\?\C:\x"] {
        assert_eq!(whole(bad), None, "{bad}");
    }
}

const GUID: &str = "{01234567-89AB-CDEF-0123-456789ABCDEF}";

#[test]
fn splits_a_command_with_and_without_quotation_marks() {
    let line = split(r#""C:\Program Files\App\un.exe" /x "a b""#).unwrap();
    assert_eq!(line.file, r"C:\Program Files\App\un.exe");
    assert_eq!(line.arguments, r#"/x "a b""#);
    let line = split(r"C:\Program Files\App\un.exe /S").unwrap();
    assert_eq!(
        (line.file.as_str(), line.arguments.as_str()),
        (r"C:\Program Files\App\un.exe", "/S")
    );
    // to repair or to take away, it is always to take away
    let line = split(&format!("MsiExec.exe /I{GUID}")).unwrap();
    assert!(line.file.to_lowercase().ends_with(r"\system32\msiexec.exe"));
    assert_eq!(line.arguments, format!("/x {GUID}"));
    assert!(split("").is_none() && split("nada").is_none());
}

#[test]
fn only_what_is_known_goes_without_its_window() {
    let of = |command: &str, own: &str, maker: &str, inside: &[u8]| {
        let values = [
            ("DisplayName", json!("Algo")),
            ("UninstallString", json!(command)),
            ("QuietUninstallString", json!(own)),
            ("Publisher", json!(maker)),
        ];
        let program = program_of(Root::Machine, "Algo", &values).unwrap().0;
        quiet(&program, &|_| Some(inside.to_vec())).map(|line| line.arguments)
    };
    let nsis = b"...Nullsoft.NSIS.exehead...";
    let inno: Vec<u8> = "Inno Setup".bytes().flat_map(|b| [b, 0]).collect();
    let hush = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART";
    let msi = format!("/x {GUID} /qn /norestart");
    assert_eq!(of(r"C:\A\un.exe", "", "", nsis).as_deref(), Some("/S"));
    assert_eq!(of(r#""C:\A\unins000.exe" /SILENT"#, "", "", &inno).as_deref(), Some(hush));
    assert_eq!(of(&format!("MsiExec.exe /X{GUID}"), "", "", b""), Some(msi));
    assert_eq!(of(r"C:\A\Update.exe --uninstall", "", "", b"").as_deref(), Some("--uninstall -s"));
    assert_eq!(of(r"C:\WinRAR\uninstall.exe", "", "win.rar GmbH", b"").as_deref(), Some("/S"));
    // what it says of itself goes first
    assert_eq!(of(r"C:\A\un.exe", r"C:\A\un.exe --hush", "", nsis).as_deref(), Some("--hush"));
    assert_eq!(of(r"C:\A\un.exe", "", "", b"something else"), None);
}

#[test]
fn a_program_of_everybody_never_uses_the_winget_of_the_person() {
    let of = |root| {
        let command = json!("winget uninstall --product-code Algo_1");
        let values = [("DisplayName", json!("Algo")), ("UninstallString", command)];
        quiet(&program_of(root, "Algo_1", &values).unwrap().0, &|_| Some(Vec::new()))
    };
    assert!(of(Root::Machine).is_none());
    assert!(of(Root::Person).unwrap().arguments.starts_with("uninstall --product-code Algo_1"));
}

#[test]
fn finds_the_file_of_a_command() {
    for (command, file) in [
        (r#""C:\App\a.exe" -k"#, r"C:\App\a.exe"),
        (r"C:\Program Files\App\a.exe -k", r"C:\Program Files\App\a.exe"),
        (r"\??\C:\App\a.sys", r"C:\App\a.sys"),
    ] {
        assert_eq!(file_of(command), Some(PathBuf::from(file)), "{command}");
    }
    assert!(file_of("rundll32").is_none());
}

fn limits() -> Limits {
    Limits::of_this_pc().unwrap()
}

/// Only the answer is asked: nothing here can move them.
#[test]
fn the_folders_of_windows_and_of_the_person_can_never_go() {
    let limits = limits();
    let (home, windows) = (limits.home.clone(), limits.windows.clone());
    let drive = windows.parent().unwrap().to_path_buf();
    for path in [
        windows.clone(),
        windows.join("System32"),
        windows.join(r"Prefetch\Layout.ini"),
        drive.clone(),
        drive.join("Program Files"),
        drive.join(r"Program Files\Common Files"),
        drive.join(r"Program Files\WindowsApps\App"),
        drive.join(r"ProgramData\Microsoft\Windows\x"),
        drive.join(r"ProgramData\OptiEleven.secure\x"),
        home.clone(),
        home.parent().unwrap().to_path_buf(),
        home.parent().unwrap().join("Somebody else"),
        home.parent().unwrap().join(r"Somebody else\AppData\Local\App"),
        home.join("Documents"),
        home.join("Downloads"),
        home.join("AppData"),
        home.join(r"AppData\Local"),
        home.join(r"AppData\Roaming\Microsoft"),
        home.join(r"AppData\Local\OptiEleven\data"),
        PathBuf::from(r"C:\App\..\Windows"),
        PathBuf::from("App"),
    ] {
        assert!(!limits.path_can_go(&path, &[]), "{}", path.display());
    }
    for path in [
        drive.join(r"Program Files\App"),
        drive.join(r"ProgramData\App"),
        home.join(r"AppData\Roaming\App"),
        windows.join(r"Prefetch\APP.EXE-12345678.pf"),
        home.join(r"AppData\Roaming\Microsoft\Windows\Start Menu\Programs\App.lnk"),
    ] {
        assert!(limits.path_can_go(&path, &[]), "{}", path.display());
    }
}

#[test]
fn what_has_another_program_inside_stays() {
    let limits = limits();
    let maker = limits.windows.parent().unwrap().join(r"Program Files\Maker");
    let other = [maker.join("Other")];
    assert!(!limits.path_can_go(&maker, &other));
    assert!(!limits.path_can_go(&other[0], &other));
    assert!(limits.path_can_go(&maker.join("This"), &other));
}

#[test]
fn a_folder_with_a_similar_name_is_not_inside() {
    assert!(is_inside(Path::new(r"C:\App\x"), Path::new(r"c:\app\")));
    assert!(!is_inside(Path::new(r"C:\Application"), Path::new(r"C:\App")));
}

#[test]
fn the_keys_of_windows_can_never_go() {
    for key in [
        r"HKLM:\SOFTWARE",
        r"HKLM:\SOFTWARE\Microsoft",
        r"HKLM:\SOFTWARE\Microsoft\Windows",
        r"HKLM:\SOFTWARE\WOW6432Node",
        r"HKLM:\SOFTWARE\WOW6432Node\Microsoft",
        r"HKLM:\SOFTWARE\Classes",
        r"HKLM:\SOFTWARE\Classes\CLSID",
        r"HKLM:\SOFTWARE\Classes\exefile",
        r"HKLM:\SOFTWARE\Classes\.txt",
        r"HKCU:\SOFTWARE\Classes\Directory",
        r"HKLM:\SOFTWARE\Policies\App",
        r"HKLM:\SOFTWARE\Intel",
        r"HKLM:\SOFTWARE\OptiEleven",
        r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM:\SYSTEM\CurrentControlSet\Services",
        r"HKLM:\SYSTEM\Setup",
        r"HKLM:\SOFTWARE\App\..\Microsoft",
        r"HKU:\S-1-5-18\Software\App",
    ] {
        assert!(!key_can_go(key), "{key}");
    }
    for key in [
        r"HKLM:\SOFTWARE\App",
        r"HKCU:\Software\Maker\App",
        r"HKLM:\SOFTWARE\WOW6432Node\Maker\App",
        r"HKLM:\SOFTWARE\Classes\App.Document",
        r"HKLM:\SOFTWARE\Classes\CLSID\{01234567-89AB-CDEF-0123-456789ABCDEF}",
        r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\App",
        r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\app.exe",
    ] {
        assert!(key_can_go(key), "{key}");
    }
    assert!(value_can_go(r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"));
    assert!(!value_can_go(r"HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon"));
}

#[test]
fn names_are_compared_without_version_nor_signs() {
    assert_eq!(plain("OBS Studio 31.0.2 (64-bit)"), "obsstudio");
    assert_eq!(plain("7-Zip 24.08 (x64 edition)"), "7zip");
    assert!(is_guid(GUID) && !is_guid("{1}") && !is_guid("01234567"));
}

/// A program in made-up folders of the temporary folder.
fn made() -> (tempfile::TempDir, PathBuf, Program) {
    let all = tempfile::tempdir().unwrap();
    // long names, as Windows gives them back
    let place = std::fs::canonicalize(all.path()).unwrap();
    let place = PathBuf::from(place.to_string_lossy().trim_start_matches(r"\\?\"));
    let app = place.join("Super Notas");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("notas.exe"), b"MZ").unwrap();
    std::fs::write(app.join("a.txt"), b"hello").unwrap();
    let values = [
        ("DisplayName", json!("Super Notas 2.1")),
        ("Publisher", json!("Casa Rara SL")),
        ("InstallLocation", json!(app.to_string_lossy())),
    ];
    let program = program_of(Root::Person, "SuperNotas_made_up", &values).unwrap().0;
    (all, place, program)
}

#[test]
fn finds_its_folder_and_the_ones_with_its_name() {
    let (_all, place, program) = made();
    let data = place.join("Data");
    for name in ["supernotas", "Casa Rara", "Otra cosa", "Microsoft"] {
        std::fs::create_dir_all(data.join(name)).unwrap();
    }
    let limits = limits();
    let known: Facts = facts(&program, &[], &limits);
    assert!(known.programs.contains("notas.exe"));
    assert_eq!(known.maker.as_deref(), Some("casarara"));
    let places = Places { data: vec![data.clone()], shortcuts: vec![] };
    let found = find(&program, &known, Side::Person, &limits, &places);
    let of = |path: &Path| {
        let path = path.to_string_lossy();
        found.iter().find(|left| left.path == path).map(|left| left.sure)
    };
    assert_eq!(of(program.folder.as_deref().unwrap()), Some(Sure::Its));
    assert_eq!(of(&data.join("supernotas")), Some(Sure::Maybe));
    assert_eq!(of(&data.join("Casa Rara")), Some(Sure::Other));
    assert_eq!(of(&data.join("Otra cosa")), None);
    assert_eq!(of(&data.join("Microsoft")), None);
    assert_eq!(found[0].bytes, 7);
}

/// Anybody can write a line in the list of the person: the one that has the rights does not look at it.
#[test]
fn a_program_of_the_person_has_nothing_in_the_side_of_windows() {
    let (_all, _place, program) = made();
    let limits = limits();
    let known = facts(&program, &[], &limits);
    let places = Places { data: vec![], shortcuts: vec![] };
    assert!(find(&program, &known, Side::Windows, &limits, &places).is_empty());
}

#[test]
fn reads_the_copies_of_2x() {
    let (_all, place, _program) = made();
    let root = place.join("copies");
    let folder = root.join("20260102-030405-0a1b2c");
    std::fs::create_dir_all(folder.join("files")).unwrap();
    // PowerShell writes one thing without a list, and the mark at the beginning
    let old = "\u{feff}{\"app\":\"Notas\",\"time\":\"2026-01-02T03:04:05\",\"items\":{\"kind\":\"File\",\"path\":\"C:\\\\x\",\"name\":null,\"file\":\"files\\\\1\",\"size\":12.0}}";
    std::fs::write(folder.join("backup.json"), old).unwrap();
    std::fs::create_dir_all(root.join("something else")).unwrap();
    let found = copies::all(&root);
    assert_eq!((found.len(), found[0].things, found[0].bytes), (1, 1, 12));
}

#[test]
fn a_copy_is_only_what_its_name_says() {
    for bad in ["", "..", r"..\x", "20260102-030405-0A1B2C", "20260102-030405-0a1b2c\\x"] {
        assert!(!is_copy(bad), "{bad}");
    }
    assert!(is_copy("20260102-030405-0a1b2c"));
}

#[test]
fn a_file_of_the_registry_writes_only_its_key() {
    let key = r"HKLM:\SOFTWARE\App";
    let good = "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\App]\r\n\"a\"=\"[x]\"\r\n\r\n[HKEY_LOCAL_MACHINE\\Software\\App\\Sub]\r\n";
    assert!(only_writes(good, key));
    for bad in [
        "",
        "[HKEY_LOCAL_MACHINE\\SOFTWARE\\Application]",
        "[HKEY_LOCAL_MACHINE\\SOFTWARE\\App]\r\n[HKEY_LOCAL_MACHINE\\SYSTEM]",
        "[-HKEY_LOCAL_MACHINE\\SOFTWARE\\App]",
        "[HKEY_LOCAL_MACHINE\\SOFTWARE\\App",
    ] {
        assert!(!only_writes(bad, key), "{bad}");
    }
}

#[test]
fn reads_the_programs_of_this_pc() {
    let all = installed::all();
    assert!(all.iter().all(|program| !program.name.is_empty()));
    let mut ids: Vec<String> = all.iter().map(Program::id).collect();
    ids.sort();
    let count = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), count);
}

#[test]
fn the_apps_of_the_store_can_be_read() {
    let all = store::all();
    for app in &all {
        assert!(!app.name.is_empty() && app.id.contains('_'), "{app:?}");
        assert!(app.picture.as_ref().is_none_or(|picture| picture.is_file()), "{app:?}");
    }
    let without = all.iter().filter(|app| app.picture.is_none()).count();
    println!("{} apps, {without} without a picture", all.len());
}
