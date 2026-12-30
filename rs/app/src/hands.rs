//! What the pages of the tools ask to Windows that needs no administrator. Each thing in its own thread: none waits for another.

use std::cell::RefCell;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::spawn;
use std::time::{Duration, Instant};

use optieleven_core::clean::{Junk, Side};
use optieleven_core::disk::same::{Found, largest};
use optieleven_core::disk::{Drive, Going, Tree};
use optieleven_core::files::answer::Defender;
use optieleven_core::fps::Measure;
use optieleven_core::live::Seen;
use optieleven_core::meter::Pulse;
use optieleven_core::network::Adapter;
use optieleven_core::network::dns::Dns;
use optieleven_core::network::lag::stretch;
use optieleven_core::opening::Opens;
use optieleven_core::programs::Programs;
use optieleven_core::programs::copies::{Back, Copy};
use optieleven_core::programs::run::{Ended, How};
use optieleven_core::programs::winget::{Outcome, Update, Why};
use optieleven_core::repair::battery::Battery;
use optieleven_core::repair::crashes::Report;
use optieleven_core::repair::{Ending, Repair};
use optieleven_core::session::Kept;
use optieleven_core::session::person::{Closed, Mine, Running};
use optieleven_core::sheet::Sheet;
use optieleven_core::system::Error;
use optieleven_core::tools::defaults::{App, Apps, Kept as KeptApps, Kind};
use optieleven_core::tools::popups::{Blocked, Notes};
use optieleven_core::tools::toolbox::Tool;

use crate::boost::{BoostMessage, BoostWork, Running as OpenOne};
use crate::clean::CleanMessage;
use crate::home::HomeMessage;
use crate::icon::Icon;
use crate::play::{PlayMessage, PlayWork};
use crate::profile::{ProfileMessage, ProfileWork};
use crate::programs::{Installed, ProgramMessage, ProgramWork};
use crate::repair::{Beat, RepairMessage, RepairWork};
use crate::sheet::{SheetMessage, SheetWork};
use crate::space::{LARGE, SpaceMessage, Thing, Where, really};
use crate::speed::Speed;
use crate::spots::Spot;
use crate::state::Message;
use crate::tools::{ToolMessage, ToolWork};
use crate::tray::{TrayMessage, TrayWork};
use crate::updates::{Around, UpdateMessage, UpdateWork};
use crate::worker::Say;

/// How often a long work says how it goes.
const PACE: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq)]
pub enum HandOrder {
    /// To copy what was changed.
    CopyHistory(String),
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
    Repair(RepairWork),
    Tools(ToolWork),
    Boost(BoostWork),
    Play(PlayWork),
    /// How the PC is, again and again until it is told that nobody looks.
    Pulse(bool),
    Profile(ProfileWork),
    Sheet(SheetWork),
    Tray(TrayWork),
    Update(UpdateWork),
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
    /// The downloads that nobody touches.
    fn forgotten(&self, tree: &Tree) -> Vec<Found>;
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
    /// One of the repairs that are of the person.
    fn repair(&self, repair: Repair) -> Result<Ending, String>;
    fn battery(&self) -> Option<Battery>;
    /// The ones in use, and the servers of names that the person had before.
    fn adapters(&self) -> (Vec<Adapter>, Vec<IpAddr>);
    /// In milliseconds.
    fn ping(&self, to: IpAddr) -> Option<f64>;
    fn dns_time(&self, server: IpAddr) -> Option<f64>;
    /// `Ok(None)`: it was stopped.
    fn speed(&self, stop: &AtomicBool, say: &dyn Fn(Speed)) -> Result<Option<Speed>, String>;
    fn crashes(&self) -> Option<Report>;
    /// What the PC is made of.
    fn sheet(&self) -> Sheet;
    /// The icon next to the clock opens with Windows.
    fn starts(&self) -> bool;
    fn set_start(&self, on: bool);
    /// The small window, or the whole one.
    fn open_window(&self, small: bool);
    /// The whole one, there.
    fn open_at(&self, spot: Spot);
    /// The programs that the person has open.
    fn open_programs(&self) -> Vec<OpenOne>;
    /// As its X does, or without waiting for it. Says if it is gone.
    fn close_program(&self, program: &Path, wait: bool) -> bool;
    fn quick_scan(&self, stop: &AtomicBool) -> Defender;
    fn copy(&self, text: &str) -> bool;
    fn reliability(&self);
    /// The programs that a session can close, and the session that was left on.
    fn session(&self) -> (Vec<Running>, Option<Mine>, Option<Kept>);
    /// Closes those and says what it gave.
    fn close(&self, apps: &[&'static str]) -> Result<Mine, String>;
    /// Says the ones that did not open.
    fn open_again(&self, apps: &[Closed]) -> Vec<String>;
    /// In bytes.
    fn free(&self) -> u64;
    /// The newest first.
    fn measures(&self) -> Vec<Measure>;
    fn keep(&self, all: &[Measure]);
    /// Until it is told to stop.
    fn watch(&self, stop: &AtomicBool) -> Seen;
    fn sound(&self, starts: bool);
    /// Says how the PC is until it is told to stop.
    fn pulse(&self, stop: &AtomicBool, say: &dyn Fn(Pulse));
    /// The name of the file. `None`: the person closed the window that asks for it.
    fn save_profile(&self, ids: &[String]) -> Option<Result<String, String>>;
    fn load_profile(&self) -> Option<Result<Vec<String>, String>>;
    /// The installer of these programs for another PC. The same answer as `save_profile`.
    fn save_apps(&self, ids: &[String]) -> Option<Result<String, String>>;
    fn open_folder(&self);
    /// How this copy of OptiEleven is.
    fn around(&self) -> Around;
    /// The newest version, if it is newer than this one.
    fn newest(&self) -> Result<Option<String>, String>;
    fn set_updates(&self, on: bool);
    /// Downloads the installer of the newest version and opens it.
    fn installer(&self, say: &dyn Fn(u8)) -> Result<(), String>;
    fn close_window(&self);
    /// The tools of Windows that are there.
    fn tools(&self) -> Vec<Tool>;
    /// Says if Windows opened it.
    fn open_tool(&self, tool: Tool) -> bool;
    /// Where the icon writes what it notes.
    fn notes(&self) -> Option<&Path>;
    /// The app that opens each thing.
    fn apps(&self) -> Apps;
    fn has_app(&self, app: &App) -> bool;
    fn choose_app(&self, kind: Kind, app: Option<&App>);
    /// The icon next to the clock, if it is not there.
    fn wake_icon(&self);
    /// What the person chose is written: it reads it again.
    fn tell_icon(&self);
}

/// It ends when the window drops the sender.
pub fn start<H: Hands>(open: impl FnOnce() -> H + Send + 'static, say: Say) -> Sender<HandOrder> {
    let (orders, received) = channel();
    spawn(move || {
        let hands = Arc::new(open());
        let mut going = Arc::new(Going::default());
        let mut watch = Arc::new(AtomicBool::new(false));
        let mut test = Arc::new(AtomicBool::new(false));
        let mut game = Arc::new(AtomicBool::new(false));
        let mut pulse = Arc::new(AtomicBool::new(false));
        let mut tools = Arc::new(AtomicBool::new(false));
        let mut open = Arc::new(AtomicBool::new(false));
        let mut scan = Arc::new(AtomicBool::new(false));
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
            let which = match &order {
                HandOrder::Repair(RepairWork::Watch { .. } | RepairWork::Rest) => Some(&mut watch),
                HandOrder::Repair(RepairWork::Speed | RepairWork::StopSpeed) => Some(&mut test),
                HandOrder::Play(PlayWork::Watch | PlayWork::Rest(_)) => Some(&mut game),
                HandOrder::Pulse(_) => Some(&mut pulse),
                HandOrder::Boost(BoostWork::Programs | BoostWork::Rest) => Some(&mut open),
                HandOrder::Boost(BoostWork::Scan | BoostWork::StopScan) => Some(&mut scan),
                HandOrder::Tools(
                    ToolWork::Popups
                    | ToolWork::Defaults { .. }
                    | ToolWork::Rest
                    | ToolWork::ForgetPopups
                    | ToolWork::ForgetDefaults,
                ) => Some(&mut tools),
                _ => None,
            };
            // the one of before ends, and the new one has its own
            let stop = which.map_or_else(Arc::default, |which| {
                which.store(true, Relaxed);
                *which = Arc::default();
                which.clone()
            });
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
                        let old = hands.forgotten(&tree);
                        let tree = Arc::new(tree);
                        say(Message::Space(SpaceMessage::Looked { look, tree, large, old }));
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
                HandOrder::Repair(work) => {
                    of_repairs(&*hands, work, &stop, &|message| say(Message::Repair(message)));
                }
                HandOrder::Tools(work) => {
                    of_tools(&*hands, work, &stop, &|message| say(Message::Tools(message)));
                }
                HandOrder::Boost(work) => {
                    of_boost(&*hands, work, &stop, &|message| say(Message::Boost(message)));
                }
                HandOrder::Profile(work) => {
                    let message = match work {
                        ProfileWork::Save(ids) => {
                            hands.save_profile(&ids).map(ProfileMessage::Saved)
                        }
                        ProfileWork::Load => hands.load_profile().map(ProfileMessage::Loaded),
                        ProfileWork::Folder => {
                            hands.open_folder();
                            None
                        }
                    };
                    message.into_iter().for_each(|message| say(Message::Profile(message)));
                }
                HandOrder::Update(work) => update(&*hands, work, &say),
                HandOrder::Tray(work) => {
                    match work {
                        TrayWork::Look => {}
                        TrayWork::Start(on) => hands.set_start(on),
                        TrayWork::Small | TrayWork::Whole => {
                            return hands.open_window(work == TrayWork::Small);
                        }
                        TrayWork::At(spot) => return hands.open_at(spot),
                    }
                    say(Message::Tray(TrayMessage::Starts(hands.starts())));
                }
                HandOrder::CopyHistory(text) => {
                    say(Message::HistoryCopied(hands.copy(&text)));
                }
                HandOrder::Sheet(work) => say(Message::Sheet(match work {
                    SheetWork::Read => SheetMessage::Read(Box::new(hands.sheet())),
                    SheetWork::Copy(text) => SheetMessage::Copied(hands.copy(&text)),
                })),
                HandOrder::Pulse(false) => {}
                HandOrder::Pulse(true) => {
                    let shown = RefCell::new(None);
                    hands.pulse(&stop, &|pulse| {
                        let is_new = !shown.borrow().as_ref().is_some_and(|it| pulse.is_like(it));
                        if is_new {
                            shown.replace(Some(pulse.clone()));
                            say(Message::Home(HomeMessage::Now(pulse)));
                        }
                    });
                }
                HandOrder::Play(work) => {
                    if let Some(message) = of_play(&*hands, work, &stop) {
                        say(Message::Play(message));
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
        ProgramWork::Carry(ids) => Some(ProgramMessage::Carried(hands.save_apps(&ids))),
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

fn of_play(hands: &dyn Hands, work: PlayWork, stop: &AtomicBool) -> Option<PlayMessage> {
    Some(match work {
        PlayWork::Look => {
            let (running, mine, kept) = hands.session();
            PlayMessage::Looked { running, mine, kept }
        }
        PlayWork::Close(apps) => PlayMessage::Closed(hands.close(&apps)),
        PlayWork::OpenAgain(apps) => PlayMessage::Opened(hands.open_again(&apps)),
        PlayWork::Free => PlayMessage::Freed(hands.free()),
        PlayWork::Measures => PlayMessage::Measures(hands.measures()),
        PlayWork::Watch => {
            hands.sound(true);
            PlayMessage::Watched(Box::new(hands.watch(stop)))
        }
        PlayWork::Rest(ended) => {
            if ended {
                hands.sound(false);
            }
            return None;
        }
        PlayWork::Keep(all) => {
            hands.keep(&all);
            return None;
        }
    })
}

/// Who answers on the Internet to the signals.
const INTERNET: IpAddr = IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1));

/// How often the page looks at what the icon noted.
const LOOKS: Duration = Duration::from_secs(2);

/// Says what there is each time that it changes, until it is told to stop.
fn while_it_changes<T: PartialEq>(stop: &AtomicBool, read: impl Fn() -> T, say: impl Fn(&T)) {
    let mut last = None;
    loop {
        let new = {
            let _one = files_of_tools();
            // the one that stopped it is going to delete the file, and has to be the last one that touches it
            if stop.load(Relaxed) {
                return;
            }
            read()
        };
        if last.as_ref() != Some(&new) {
            say(&new);
            last = Some(new);
        }
        std::thread::sleep(LOOKS);
    }
}

/// Two threads that read a file, change it and write it would lose the change of one.
fn files_of_tools() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn of_boost(hands: &dyn Hands, work: BoostWork, stop: &AtomicBool, say: &dyn Fn(BoostMessage)) {
    match work {
        BoostWork::Programs => {
            let look = || hands.open_programs();
            while_it_changes(stop, look, |all| say(BoostMessage::Programs(all.clone())));
        }
        BoostWork::Rest | BoostWork::StopScan => {}
        BoostWork::Close(program) => {
            let gone = hands.close_program(&program, true);
            say(BoostMessage::Closed(program, gone));
        }
        BoostWork::End(program) => {
            let gone = hands.close_program(&program, false);
            say(BoostMessage::Closed(program, gone));
        }
        BoostWork::Scan => {
            let answer = hands.quick_scan(stop);
            if !stop.load(Relaxed) {
                say(BoostMessage::Scanned(answer));
            }
        }
    }
}

fn of_tools(hands: &dyn Hands, work: ToolWork, stop: &AtomicBool, say: &dyn Fn(ToolMessage)) {
    let folder = hands.notes();
    let popups = || folder.map_or_else(Default::default, |at| (Notes::load(at), Blocked::load(at)));
    let defaults = |keeps: bool| {
        let now = hands.apps();
        let Some(folder) = folder.filter(|_| keeps) else { return (now, Apps::new()) };
        let mut kept = KeptApps::load(folder);
        let old = kept.clone();
        kept.look(&now, &|app| hands.has_app(app));
        if kept != old {
            let _ = kept.save(folder);
        }
        (now, kept.before)
    };
    let say_popups = |(notes, blocked)| say(ToolMessage::Popups(notes, blocked));
    let say_defaults = |(now, before)| say(ToolMessage::Defaults(now, before));
    match work {
        ToolWork::There => say(ToolMessage::There(hands.tools())),
        ToolWork::Open(tool) => {
            if !hands.open_tool(tool) {
                say(ToolMessage::Failed(tool));
            }
        }
        ToolWork::Popups => while_it_changes(stop, popups, |seen| say_popups(seen.clone())),
        ToolWork::Defaults { keeps } => {
            while_it_changes(stop, || defaults(keeps), |apps| say_defaults(apps.clone()));
        }
        ToolWork::Rest => {}
        ToolWork::Block(key, block) => {
            let one = files_of_tools();
            if let Some(folder) = folder {
                let mut blocked = Blocked::load(folder);
                blocked.set(&key, block);
                let _ = blocked.save(folder);
            }
            // what is really written, also when it could not be
            say_popups(popups());
            drop(one);
            hands.tell_icon();
        }
        ToolWork::Accept(kind) => {
            let _one = files_of_tools();
            if let Some(folder) = folder {
                let mut kept = KeptApps::load(folder);
                kept.accept(kind);
                let _ = kept.save(folder);
            }
            say_defaults(defaults(true));
        }
        ToolWork::Choose(kind, app) => hands.choose_app(kind, app.as_ref()),
        ToolWork::ForgetPopups => {
            let _one = files_of_tools();
            if let Some(folder) = folder {
                Notes::forget(folder);
                Blocked::forget(folder);
            }
        }
        ToolWork::ForgetDefaults => {
            let _one = files_of_tools();
            if let Some(folder) = folder {
                KeptApps::forget(folder);
            }
        }
        ToolWork::Wake => hands.wake_icon(),
    }
}

fn of_repairs(
    hands: &dyn Hands,
    work: RepairWork,
    stop: &AtomicBool,
    say: &(dyn Fn(RepairMessage) + Sync),
) {
    let both = |router: Option<IpAddr>| {
        std::thread::scope(|scope| {
            let first = scope.spawn(|| router.and_then(|router| hands.ping(router)));
            let internet = hands.ping(INTERNET);
            Beat { router: first.join().unwrap_or(None), internet }
        })
    };
    match work {
        RepairWork::Repair(repair) => say(RepairMessage::Ended(repair, hands.repair(repair))),
        RepairWork::Battery => say(RepairMessage::Battery(hands.battery())),
        RepairWork::Adapters => {
            let (adapters, had) = hands.adapters();
            say(RepairMessage::Adapters(adapters, had));
        }
        RepairWork::Watch { watch, router } => {
            while !stop.load(Relaxed) {
                let start = Instant::now();
                let beat = both(router);
                say(RepairMessage::Beat(watch, beat));
                std::thread::sleep(Duration::from_secs(1).saturating_sub(start.elapsed()));
            }
        }
        RepairWork::Rest | RepairWork::StopSpeed => {}
        RepairWork::DnsTimes(own) => {
            for dns in Dns::ALL {
                // the ones of the router are only known while they are in use
                let servers = if dns == Dns::Auto { own.clone() } else { dns.servers() };
                let first = servers.into_iter().find(IpAddr::is_ipv4);
                say(RepairMessage::DnsTime(dns, first.and_then(|server| hands.dns_time(server))));
            }
        }
        RepairWork::Lag { router } => {
            const ALL: Duration = Duration::from_secs(20);
            const EACH: Duration = Duration::from_millis(200);
            let (mut first, mut second) = (Vec::new(), Vec::new());
            let start = Instant::now();
            while start.elapsed() < ALL {
                let begin = Instant::now();
                say(RepairMessage::LagGoing((ALL - start.elapsed()).as_secs_f64().ceil() as u8));
                let beat = both(router);
                if router.is_some() {
                    first.push(beat.router);
                }
                second.push(beat.internet);
                std::thread::sleep(EACH.saturating_sub(begin.elapsed()));
            }
            say(RepairMessage::LagEnded(stretch(&first), stretch(&second)));
        }
        RepairWork::Speed => match hands.speed(stop, &|speed| say(RepairMessage::Speed(speed))) {
            Ok(Some(speed)) => say(RepairMessage::SpeedEnded(Ok(speed))),
            Ok(None) => {}
            Err(why) => say(RepairMessage::SpeedEnded(Err(why))),
        },
        RepairWork::Crashes => say(RepairMessage::Crashes(hands.crashes())),
        RepairWork::Copy(text) => say(RepairMessage::Copied(hands.copy(&text))),
        RepairWork::Reliability => hands.reliability(),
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

fn update(hands: &dyn Hands, work: UpdateWork, say: &Say) {
    let tell = |message| say(Message::Updates(message));
    match work {
        UpdateWork::LookAround => tell(UpdateMessage::Around(hands.around())),
        UpdateWork::Look { by_person } => {
            tell(UpdateMessage::Found { by_person, newest: hands.newest() });
        }
        UpdateWork::Enabled(on) => hands.set_updates(on),
        UpdateWork::Installer => {
            match hands.installer(&|percent| tell(UpdateMessage::Percent(percent))) {
                Ok(()) => hands.close_window(),
                Err(why) => tell(UpdateMessage::Failed(why)),
            }
        }
        UpdateWork::Close => hands.close_window(),
    }
}
