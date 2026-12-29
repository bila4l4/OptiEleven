//! Everything that the changes need, from the folders of this PC.

use std::sync::Arc;

use optieleven_core::catalog;
use optieleven_core::clean::Side;
use optieleven_core::folders::{Folders, open_data};
use optieleven_core::history::History;
use optieleven_core::pipe::this_account;
use optieleven_core::programs::RealPrograms;
use optieleven_core::real::RealSystem;
use optieleven_core::secure::open_secure_from;
use optieleven_core::session;
use optieleven_core::special::special;
use optieleven_core::system::Result;
use optieleven_core::time;

use crate::work::Work;

/// `person`: the account of who asks, which can be another one than the administrator's. With it goes what the person should
/// know about the folder of the undo copies.
pub fn open(person: String) -> Result<(Work<RealSystem>, Option<String>)> {
    let folders = Folders::of_this_pc()?;
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    let other_account = this_account()? != person;
    sys.person = person;
    let secure = open_secure_from(&mut sys, &folders.secure, Some(&folders.old_secure()))?;
    let data = open_data(&folders.data)?;
    let mut store = secure.store()?;
    store.lost = store.lost.or(data.old);
    let notes = [secure.note, store.note().map(str::to_string), store.lost.clone(), data.note];
    let notes: Vec<String> = notes.into_iter().flatten().collect();
    let work = Work {
        sys,
        store,
        history: History::open(&folders.data.join("history.jsonl"), &[]),
        catalog: catalog::built_in().tweaks,
        other_account,
        programs: Box::new(RealPrograms {
            side: Side::Windows,
            copies: folders.secure.join("uninstall"),
        }),
        left: None,
        names: folders.secure.join("dns.json"),
        session: folders.secure.join(session::FILE),
        stop: Arc::default(),
        specials: special,
        today: || time::now()[..10].into(),
        waiting: None,
        without_point: false,
    };
    Ok((work, (!notes.is_empty()).then(|| notes.join("\n"))))
}
