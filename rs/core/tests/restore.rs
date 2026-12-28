//! The restore point before the first change of the day.

use optieleven_core::fake::FakeSystem;
use optieleven_core::restore::once_a_day;

const POINT: &str = "restore point";

#[test]
fn only_the_first_change_of_the_day() {
    let mut sys = FakeSystem::default();
    for (day, points) in
        [("2026-12-28", 1), ("2026-12-28", 1), ("2026-12-29", 2), ("2026-12-29", 2)]
    {
        once_a_day(&mut sys, day, &mut || {}).unwrap();
        assert_eq!(sys.restore_points, points, "{day}");
    }
}

#[test]
fn it_says_so_only_when_it_makes_one() {
    let (mut sys, mut said) = (FakeSystem::default(), 0);
    for _ in 0..2 {
        once_a_day(&mut sys, "2026-12-28", &mut || said += 1).unwrap();
    }
    assert_eq!(said, 1);
}

#[test]
fn one_that_fails_is_tried_again() {
    let mut sys = FakeSystem::default();
    sys.fail_on.insert(POINT.into());
    assert!(once_a_day(&mut sys, "2026-12-28", &mut || {}).is_err());
    sys.fail_on.clear();
    once_a_day(&mut sys, "2026-12-28", &mut || {}).unwrap();
    assert_eq!(sys.restore_points, 1);
}

#[test]
fn a_date_that_cannot_be_kept_does_not_stop_the_change() {
    let mut sys = FakeSystem::default();
    sys.fail_on.insert(r"HKLM:\SOFTWARE\OptiEleven\RestorePoint".into());
    once_a_day(&mut sys, "2026-12-28", &mut || {}).unwrap();
    assert_eq!(sys.restore_points, 1);
}
