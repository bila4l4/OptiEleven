//! What the repairs understand of the programs of Windows, and how the crashes are told. Nothing here changes the PC.

use optieleven_core::check::events::{Event, read};
use optieleven_core::clean::Side;
use optieleven_core::repair::battery::{self, Battery};
use optieleven_core::repair::crashes::{Crash, DAYS, Kind, Level, Module, module, report};
use optieleven_core::repair::run::{Percent, scanned, sfc};
use optieleven_core::repair::{Ending, Repair};

fn all(text: &[u8]) -> Vec<u8> {
    let mut percent = Percent::default();
    text.chunks(5).filter_map(|some| percent.feed(some)).collect()
}

#[test]
fn reads_how_much_is_done_of_each_program_of_windows() {
    assert_eq!(all(b"[==   3.8%   ]\r\n[=====  62,3% ]\r\n[==100.0%==]"), [3, 62, 100]);
    let sfc: Vec<u8> = "Verification 7% complete.\rVerification 8% complete."
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(all(&sfc), [7, 8]);
    assert_eq!(all(b"Progress: 812 of 90412 done; Stage:  1%; Total:  0%; ETA: 0:01:12"), [1, 0]);
    assert!(all(b"nothing 4512% and % alone").is_empty());
}

#[test]
fn says_what_the_check_of_the_files_did() {
    let line = |text: &str| format!("2026-12-29 05:00:01, Info  CSI 0000012a [SR] {text}\n");
    let clean = line("Verifying 100 components") + &line("Verify complete");
    assert_eq!(sfc(&(clean.clone() + &line("Repairing 0 components"))), Ending::Nothing);
    let fixed = clean.clone() + &line(r#"Repairing corrupted file \??\C:\Windows\System32\a.dll"#);
    assert_eq!(sfc(&fixed), Ending::Fixed);
    let stays = fixed + &line("Cannot repair member file [l:12]'a.dll' of Some-Component");
    assert_eq!(sfc(&stays), Ending::Stays);
    // of another program, in the same log
    assert_eq!(sfc("2026-12-29, Info CBS Cannot repair member file"), Ending::Nothing);
}

#[test]
fn says_what_the_check_of_the_disk_did() {
    assert_eq!([0, 2, 1, 3, 13].map(scanned), {
        use Ending::{Fixed, Nothing, Restart};
        [Nothing, Nothing, Fixed, Restart, Restart]
    });
}

#[test]
fn each_repair_has_its_name_and_its_side() {
    for repair in Repair::ALL {
        assert_eq!(Repair::of(&repair.id()), Some(repair));
    }
    assert_eq!(Repair::of("clean|temp"), None);
    let person = Repair::ALL.into_iter().filter(|repair| repair.side() == Side::Person);
    assert_eq!(person.collect::<Vec<_>>(), [Repair::Store, Repair::Icons]);
}

#[test]
fn reads_the_battery_and_its_past() {
    let xml = r#"<Batteries><Battery><Id>A</Id><DesignCapacity>57000</DesignCapacity>
        <FullChargeCapacity>51160</FullChargeCapacity><CycleCount>98</CycleCount></Battery></Batteries>
        <History><HistoryEntry StartDate="2026-02-05T08:35:52Z" LocalStartDate="2026-02-05T09:35:52"
        DesignCapacity="57000" FullChargeCapacity="56430" CycleCount="59" />
        <HistoryEntry LocalStartDate="2026-10-19T10:42:25" DesignCapacity="0" FullChargeCapacity="0" />
        <HistoryEntry LocalStartDate="2026-12-19T10:42:25" DesignCapacity="57000" FullChargeCapacity="51300" />
        </History>"#;
    let past = vec![("2026-02-05".to_string(), 99), ("2026-12-19".to_string(), 90)];
    let wanted = Battery { design: 57_000, full: 51_160, cycles: Some(98), past };
    assert_eq!(battery::parse(xml), Some(wanted.clone()));
    assert_eq!(wanted.left(), 89);
    assert_eq!(battery::parse("<BatteryReport><Batteries></Batteries></BatteryReport>"), None);
}

// ---------- the crashes

fn event(provider: &str, id: u32, time: &str, data: &[(&str, &str)]) -> Event {
    let data: String = data
        .iter()
        .map(|(name, text)| match *name {
            "" => format!("<Data>{text}</Data>"),
            name => format!("<Data Name='{name}'>{text}</Data>"),
        })
        .collect();
    read(&format!(
        "<Event><System><Provider Name='{provider}'/><EventID>{id}</EventID>\
         <TimeCreated SystemTime='{time}:00.0Z'/></System><EventData>{data}</EventData></Event>"
    ))
    .unwrap()
}

const POWER: &str = "Microsoft-Windows-Kernel-Power";

/// The 29 of December at 12:00, one hour before what the clock says.
fn told(events: &[Event]) -> optieleven_core::repair::crashes::Report {
    let now = event("x", 1, "2026-12-29T12:00", &[]).minute;
    report(events, now, 60)
}

#[test]
fn a_blue_screen_is_told_once_with_its_code() {
    let all = told(&[
        event(POWER, 41, "2026-12-28T10:05", &[("BugcheckCode", "278")]),
        event(
            "Microsoft-Windows-WER-SystemErrorReporting",
            1001,
            "2026-12-28T10:06",
            &[("param1", "0x00000116 (0xffff, 0x0)")],
        ),
    ]);
    assert_eq!(all.rows.len(), 1);
    assert_eq!((all.rows[0].kind, all.rows[0].count), (Kind::Blue(0x116), 1));
    assert_eq!(all.rows[0].kind.level(), Level::Bad);
    assert_eq!(all.days.len(), DAYS);
    assert_eq!(all.days[DAYS - 2], Level::Bad);
    assert_eq!(all.days.iter().filter(|level| **level == Level::Fine).count(), DAYS - 1);
}

#[test]
fn going_off_is_not_the_same_with_the_finger_on_the_button() {
    let all = told(&[
        event(
            POWER,
            41,
            "2026-12-20T10:00",
            &[("BugcheckCode", "0"), ("PowerButtonTimestamp", "134115")],
        ),
        event(
            POWER,
            41,
            "2026-12-21T10:00",
            &[("BugcheckCode", "0"), ("PowerButtonTimestamp", "0")],
        ),
        event(POWER, 41, "2026-12-22T10:00", &[("BugcheckCode", "0")]),
    ]);
    let kinds: Vec<_> = all.rows.iter().map(|row| (row.kind, row.count)).collect();
    assert_eq!(kinds, [(Kind::Power, 2), (Kind::Held, 1)]);
}

#[test]
fn the_worst_goes_first_and_the_programs_last() {
    let app = |time, name: &str, module: &str| {
        let data = [("", name), ("", "1.0"), ("", "0"), ("", module)];
        event("Application Error", 1000, time, &data)
    };
    let all = told(&[
        app("2026-12-27T09:00", "game.exe", "nvwgf2umx.dll"),
        app("2026-12-27T10:00", "Game.exe", "nvwgf2umx.dll"),
        event("Application Hang", 1002, "2026-12-29T11:00", &[("", "game.exe")]),
        event("Application Hang", 1002, "2026-12-01T11:00", &[("", "other.exe")]),
        event("disk", 7, "2026-12-02T23:30", &[("", r"\Device\Harddisk0\DR0")]),
        event("Display", 4101, "2026-12-03T10:00", &[]),
    ]);
    let row = |at: usize| (all.rows[at].kind, all.rows[at].name.as_str(), all.rows[at].count);
    assert_eq!(row(0), (Kind::Disk, "", 1));
    assert_eq!(row(1), (Kind::Graphics, "", 1));
    assert_eq!(row(2), (Kind::Program, "game", 3));
    assert_eq!(row(3), (Kind::Program, "other", 1));
    assert_eq!(all.rows[2].module.as_deref(), Some("nvwgf2umx.dll"));
    assert_eq!(all.rows[3].module, None);
    // at 23:30 of Greenwich, here it was already the next day
    assert_eq!(all.days[DAYS - 1 - 26], Level::Bad);
    assert_eq!(all.days[DAYS - 1], Level::Program);
    assert_eq!(all.rows[2].date(60), "2026-12-29");
}

#[test]
fn knows_the_files_that_belong_to_something() {
    assert_eq!(module("nvoglv64.dll"), Module::Graphics);
    assert_eq!(module("atidxx64.dll"), Module::Graphics);
    assert_eq!(module("igxelpicd64.dll"), Module::Graphics);
    assert_eq!(module("GameOverlayRenderer64.dll"), Module::Overlay);
    assert_eq!(module("ntdll.dll"), Module::Windows);
    assert_eq!(module("engine.dll"), Module::Other);
}

#[test]
fn a_quiet_month_has_no_rows() {
    let all = told(&[]);
    assert!(all.rows.is_empty() && all.days.iter().all(|level| *level == Level::Fine));
    let _: &Vec<Crash> = &all.rows;
}

/// Of this PC, only read.
#[test]
fn the_log_of_this_pc_can_be_read() {
    let all = optieleven_core::repair::crashes::read().expect("everybody can read it");
    println!("{} rows; days: {:?}", all.rows.len(), all.days);
    assert_eq!(all.days.len(), DAYS);
}
