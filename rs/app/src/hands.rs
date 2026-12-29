//! What the pages of the tools ask to Windows that needs no administrator. Each thing in its own thread: none waits for another.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::thread::spawn;
use std::time::{Duration, Instant};

use optieleven_core::clean::{Junk, Side};
use optieleven_core::disk::same::{Found, largest};
use optieleven_core::disk::{Drive, Going, Tree};
use optieleven_core::opening::Opens;
use optieleven_core::programs::Programs;
use optieleven_core::programs::copies::{Back, Copy};
use optieleven_core::programs::run::{Ended, How};
use optieleven_core::programs::winget::{Outcome, Update, Why};
use optieleven_core::system::Error;

use crate::clean::CleanMessage;
use crate::icon::Icon;
use crate::programs::{Installed, ProgramMessage, ProgramWork};
use crate::space::{LARGE, SpaceMessage, Thing, Where, really};
use crate::state::Message;
use crate::worker::Say;

/// How often a long work says how it goes.
const PACE: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq)]
pub enum HandOrder {
    /// The programs that open with Windows.
    Openings,
    /// How much there is to clean.
    Measure,
    /// Deletes what is of the person.
    Clean(Vec<Junk>),
    Drives,
    /// What takes the space there.
    Look {
        look: u32,
        place: Where,
    },
    StopLook,
    /// The files that are the same.
    Same {
        look: u32,
        tree: Arc<Tree>,
    },
    /// To the bin. `groups`: one of each always stays.
    Recycle {
        things: Vec<Thing>,
        groups: Vec<Vec<Found>>,
    },
    /// That file, in the Explorer.
    Show(PathBuf),
    Program(ProgramWork),
}

/// One that opens with Windows, with its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    pub opens: Opens,
    pub icon: Option<Icon>,
}

/// What Windows does, or a made-up one.
pub trait Hands: Send + Sync + 'static {
    fn openings(&self) -> Vec<Opening>;
    /// Says each one when it is known.
    fn measure(&self, measured: &(dyn Fn(Junk, Option<u64>) + Sync));
    fn clean(&self, junk: Junk, gone: &mut dyn FnMut(u64)) -> Result<(), String>;
    fn drives(&self) -> Vec<Drive>;
    /// `None`: it was stopped.
    fn look(&self, place: &Where, going: &Going) -> Option<Tree>;
    fn same(&self, tree: &Tree, going: &Going) -> Option<Vec<Vec<Found>>>;
    /// It has not changed since it was looked at.
    fn is_still(&self, file: &Found) -> bool;
    fn recycle(&self, path: &Path) -> Result<(), String>;
    fn show(&self, path: &Path);
    /// The programs of this person, and the work that needs no rights.
    fn programs(&self) -> &dyn Programs;
    fn installed(&self) -> Vec<Installed>;
    /// The ones that the administrator program made too.
    fn copies(&self) -> Vec<(Side, Copy)>;
    fn has(&self) -> Result<Vec<String>, String>;
    fn updates(&self) -> Result<Vec<Update>, String>;
    fn remove_app(&self, package: &str) -> Result<(), String>;
}

/// It ends when the window drops the sender.
pub fn start<H: Hands>(open: impl FnOnce() -> H + Send + 'static, say: Say) -> Sender<HandOrder> {
    let (orders, received) = channel();
    spawn(move || {
        let hands = Arc::new(open());
        let mut going = Arc::new(Going::default());
        for order in received {
            let (hands, say) = (hands.clone(), say.clone());
            // only one look at a time
            if matches!(
                order,
                HandOrder::Look { .. } | HandOrder::StopLook | HandOrder::Same { .. }
            ) {
                going.stop.store(true, Relaxed);
                going = Arc::new(Going::default());
            }
            let going = going.clone();
            spawn(move || match order {
                HandOrder::Openings => say(Message::Openings(hands.openings())),
                HandOrder::Measure => {
                    let say = |message| say(Message::Clean(message));
                    hands.measure(&|junk, bytes| say(CleanMessage::Measured(junk, bytes)));
                }
                HandOrder::Clean(all) => {
                    let say = |message| say(Message::Clean(message));
                    for junk in all {
                        let mut last = Instant::now();
                        let mut freed = 0;
                        let result = hands.clean(junk, &mut |bytes| {
                            freed = bytes;
                            // there can be thousands of files
                            if last.elapsed() > PACE {
                                last = Instant::now();
                                say(CleanMessage::Freed(junk, Side::Person, bytes));
                            }
                        });
                        say(CleanMessage::Freed(junk, Side::Person, freed));
                        say(CleanMessage::Ended(junk, result.err()));
                    }
                    say(CleanMessage::SideEnded(Side::Person, None));
                }
                HandOrder::Drives => say(Message::Space(SpaceMessage::Drives(hands.drives()))),
                HandOrder::Look { look, place } => {
                    let told = |going: &Going| SpaceMessage::Going {
                        look,
                        files: going.files.load(Relaxed),
                        bytes: going.bytes.load(Relaxed),
                    };
                    if let Some(tree) = telling(&going, told, &say, || hands.look(&place, &going)) {
                        // some more than what is shown: when one goes, another comes
                        let large = largest(&tree, LARGE * 3);
                        let tree = Arc::new(tree);
                        say(Message::Space(SpaceMessage::Looked { look, tree, large }));
                    }
                }
                HandOrder::StopLook => {}
                HandOrder::Same { look, tree } => {
                    let told = |going: &Going| SpaceMessage::SameGoing {
                        look,
                        bytes: going.bytes.load(Relaxed),
                    };
                    let found = telling(&going, told, &say, || hands.same(&tree, &going));
                    // the window has to be the only one that has it, to change it without a copy
                    drop(tree);
                    if let Some(groups) = found {
                        say(Message::Space(SpaceMessage::Same { look, groups }));
                    }
                }
                HandOrder::Recycle { things, groups } => {
                    let say = |message| say(Message::Space(message));
                    let (go, stay) = really(things, &groups, &|file| hands.is_still(file));
                    for (thing, why) in stay {
                        say(SpaceMessage::Recycled(thing, Some(why.into())));
                    }
                    for thing in go {
                        let problem = hands.recycle(thing.path()).err();
                        say(SpaceMessage::Recycled(thing, problem));
                    }
                    say(SpaceMessage::RecycleEnded);
                }
                HandOrder::Show(path) => hands.show(&path),
                HandOrder::Program(work) => {
                    let say = |message| say(Message::Programs(message));
                    if let Some(message) = of_programs(&*hands, work, &say) {
                        say(message);
                    }
                }
            });
        }
    });
    orders
}

pub fn of_programs(
    hands: &dyn Hands,
    work: ProgramWork,
    say: &dyn Fn(ProgramMessage),
) -> Option<ProgramMessage> {
    let programs = hands.programs();
    let ended = |copy: String, ended: Result<Back, Error>| {
        let problem = match ended {
            Ok(back) => (!back.stay.is_empty()).then(|| back.stay.join("\n")),
            Err(e) => Some(e.message),
        };
        Some(ProgramMessage::CopyEnded(copy, problem))
    };
    match work {
        ProgramWork::Installed => Some(ProgramMessage::Listed(hands.installed())),
        ProgramWork::Copies => Some(ProgramMessage::Copied(hands.copies())),
        ProgramWork::Has => Some(ProgramMessage::Has(hands.has())),
        ProgramWork::Updates => Some(ProgramMessage::Updates(hands.updates())),
        ProgramWork::Change { change, id } => {
            let problem = match programs.change(change, &id) {
                Outcome::Failed(why) => Some(why.text()),
                Outcome::AsPerson => Some(Why::Policy.text()),
                Outcome::Done | Outcome::Already | Outcome::Reboot => None,
            };
            Some(ProgramMessage::Changed(id, problem))
        }
        ProgramWork::Learn(program) => {
            let how = [How::Alone, How::ItsWindow];
            let how = how.into_iter().find(|how| programs.can(&program, *how));
            Some(ProgramMessage::Learned(Box::new(programs.facts(&program)), how))
        }
        ProgramWork::Uninstall { program, how } => {
            let ended = programs.uninstall(&program, how).map_err(|e| e.message);
            Some(ProgramMessage::Uninstalled(ended))
        }
        ProgramWork::Look { program, facts } => {
            Some(ProgramMessage::Looked(programs.find(&program, &facts)))
        }
        ProgramWork::Take { name, left, facts } => {
            let taken = programs.take(&name, &left, &facts, &mut |_| {});
            for at in taken.gone {
                say(ProgramMessage::Took(at, None));
            }
            for (at, why) in taken.stay {
                say(ProgramMessage::Took(at, Some(why)));
            }
            Some(ProgramMessage::TakeEnded)
        }
        ProgramWork::RemoveApp(package) => {
            let ended = hands.remove_app(&package);
            let ended = ended.map(|()| Ended { gone: true, reboot: false });
            Some(ProgramMessage::Uninstalled(ended))
        }
        ProgramWork::PutBack(copy) => {
            let back = programs.put_back(&copy);
            ended(copy, back)
        }
        ProgramWork::Forget(copy) => {
            let back = programs.forget(&copy).map(|()| Back::default());
            ended(copy, back)
        }
    }
}

/// Does the work and, meanwhile, says how it goes.
fn telling<T>(
    going: &Going,
    told: impl Fn(&Going) -> SpaceMessage + Sync,
    say: &Say,
    work: impl FnOnce() -> T,
) -> T {
    let ended = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !ended.load(Relaxed) {
                std::thread::park_timeout(PACE);
                if !going.stop.load(Relaxed) && !ended.load(Relaxed) {
                    say(Message::Space(told(going)));
                }
            }
        });
        let done = work();
        ended.store(true, Relaxed);
        done
    })
}
