//! The steps of the installer.

use optieleven_app::setup::{Act, Job, Press, Setup, Step};
use optieleven_core::install::Ended;

const FOR_ALL: Act = Act::Install { for_me: false };

#[test]
fn it_installs_and_opens() {
    let (mut setup, first) = Setup::new(Job::Install, true);
    assert_eq!((first, &setup.step), (Some(FOR_ALL), &Step::Working));
    assert_eq!(setup.press(Press::Go), None, "it is working");
    assert_eq!(setup.ended(Ended::Done), Some(Act::Open));
}

#[test]
fn who_says_no_can_try_again_or_have_it_without_permission() {
    let (mut setup, _) = Setup::new(Job::Install, true);
    assert!(!setup.offers_mine());
    assert_eq!(setup.ended(Ended::Refused), None);
    assert!(setup.offers_mine());
    assert_eq!(setup.press(Press::ForMe), Some(Act::Install { for_me: true }));
    assert_eq!(setup.step, Step::Working);
    setup.ended(Ended::Open);
    assert_eq!(setup.step, Step::Stopped(Ended::Open));
    assert!(!setup.offers_mine(), "that is not the reason");
    assert_eq!(setup.press(Press::Go), Some(FOR_ALL));
}

#[test]
fn there_are_never_two_copies() {
    let (mut setup, _) = Setup::new(Job::Install, false);
    setup.ended(Ended::Refused);
    assert!(!setup.offers_mine());
    assert_eq!(setup.press(Press::ForMe), None);
}

#[test]
fn taking_it_out_is_asked_first() {
    let (mut setup, first) = Setup::new(Job::Remove, false);
    assert_eq!((first, &setup.step), (None, &Step::Asks));
    assert_eq!(setup.press(Press::Open), Some(Act::Open));
    assert_eq!(setup.press(Press::Go), Some(Act::Remove));
    // a copy outside of the folder goes on
    assert_eq!(setup.ended(Ended::Done), Some(Act::Close));
    setup.ended(Ended::Failed);
    assert_eq!(setup.press(Press::Go), Some(Act::Remove));
}

#[test]
fn each_end_says_why() {
    for code in 0..6 {
        let ended = Ended::from(Some(code));
        assert_eq!(ended as u32, code);
        assert_eq!(ended.why().is_empty(), ended == Ended::Done);
    }
    assert_eq!(Ended::from(Some(0xC000_0005)), Ended::Failed);
    assert_eq!(Ended::from(None), Ended::Failed);
}
