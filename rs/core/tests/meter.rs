//! The numbers of the page of the start. Reading them changes nothing, so it also runs here.

use std::time::Duration;

use optieleven_core::live::Memory;
use optieleven_core::meter::{Disk, Graphics, Meter, Pulse, busiest, share};

#[test]
fn says_how_much_of_the_time_there_was_work() {
    assert_eq!(share([100, 1000], [175, 1100]), Some(25.0));
    assert_eq!(share([100, 1000], [200, 1100]), Some(0.0));
    // no time has gone by, or the clock went back
    assert_eq!(share([100, 1000], [100, 1000]), None);
    assert_eq!(share([100, 1000], [50, 900]), None);
}

#[test]
fn a_card_works_as_its_busiest_part() {
    const CARD: &str = "luid_0x00000000_0x0000D1D8";
    let one = |process: u32, card: &str, engine: u32, busy: f64| {
        (format!("pid_{process}_{card}_phys_0_eng_{engine}_engtype_3D"), busy)
    };
    let all = [
        one(4, CARD, 0, 30.0),
        one(8, &CARD.to_lowercase(), 0, 25.0),
        one(8, CARD, 3, 40.0),
        one(8, "luid_0x00000000_0x0000AAAA", 0, 99.0),
    ];
    assert_eq!(busiest(&all, CARD), Some(55.0));
    assert_eq!(busiest(&all, "luid_0x00000000_0x00000001"), None);
    assert_eq!(busiest(&[one(4, CARD, 0, 80.0), one(5, CARD, 0, 80.0)], CARD), Some(100.0));
}

#[test]
fn a_disk_is_low_when_little_is_left_of_it() {
    let disk = |free: u64, size: u64| Disk { letter: 'C', free: free << 30, size: size << 30 };
    assert!(disk(10, 500).is_low());
    assert!(!disk(60, 500).is_low());
    // a tenth of a large one is still a lot
    assert!(!disk(90, 2000).is_low());
}

#[test]
fn reads_this_pc() {
    let mut meter = Meter::new();
    meter.read();
    std::thread::sleep(Duration::from_millis(300));
    let start = std::time::Instant::now();
    let now = meter.read();
    let took = start.elapsed();
    assert!(now.processor.is_some_and(|busy| (0.0..=100.0).contains(&busy)), "{now:?}");
    assert!(now.memory.free > 0 && now.memory.free < now.memory.total, "{now:?}");
    assert!(now.disk.is_some_and(|disk| disk.free < disk.size), "{now:?}");
    println!("{took:?} {now:?}");
}

#[test]
fn a_change_that_nobody_would_see() {
    const GB: u64 = 1 << 30;
    let pulse = |processor: f64, busy: f64, free: u64| Pulse {
        processor: Some(processor),
        card: Some(Graphics { name: "Card".into(), busy: Some(busy), heat: Some(50) }),
        memory: Memory { total: 16 * GB, free },
        disk: Some(Disk { letter: 'C', free: 100 * GB, size: 500 * GB }),
    };
    let now = pulse(5.0, 3.0, 7 * GB);
    assert!(pulse(6.4, 4.0, 7 * GB + GB / 50).is_like(&now));
    assert!(!pulse(7.0, 3.0, 7 * GB).is_like(&now));
    assert!(!pulse(5.0, 5.5, 7 * GB).is_like(&now));
    assert!(!pulse(5.0, 3.0, 7 * GB - GB / 10).is_like(&now));
    // from nothing to something
    assert!(!now.is_like(&Pulse::default()));
    assert!(Pulse::default().is_like(&Pulse::default()));
}
