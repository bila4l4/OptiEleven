//! Check my PC: what comes out of ten made-up PCs.

use std::path::Path;

use optieleven_core::check::events::{self, Event};
use optieleven_core::check::facts::*;
use optieleven_core::check::rules::{DefenderJob, Fix, Level, Part, Place, Report, rated, report};
use optieleven_core::check::tries::{Try, failed};
use optieleven_core::check::{odd, startup};
use optieleven_core::words::Words;

use Level::{Better, Fine, Risk};

/// 2026-12-29
const TODAY: u32 = 20816;

/// A PC to play, with nothing wrong.
fn tower() -> Facts {
    Facts {
        shape: Some(Shape::Tower),
        windows: Some(Version { build: 26200, name: "25H2".into(), of_people: true, today: TODAY }),
        cpu: Some("AMD Ryzen 7 7800X3D".into()),
        cards: Some(vec![card("NVIDIA GeForce RTX 4070", Maker::Nvidia)]),
        ram: Some(Ram { bytes: 32 * GB, sticks: vec![stick(6000), stick(6000)] }),
        disks: Some(vec![disk(0, 'C', true), disk(1, 'D', false)]),
        screens: Some(vec![Screen {
            main: true,
            width: 2560,
            height: 1440,
            hz: 165,
            best: 165,
            card: "NVIDIA GeForce RTX 4070".into(),
            own_card: true,
        }]),
        battery: None,
        plugged: Some(true),
        crashes: Some(Crashes::default()),
        antivirus: Some(Antivirus { defender: true, ..Antivirus::default() }),
        firewall: Some(true),
        updates: Some(Updates { days: 9, restart: false, failed: None }),
        days_on: Some(1),
        startup: Some(Vec::new()),
        odd: Some(Vec::new()),
        devices: Some(Vec::new()),
        cable: Some(1000),
        tweaks: 0,
    }
}

fn card(name: &str, maker: Maker) -> Card {
    Card {
        name: name.into(),
        maker: Some(maker),
        own: true,
        driver_months: Some(2),
        heat: Some(48),
    }
}

fn stick(speed: u32) -> Stick {
    Stick { bytes: 16 * GB, speed, part: "CMK32GX5M2B6000C36".into(), kind: StickKind::Desktop }
}

fn disk(number: u32, letter: char, windows: bool) -> Disk {
    Disk {
        number,
        name: "Example 990".into(),
        health: Health::Good,
        hard: false,
        size: 1000 * GB,
        volumes: vec![Volume { letter, free: 400 * GB, size: 1000 * GB }],
        windows,
    }
}

fn start(name: &str, gone: bool) -> Startup {
    Startup { from: From::User, name: name.into(), gone }
}

fn blue(code: u32, cause: Cause) -> Blue {
    Blue { code, cause }
}

fn keys(report: &Report) -> Vec<(&str, Level)> {
    report.points.iter().map(|point| (point.key.as_str(), point.level)).collect()
}

/// Without the ones that say that something is fine.
fn wrong(facts: &Facts) -> Vec<(String, Level)> {
    let points = report(facts).points;
    let wrong = points.into_iter().filter(|point| point.level != Fine);
    wrong.map(|point| (point.key, point.level)).collect()
}

fn only(facts: &Facts, key: &str, level: Level) {
    assert_eq!(wrong(facts), [(key.to_string(), level)]);
}

/// Title and text, as they are read in Spanish.
fn text(facts: &Facts, key: &str) -> String {
    let report = report(facts);
    let point = report.points.iter().find(|point| point.key == key).expect(key);
    let words = Words::new("es");
    let text: Vec<_> = point.text.iter().map(|phrase| phrase.of(&words)).collect();
    format!("{}: {}", point.title.of(&words), text.join(" "))
}

fn fix(facts: &Facts, key: &str) -> Option<Fix> {
    let points = report(facts).points;
    points.into_iter().find(|point| point.key == key).expect(key).fix
}

// ---------- the ten PCs

#[test]
fn a_healthy_tower() {
    let report = report(&tower());
    let fine = ["cpu", "ram", "gpu", "disk-0", "disk-1", "screen", "windows"];
    assert_eq!(keys(&report), fine.map(|key| (key, Fine)));
    assert_eq!(report.unread, []);
    assert!(report.points.iter().all(|point| point.fix.is_none()));
}

/// The errors of the disk, the blue screens and the power cuts are one thing.
#[test]
fn a_disk_that_fails_and_restarts() {
    let mut facts = tower();
    facts.disks.as_mut().unwrap()[0].health = Health::Failing;
    facts.crashes = Some(Crashes {
        reads: vec![(0, 14)],
        blue: vec![blue(0x7a, Cause::Disk), blue(0xf4, Cause::Disk)],
        power: 3,
        ..Crashes::default()
    });
    only(&facts, "disk-0", Risk);
    let said = text(&facts, "disk-0");
    assert!(said.starts_with("El disco C: está fallando: "), "{said}");
    assert!(said.contains("14 errores de lectura") && said.contains("5 reinicios"), "{said}");
    assert!(matches!(fix(&facts, "disk-0"), Some(Fix::Steps(steps)) if steps.len() == 2));
}

#[test]
fn a_graphics_card_that_hangs_with_an_old_driver() {
    let mut facts = tower();
    facts.cards.as_mut().unwrap()[0].driver_months = Some(14);
    facts.crashes = Some(Crashes {
        blue: vec![blue(0x116, Cause::Graphics)],
        graphics: 5,
        ..Crashes::default()
    });
    only(&facts, "graphics", Risk);
    let said = text(&facts, "graphics");
    assert!(said.contains("6 veces") && said.contains("14 meses"), "{said}");
    assert_eq!(fix(&facts, "graphics"), Some(Fix::Site(Maker::Nvidia)));
}

#[test]
fn nobody_protects_it() {
    let mut facts = tower();
    facts.antivirus = Some(Antivirus::default());
    facts.firewall = Some(false);
    assert_eq!(wrong(&facts), [("antivirus".into(), Risk), ("firewall".into(), Risk)]);
    assert_eq!(fix(&facts, "antivirus"), Some(Fix::Defender(DefenderJob::On)));
    assert_eq!(fix(&facts, "firewall"), Some(Fix::Open(Place::Security)));
    // the list of threats of something that is off does not matter
    facts.antivirus.as_mut().unwrap().defender_days = 90;
    assert_eq!(wrong(&facts).len(), 2);
}

#[test]
fn another_antivirus_with_its_own_firewall() {
    let mut facts = tower();
    facts.antivirus = Some(Antivirus {
        other: Some("Example".into()),
        defender_days: 90,
        ..Antivirus::default()
    });
    facts.firewall = Some(false);
    assert_eq!(wrong(&facts), []);
    assert!(text(&facts, "windows").contains("Example"));
}

#[test]
fn a_laptop_that_is_not_plugged_in() {
    let mut facts = tower();
    facts.plugged = Some(false);
    assert_eq!(wrong(&facts), [], "a tower with a battery beside it");
    facts.shape = Some(Shape::Laptop);
    assert_eq!(wrong(&facts), [("power".into(), Better)]);
    facts.plugged = None;
    assert_eq!(wrong(&facts), []);
}

#[test]
fn a_laptop_with_years() {
    let mut facts = tower();
    facts.shape = Some(Shape::Laptop);
    facts.battery = Some(58);
    facts.cable = None;
    let inside = Card { own: false, ..card("Intel(R) Iris(R) Xe Graphics", Maker::Intel) };
    facts.cards.as_mut().unwrap().push(inside);
    let screen = &mut facts.screens.as_mut().unwrap()[0];
    // that is how a laptop is made
    (screen.own_card, screen.card) = (false, "Intel(R) Iris(R) Xe Graphics".into());
    (screen.hz, screen.best) = (60, 144);
    facts.ram = Some(Ram {
        bytes: 16 * GB,
        sticks: vec![Stick { kind: StickKind::Other, part: String::new(), ..stick(6400) }],
    });
    assert_eq!(wrong(&facts), [("screen-1".into(), Better), ("battery".into(), Better)]);
    assert!(text(&facts, "battery").contains("58 %"));
}

#[test]
fn slow_memory_and_the_cable_in_the_board() {
    let mut facts = tower();
    facts.ram = Some(Ram { bytes: 16 * GB, sticks: vec![stick(4800)] });
    let screen = &mut facts.screens.as_mut().unwrap()[0];
    (screen.own_card, screen.card) = (false, "AMD Radeon(TM) Graphics".into());
    let expected = ["cable", "ram-speed", "ram-one"].map(|key| (key.to_string(), Better));
    assert_eq!(wrong(&facts), expected);
    let said = text(&facts, "ram-speed");
    assert!(said.contains("4800") && said.contains("6000"), "{said}");
}

#[test]
fn an_old_windows_with_the_disk_full() {
    let mut facts = tower();
    facts.windows.as_mut().unwrap().build = 22631;
    facts.updates = Some(Updates { days: 200, restart: false, failed: None });
    let disk = &mut facts.disks.as_mut().unwrap()[0];
    disk.hard = true;
    disk.volumes[0].free = 3 * GB;
    // that it has no updates is because of its version
    let expected = [("support", Risk), ("space-c", Risk), ("slow-disk", Better)];
    assert_eq!(wrong(&facts), expected.map(|(key, level)| (key.to_string(), level)));
}

#[test]
fn odd_files_and_programs_that_are_gone() {
    let mut facts = tower();
    let odd = |path: &str, why| Odd { path: path.into(), why };
    facts.odd = Some(vec![
        odd(r"C:\Users\x\AppData\Local\Temp\a.exe", OddWhy::Runs),
        odd(r"C:\Users\x\Downloads\factura.pdf.exe", OddWhy::Hides),
    ]);
    facts.startup = Some(vec![start("Example", true), start("Persona", false)]);
    let expected = [("odd-2", Risk), ("odd-1", Better), ("startup-gone", Better)];
    assert_eq!(wrong(&facts), expected.map(|(key, level)| (key.to_string(), level)));
    assert!(text(&facts, "odd-2").contains("factura.pdf.exe"));
    assert!(!text(&facts, "odd-2").contains("Users"), "the folder says the name of the person");
    let path = r"C:\Users\x\Downloads\factura.pdf.exe";
    assert_eq!(fix(&facts, "odd-2"), Some(Fix::File(path.into())));
    let gone = Fix::Startup { from: From::User, name: "Example".into() };
    assert_eq!(fix(&facts, "startup-gone"), Some(gone));
}

#[test]
fn nothing_could_be_read() {
    let report = report(&Facts::default());
    assert_eq!(report.points, []);
    let all = [Part::Cpu, Part::Ram, Part::Gpu, Part::Disk(0), Part::Screen, Part::Windows];
    assert_eq!(report.unread, all);
}

// ---------- the limits

#[test]
fn threats() {
    let mut facts = tower();
    facts.antivirus.as_mut().unwrap().threats = vec!["Trojan:Win32/Example".into()];
    only(&facts, "threats", Risk);
    assert_eq!(fix(&facts, "threats"), Some(Fix::Defender(DefenderJob::Scan)));
}

#[test]
fn an_old_list_of_threats() {
    let mut facts = tower();
    facts.antivirus.as_mut().unwrap().defender_days = 3;
    assert_eq!(wrong(&facts), []);
    facts.antivirus.as_mut().unwrap().defender_days = 4;
    only(&facts, "signatures", Better);
    assert_eq!(fix(&facts, "signatures"), Some(Fix::Defender(DefenderJob::Update)));
}

#[test]
fn updates() {
    let mut facts = tower();
    facts.updates = Some(Updates { days: 44, restart: false, failed: None });
    assert_eq!(wrong(&facts), []);
    facts.updates = Some(Updates { days: 45, restart: false, failed: None });
    only(&facts, "updates", Risk);
    facts.updates = Some(Updates { days: 2, restart: true, failed: None });
    facts.days_on = Some(6);
    assert_eq!(wrong(&facts), []);
    facts.days_on = Some(7);
    only(&facts, "updates", Better);
}

#[test]
fn the_last_day_of_a_windows() {
    let mut facts = tower();
    let windows =
        |build, of_people, today| Some(Version { build, name: "24H2".into(), of_people, today });
    // 2026-10-13
    facts.windows = windows(26100, true, 20739);
    assert_eq!(wrong(&facts), []);
    facts.windows = windows(26100, true, 20740);
    only(&facts, "support", Risk);
    facts.windows = windows(26100, false, 20740);
    assert_eq!(wrong(&facts), [], "the ones of companies last longer");
    facts.windows = windows(99999, true, 40000);
    assert_eq!(wrong(&facts), [], "one that came out after this program");
}

#[test]
fn reads_that_fail() {
    let mut facts = tower();
    let reads = |count| Some(Crashes { reads: vec![(1, count)], ..Crashes::default() });
    facts.crashes = reads(2);
    assert_eq!(wrong(&facts), []);
    facts.crashes = reads(3);
    only(&facts, "disk-1", Risk);
    // it is not the one of Windows: the power cuts are something else
    facts.crashes.as_mut().unwrap().power = 3;
    assert_eq!(wrong(&facts), [("disk-1".into(), Risk), ("power".into(), Risk)]);
    // of a disk that is not there any more
    facts.crashes = Some(Crashes { reads: vec![(7, 40)], ..Crashes::default() });
    assert_eq!(wrong(&facts), []);
}

#[test]
fn restarts() {
    let mut facts = tower();
    facts.crashes = Some(Crashes { power: 2, graphics: 1, ..Crashes::default() });
    assert_eq!(wrong(&facts), []);
    facts.crashes = Some(Crashes { power: 3, ..Crashes::default() });
    only(&facts, "power", Risk);
    facts.crashes = Some(Crashes { hardware: 1, power: 3, ..Crashes::default() });
    only(&facts, "hardware", Risk);
    for (cause, key, level) in [
        (Cause::Graphics, "graphics", Risk),
        (Cause::Memory, "memory-errors", Risk),
        (Cause::Hardware, "hardware", Risk),
        (Cause::Disk, "restarts", Better),
        (Cause::Other, "restarts", Better),
    ] {
        facts.crashes = Some(Crashes { blue: vec![blue(0x1, cause)], ..Crashes::default() });
        only(&facts, key, level);
    }
}

#[test]
fn the_graphics_card() {
    let mut facts = tower();
    facts.cards.as_mut().unwrap()[0].driver_months = Some(12);
    assert_eq!(wrong(&facts), []);
    facts.cards.as_mut().unwrap()[0].driver_months = Some(13);
    only(&facts, "driver", Better);
    facts.cards.as_mut().unwrap()[0].driver_months = None;
    assert_eq!(wrong(&facts), [], "a made-up date is not an old one");
    facts.cards.as_mut().unwrap()[0].heat = Some(89);
    assert_eq!(wrong(&facts), []);
    facts.cards.as_mut().unwrap()[0].heat = Some(90);
    only(&facts, "heat", Risk);
}

/// A tenth of a big disk is plenty.
#[test]
fn space() {
    let mut facts = tower();
    let mut free = |free, size| {
        let volume = Volume { letter: 'C', free: free * GB, size: size * GB };
        facts.disks.as_mut().unwrap()[0].volumes = vec![volume];
        wrong(&facts)
    };
    assert_eq!(free(60, 1000), []);
    assert_eq!(free(49, 1000), [("space-c".into(), Better)]);
    assert_eq!(free(40, 256), []);
    assert_eq!(free(5, 256), [("space-c".into(), Better)]);
    assert_eq!(free(4, 256), [("space-c".into(), Risk)]);
    // a disk of data can be full
    facts.disks.as_mut().unwrap()[0] = disk(0, 'C', true);
    facts.disks.as_mut().unwrap()[1].volumes[0].free = GB;
    assert_eq!(wrong(&facts), []);
}

#[test]
fn memory() {
    let mut facts = tower();
    let speed = |speed| Some(Ram { bytes: 32 * GB, sticks: vec![stick(speed), stick(speed)] });
    facts.ram = speed(5700);
    assert_eq!(wrong(&facts), []);
    facts.ram = speed(5699);
    only(&facts, "ram-speed", Better);
    // some boards give the clock, half of what the box says
    facts.ram = speed(3000);
    assert_eq!(wrong(&facts), []);
    facts.ram = speed(0);
    assert_eq!(wrong(&facts), []);
    facts.ram = speed(6000);
    facts.crashes = Some(Crashes { out_of_memory: 1, ..Crashes::default() });
    only(&facts, "ram-full", Better);
}

#[test]
fn the_speed_on_the_box() {
    for (part, speed) in [
        ("F4-3200C16D-16GVK", Some(3200)),
        ("F5-6000J3038F16G", Some(6000)),
        ("CMK32GX5M2B6000C36  ", Some(6000)),
        ("KF432C16BB/8", Some(3200)),
        ("KHX3200C16D4/8GX", Some(3200)),
        ("BL8G32C16U4B", Some(3200)),
        ("TEAMGROUP-UD4-3600", Some(3600)),
        ("CMSX16GX4M2A2400C16", None),
        ("M471A1K43DB1-CWE", None),
        ("", None),
    ] {
        assert_eq!(rated(part), speed, "{part}");
    }
}

#[test]
fn screens() {
    let mut facts = tower();
    let mut hz = |hz, best| {
        let screen = &mut facts.screens.as_mut().unwrap()[0];
        (screen.hz, screen.best) = (hz, best);
        wrong(&facts)
    };
    // 59.94 is said as 59 and as 60
    assert_eq!(hz(59, 60), []);
    assert_eq!(hz(60, 165), [("screen-1".into(), Better)]);
    assert_eq!(hz(0, 165), []);
    let report = report(&facts);
    assert!(report.unread.contains(&Part::Screen) && !keys(&report).contains(&("screen", Fine)));
}

#[test]
fn programs_that_start() {
    let mut facts = tower();
    let many = |count: usize| Some((0..count).map(|i| start(&format!("p{i}"), false)).collect());
    facts.startup = many(12);
    assert_eq!(wrong(&facts), []);
    facts.startup = many(13);
    only(&facts, "startup-many", Better);
    assert_eq!(fix(&facts, "startup-many"), Some(Fix::Openings));
}

#[test]
fn the_rest() {
    let mut facts = tower();
    facts.crashes = Some(Crashes {
        programs: ["a.exe", "b.exe", "c.exe", "d.exe"].map(|name| (name.into(), 9)).into(),
        ..Crashes::default()
    });
    let programs = ["app-1", "app-2", "app-3"].map(|key| (key.to_string(), Better));
    assert_eq!(wrong(&facts), programs);
    facts.crashes = Some(Crashes { programs: vec![("a.exe".into(), 2)], ..Crashes::default() });
    assert_eq!(wrong(&facts), []);

    facts.devices = Some(vec!["Example".into()]);
    only(&facts, "device", Better);
    facts.devices = None;
    facts.cable = Some(100);
    only(&facts, "network", Better);
    facts.cable = None;
    facts.tweaks = 7;
    only(&facts, "tweaks", Better);
    assert_eq!(fix(&facts, "tweaks"), Some(Fix::Tweaks));
    assert!(text(&facts, "tweaks").contains('7'));
}

/// The file says it, not the person who reads the point.
#[test]
fn names_with_hidden_characters() {
    let mut facts = tower();
    facts.startup = Some(vec![start("a\u{202e}exe.\nb", true)]);
    assert!(!text(&facts, "startup-gone").contains(['\u{202e}', '\n']));
    // but the order has the real one
    let gone = Fix::Startup { from: From::User, name: "a\u{202e}exe.\nb".into() };
    assert_eq!(fix(&facts, "startup-gone"), Some(gone));
}

// ---------- what Windows writes down

fn event(provider: &str, id: u32, minute: u32, data: &str) -> Event {
    let text = format!(
        "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System>\
         <Provider Name='{provider}' Guid='{{x}}'/><EventID Qualifiers='49156'>{id}</EventID>\
         <Level>2</Level><TimeCreated SystemTime='2026-12-28T10:{minute:02}:19.1234567Z'/>\
         <Computer>PC-DE-ALGUIEN</Computer></System><EventData>{data}</EventData></Event>"
    );
    events::read(&text).expect("an event")
}

fn off(minute: u32, code: u32, button: u32) -> Event {
    let data = format!(
        "<Data Name='BugcheckCode'>{code}</Data><Data Name='BugcheckParameter1'>0x0</Data>\
         <Data Name='PowerButtonTimestamp'>{button}</Data>"
    );
    event("Microsoft-Windows-Kernel-Power", 41, minute, &data)
}

fn stop(minute: u32, code: &str) -> Event {
    let data = format!("<Data Name='param1'>{code} (0x1, 0x2, 0x3, 0x4)</Data>");
    event("Microsoft-Windows-WER-SystemErrorReporting", 1001, minute, &data)
}

fn program(id: u32, name: &str) -> Event {
    let provider = if id == 1000 { "Application Error" } else { "Application Hang" };
    event(provider, id, 0, &format!("<Data Name='AppName'>{name}</Data><Data>1.0</Data>"))
}

#[test]
fn an_event() {
    let read = event("disk", 7, 5, r"<Data>\Device\Harddisk1\DR1</Data><Binary>0300</Binary>");
    assert_eq!((read.provider.as_str(), read.id), ("disk", 7));
    assert_eq!(read.first(), r"\Device\Harddisk1\DR1");
    let odd = event("Application Error", 1000, 0, "<Data>a &amp; b&lt;&apos;.exe</Data><Data/>");
    assert_eq!(odd.first(), "a & b<'.exe");
    assert_eq!(event("disk", 7, 0, "").first(), "");
    assert_eq!(events::read("<Event>"), None);
    assert_eq!(events::read(""), None);
}

#[test]
fn a_blue_screen_is_written_twice() {
    let crashes = events::crashes(&[off(0, 0x116, 0), stop(1, "0x00000116")]);
    assert_eq!(crashes.blue, [blue(0x116, Cause::Graphics)]);
    // the next one is another one
    let crashes =
        events::crashes(&[off(0, 0x116, 0), stop(1, "0x00000116"), stop(40, "0x00000116")]);
    assert_eq!(crashes.blue.len(), 2);
    assert_eq!(events::crashes(&[off(0, 0x1a, 0)]).blue, [blue(0x1a, Cause::Memory)]);
    assert_eq!(crashes.power, 0);
}

#[test]
fn why_it_went_off() {
    let crashes = events::crashes(&[off(0, 0, 0), off(20, 0, 0), off(40, 0, 12345)]);
    assert_eq!(crashes.power, 2, "the other time somebody held the button");
    for (code, cause) in [
        (0x119, Cause::Graphics),
        (0xea, Cause::Graphics),
        (0x124, Cause::Hardware),
        (0x4e, Cause::Memory),
        (0x7a, Cause::Disk),
        (0xd1, Cause::Other),
        (0x3b, Cause::Other),
    ] {
        assert_eq!(events::crashes(&[off(0, code, 0)]).blue, [blue(code, cause)]);
    }
}

#[test]
fn errors_of_the_parts() {
    let disk =
        |id, number| event("disk", id, 0, &format!(r"<Data>\Device\Harddisk{number}\DR3</Data>"));
    let crashes = events::crashes(&[
        disk(7, 1),
        disk(7, 1),
        disk(7, 0),
        disk(52, 2),
        event("disk", 7, 0, "<Data>x</Data>"),
        event("Display", 4101, 0, "<Data>nvlddmkm</Data>"),
        event("nvlddmkm", 153, 0, ""),
        event("Microsoft-Windows-WHEA-Logger", 18, 0, ""),
        event("Microsoft-Windows-Resource-Exhaustion-Detector", 2004, 0, ""),
    ]);
    assert_eq!(crashes.reads, [(0, 1), (1, 2)]);
    assert_eq!(crashes.warned, [2]);
    assert_eq!((crashes.graphics, crashes.hardware, crashes.out_of_memory), (2, 1, 1));
}

#[test]
fn a_disk_that_warned_is_failing() {
    let mut facts = tower();
    facts.crashes = Some(Crashes { warned: vec![1], ..Crashes::default() });
    only(&facts, "disk-1", Risk);
}

#[test]
fn programs_that_fail() {
    let events = [
        program(1000, "b.exe"),
        program(1000, "Example.exe"),
        program(1002, "example.EXE"),
        program(1000, ""),
    ];
    let programs = events::crashes(&events).programs;
    assert_eq!(programs, [("Example.exe".into(), 2), ("b.exe".into(), 1)]);
}

#[test]
fn the_program_of_a_command() {
    for (command, program) in [
        (r#""C:\Program Files\A b\a.exe" --minimized"#, r"C:\Program Files\A b\a.exe"),
        (r"C:\Program Files\A b\a.exe -x", r"C:\Program Files\A b\a.exe"),
        (r"C:\a\Update.exe --processStart x.exe", r"C:\a\Update.exe"),
        (r"C:\a.exe.config\b.exe", r"C:\a.exe.config\b.exe"),
        (r"C:\a\b.CMD", r"C:\a\b.CMD"),
        ("rundll32.exe x.dll,Start", "rundll32.exe"),
        (r#""C:\sin cerrar.exe"#, r"C:\sin cerrar.exe"),
    ] {
        assert_eq!(startup::program(command).as_deref(), Some(program), "{command}");
    }
    assert_eq!(startup::program(""), None);
    assert_eq!(startup::program("  "), None);
}

#[test]
fn turned_off_in_the_task_manager() {
    assert!(!startup::is_off(&[]));
    assert!(!startup::is_off(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    assert!(!startup::is_off(&[6, 0, 0, 0]));
    assert!(startup::is_off(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]));
}

/// Only what is surely gone: a disk that is unplugged today can be back tomorrow.
#[test]
fn programs_that_are_gone() {
    let there = [r"C:\", r"C:\a\b.exe"];
    let gone = |path: &str| {
        startup::is_gone(Path::new(path), &|path| there.iter().any(|it| Path::new(it) == path))
    };
    assert!(gone(r"C:\a\c.exe"));
    assert!(!gone(r"C:\a\b.exe"));
    assert!(!gone(r"D:\a\c.exe"), "the disk is not there");
    assert!(!gone(r"C:\Program Files\WindowsApps\x\c.exe"), "Windows does not let anybody look");
    assert!(!gone(r"\\server\a\c.exe"));
    assert!(!gone("c.exe"));
}

#[test]
fn odd_programs() {
    let folders = odd::Folders {
        windows: r"C:\Windows".into(),
        passing: vec![r"C:\Users\x\Downloads".into(), r"C:\Users\x\AppData\Local\Temp".into()],
    };
    let running = |path: &str, signed: bool| odd::running(Path::new(path), &folders, &|_| signed);
    assert_eq!(running(r"C:\Users\x\Downloads\a.exe", false), Some(OddWhy::Runs));
    assert_eq!(running(r"c:\users\x\downloads\sub\a.exe", false), Some(OddWhy::Runs));
    assert_eq!(running(r"C:\Users\x\Downloads\a.exe", true), None);
    assert_eq!(running(r"C:\Users\x\DownloadsX\a.exe", false), None);
    assert_eq!(running(r"C:\Games\a.exe", false), None);
    assert_eq!(running(r"C:\Windows\System32\svchost.exe", false), None);
    assert_eq!(running(r"C:\Users\x\svchost.exe", false), Some(OddWhy::Impostor));
    assert_eq!(running(r"C:\Windows2\SVCHOST.EXE", false), Some(OddWhy::Impostor));
    // Windows also has it elsewhere, for its updates
    assert_eq!(running(r"C:\Users\x\svchost.exe", true), None);
    assert!(odd::hides("factura.pdf.exe") && odd::hides("foto\u{202e}gpj.exe"));
    assert!(!odd::hides("foto.jpg.lnk") && !odd::hides("foto.jpg") && !odd::hides("a.b.exe"));
}

// ---------- reading this PC, without changing anything

#[test]
fn how_old_a_driver_is() {
    let months = |date| optieleven_core::check::read::months(date, TODAY);
    assert_eq!(months("20261220000000.000000-000"), Some(0));
    assert_eq!(months("20251229000000.000000-000"), Some(12));
    assert_eq!(months("20241015000000.000000-000"), Some(26));
    assert_eq!(months("20060621000000.000000-000"), None, "the ones of Windows are made up");
    assert_eq!(months("20270101000000.000000-000"), None, "the clock is wrong");
    for bad in ["", "x", "20261399000000.000000-000", "ñandúñandú"] {
        assert_eq!(months(bad), None, "{bad}");
    }
}

/// Only what is true in any PC.
#[test]
fn this_pc() {
    let parts = std::sync::Mutex::new(Vec::new());
    let start = std::time::Instant::now();
    let facts = optieleven_core::check::read::read(&|part| parts.lock().unwrap().push(part));
    if std::env::var_os("SHOW_PC").is_some() {
        println!("{:?}\n{facts:#?}", start.elapsed());
        let words = Words::new("es");
        for point in report(&facts).points {
            let text: Vec<_> = point.text.iter().map(|phrase| phrase.of(&words)).collect();
            println!(
                "{:?} {}: {} {}",
                point.level,
                point.key,
                point.title.of(&words),
                text.join(" ")
            );
        }
    }
    let windows = facts.windows.expect("the version of Windows");
    assert!(windows.build >= 17763 && windows.today >= TODAY, "{windows:?}");
    assert!(facts.cpu.is_some_and(|name| name.len() > 3));
    assert!(facts.crashes.is_some(), "the event log");
    let disks = facts.disks.expect("the disks");
    assert_eq!(disks.iter().filter(|disk| disk.windows).count(), 1, "{disks:?}");
    let volume = disks[0].volumes[0];
    assert!(volume.free > 0 && volume.free < volume.size, "{volume:?}");
    assert!(facts.startup.is_some() && facts.odd.is_some());
    let mut parts = parts.into_inner().unwrap();
    parts.sort_unstable();
    let all = [Part::Cpu, Part::Ram, Part::Gpu, Part::Disk(0), Part::Screen, Part::Windows];
    assert_eq!(parts, all, "each one once");
}

#[test]
fn an_update_that_does_not_go_in() {
    let one = |title: &str, day: f64, ok: bool| Try {
        title: title.into(),
        day,
        ok,
        code: if ok { 0 } else { 0x800f_081f_u32.cast_signed() },
    };
    let (windows, net) = ("2026-12 Windows 11 (KB5135566)", "2026-12 .NET (KB5134444)");
    let today = 100.0;
    let bad = failed(&[one(windows, 98.5, false)], today).unwrap();
    assert_eq!((&*bad.name, &*bad.code), ("KB5135566", "0x800f081f"));
    // another one, minutes later, is not the answer
    assert!(failed(&[one(windows, 98.5, false), one(net, 98.6, true)], today).is_some());
    // it went in the second time, or a newer one did
    assert_eq!(failed(&[one(windows, 98.6, true), one(windows, 98.5, false)], today), None);
    assert_eq!(failed(&[one(windows, 96.0, false), one(net, 99.0, true)], today), None);
    // it had gone in, and now it does not
    assert!(failed(&[one(windows, 97.0, true), one(windows, 98.5, false)], today).is_some());
    // long ago, or without a number to look for
    assert_eq!(failed(&[one(windows, 60.0, false)], today), None);
    assert_eq!(failed(&[one("KBasic", 99.0, false)], today), None);

    let mut facts = tower();
    let updates = |restart| Updates { days: 20, restart, failed: Some(bad.clone()) };
    facts.updates = Some(updates(false));
    only(&facts, "updates", Better);
    // it can be the one that waits for the restart
    facts.updates = Some(updates(true));
    assert_eq!(wrong(&facts), []);
}
