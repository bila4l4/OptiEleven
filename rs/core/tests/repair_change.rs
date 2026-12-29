//! The repairs of Windows for real. Only on GitHub runners: they change the PC of who runs them.

use std::net::IpAddr;

use optieleven_core::network::{adapters, dns};
use optieleven_core::real::RealSystem;
use optieleven_core::repair::person::pictures;
use optieleven_core::repair::run::{run, set_all_aside, set_aside};
use optieleven_core::repair::{Ending, Going, Repair};
use optieleven_core::system::System;

/// `--include-ignored` typed on a normal PC must not change it.
fn only_on_a_runner() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"), "changes Windows");
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn a_folder_goes_aside_and_the_one_of_before_goes() {
    only_on_a_runner();
    let all = tempfile::tempdir().unwrap();
    let folder = all.path().join("Store");
    let old = all.path().join("Store.old");
    for (round, text) in ["one", "two"].into_iter().enumerate() {
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), text).unwrap();
        set_aside(&folder).unwrap();
        assert!(!folder.exists(), "{round}");
        assert_eq!(std::fs::read_to_string(old.join("a.txt")).unwrap(), text);
    }
    assert_eq!(std::fs::read_dir(all.path()).unwrap().count(), 1);
    // nothing to do is not a problem
    set_aside(&folder).unwrap();
}

#[test]
#[ignore = "moves folders: only on GitHub runners"]
fn a_folder_that_windows_takes_again_is_tried_again_and_the_other_only_once() {
    only_on_a_runner();
    let all = tempfile::tempdir().unwrap();
    let folders = [all.path().join("free"), all.path().join("busy")];
    for folder in &folders {
        std::fs::create_dir(folder).unwrap();
        std::fs::write(folder.join("first"), "").unwrap();
    }
    let mut busy = Some(std::fs::File::open(folders[1].join("first")).unwrap());
    let mut times = 0;
    let done = set_all_aside(&folders, &mut || {
        times += 1;
        if times == 3 {
            busy = None;
        }
        if times == 2 {
            // Windows makes a new one meanwhile
            std::fs::create_dir(&folders[0]).unwrap();
        }
    });
    assert!(done);
    assert_eq!(times, 3);
    assert!(all.path().join(r"free.old\first").exists(), "the good copy is still the first one");
    assert!(all.path().join(r"busy.old\first").exists());
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn windows_looks_at_its_disk_and_says_how_far_it_is() {
    only_on_a_runner();
    let mut all: Vec<Going> = Vec::new();
    let ending = run(Repair::Disk, &mut |going| all.push(going)).unwrap();
    println!("{ending:?}: {all:?}");
    assert!(matches!(ending, Ending::Nothing | Ending::Fixed));
    assert!(all.iter().any(|going| going.percent > 0), "it says nothing while it works");
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn windows_update_begins_again() {
    only_on_a_runner();
    let folder = std::path::Path::new(r"C:\Windows\SoftwareDistribution");
    assert_eq!(run(Repair::Updates, &mut |_| {}).unwrap(), Ending::Done);
    assert!(folder.with_extension("old").exists());
    assert_eq!(run(Repair::Names, &mut |_| {}).unwrap(), Ending::Done);
}

#[test]
#[ignore = "changes Windows: only on GitHub runners"]
fn the_dns_changes_and_goes_back() {
    only_on_a_runner();
    let first = || adapters().into_iter().next().expect("the runner is connected");
    let before = first();
    let own = || first().own;
    let google: Vec<IpAddr> = dns::Dns::Google.servers();
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    sys.set_dns(&before.guid, &google).unwrap();
    let changed = own();
    sys.set_dns(&before.guid, &before.own).unwrap();
    assert!(changed.contains(&google[0]), "{changed:?}");
    assert_eq!(own(), before.own);
}

#[test]
fn finds_the_pictures_of_the_icons() {
    let all = tempfile::tempdir().unwrap();
    let folder = all.path().join(r"Microsoft\Windows\Explorer");
    std::fs::create_dir_all(&folder).unwrap();
    for name in ["iconcache_16.db", "IconCache_idx.db", "thumbcache_16.db", "iconcache_16.txt"] {
        std::fs::write(folder.join(name), "").unwrap();
    }
    std::fs::write(all.path().join("IconCache.db"), "").unwrap();
    assert_eq!(pictures(all.path()).len(), 3);
}
