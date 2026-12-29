//! The state of the page of the programs: to install them, to bring them up to date, and to take them away whole.

use std::collections::{BTreeMap, BTreeSet};

use optieleven_core::clean::Side;
use optieleven_core::link::{Event, Request};
use optieleven_core::programs::copies::Copy;
use optieleven_core::programs::installed::{Program, Root};
use optieleven_core::programs::left::{Facts, Left, Sure};
use optieleven_core::programs::list::{self, App, GROUPS};
use optieleven_core::programs::run::{Ended, How};
use optieleven_core::programs::winget::Update;
use optieleven_core::programs::{Change, app_id, app_of, copy_id, copy_of};

use crate::games::plain;
use crate::icon::Icon;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgramTab {
    #[default]
    Install,
    Update,
    Remove,
}

impl ProgramTab {
    pub const ALL: [Self; 3] = [Self::Install, Self::Update, Self::Remove];

    pub fn name(self) -> &'static str {
        match self {
            Self::Install => "Instalar",
            Self::Update => "Actualizar",
            Self::Remove => "Desinstalar",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Name,
    Size,
    Newest,
}

impl Sort {
    pub const ALL: [Self; 3] = [Self::Name, Self::Size, Self::Newest];

    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "Por nombre",
            Self::Size => "Los más grandes",
            Self::Newest => "Los más nuevos",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Program(Box<Program>),
    /// The whole name of its package.
    Store(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub maker: String,
    pub version: String,
    /// 0: it does not say.
    pub bytes: u64,
    /// `20261231`, or nothing.
    pub date: String,
    pub icon: Option<Icon>,
    pub origin: Origin,
}

/// Who does the work of the window, in its own thread.
#[derive(Clone, Debug, PartialEq)]
pub enum ProgramWork {
    Installed,
    Copies,
    /// What winget knows that is installed.
    Has,
    Updates,
    Change {
        change: Change,
        id: String,
    },
    /// What is known of it while it is there.
    Learn(Box<Program>),
    Uninstall {
        program: Box<Program>,
        how: How,
    },
    /// What it left, of the person.
    Look {
        program: Box<Program>,
        facts: Box<Facts>,
    },
    Take {
        name: String,
        left: Vec<Left>,
        facts: Box<Facts>,
    },
    RemoveApp(String),
    PutBack(String),
    Forget(String),
    /// An installer of these ones for another PC.
    Carry(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProgramOrder {
    Work(ProgramWork),
    /// To the administrator program: the id of what it is for.
    Ask(String, Request),
    /// Windows has to start again to end.
    Restart,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProgramMessage {
    Tab(ProgramTab),
    Search(String),
    /// One of the groups of the list, or all.
    Group(Option<usize>),
    Sort(Sort),
    Pick(String, bool),
    InstallPicked,
    /// The ones that this PC has.
    PickMine,
    PickNone,
    /// To make the installer for another PC.
    Carry,
    /// The name of its file, or why it could not be. `None`: the person closed the window that asks for it.
    Carried(Option<Result<String, String>>),
    Upgrade(String),
    UpgradeAll,
    /// Says that it goes, after the question.
    Uninstall(String),
    /// With its own window, when it could not alone.
    ItsWindow,
    ByForce,
    Tick(usize, bool),
    Take,
    Close,
    PutBack(String),
    Forget(String),

    Listed(Vec<Installed>),
    Copied(Vec<(Side, Copy)>),
    Has(Result<Vec<String>, String>),
    Updates(Result<Vec<Update>, String>),
    /// By the window, as the person.
    Changed(String, Option<String>),
    Learned(Box<Facts>, Option<How>),
    Uninstalled(Result<Ended, String>),
    Looked(Vec<Left>),
    Took(usize, Option<String>),
    TakeEnded,
    CopyEnded(String, Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Waiting,
    Doing,
    Done,
    Reboot,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Going {
    pub change: Change,
    pub progress: Progress,
    /// The window does it, because it cannot be done as an administrator.
    as_person: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Removing,
    Looking,
    /// It is still installed.
    Stays,
    Choosing,
    Taking,
    Ended,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub left: Left,
    pub side: Side,
    /// The place in the list of who found it.
    number: usize,
    pub picked: bool,
    pub gone: bool,
    pub problem: Option<String>,
}

/// One program that goes. Only one at a time.
#[derive(Clone, Debug)]
pub struct Removal {
    pub id: String,
    pub name: String,
    pub step: Step,
    /// How it was tried. `None`: by force, because nothing takes it away.
    pub how: Option<How>,
    pub items: Vec<Item>,
    pub problem: Option<String>,
    /// Others may need it.
    pub is_a_part: bool,
    origin: Origin,
    facts: Box<Facts>,
    as_person: bool,
    person: bool,
    windows: bool,
    /// The things of the person that are being taken away, by their place in the page.
    sent: Vec<usize>,
}

impl Removal {
    pub fn is_working(&self) -> bool {
        matches!(self.step, Step::Removing | Step::Looking | Step::Taking)
    }

    pub fn is_app(&self) -> bool {
        matches!(self.origin, Origin::Store(_))
    }

    pub fn picked(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| item.picked && !item.gone)
    }

    pub fn freed(&self) -> u64 {
        self.items.iter().filter(|item| item.gone).map(|item| item.left.bytes).sum()
    }

    /// The ones that are surely its, or not.
    pub fn of(&self, sure: Sure) -> impl Iterator<Item = (usize, &Item)> {
        self.items.iter().enumerate().filter(move |(_, item)| item.left.sure == sure)
    }

    fn add(&mut self, side: Side, all: impl IntoIterator<Item = Left>) {
        let first = self.items.iter().filter(|item| item.side == side).count();
        for (at, left) in all.into_iter().enumerate() {
            let picked = left.sure == Sure::Its && !self.is_a_part;
            let number = first + at;
            self.items.push(Item { left, side, number, picked, gone: false, problem: None });
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Programs {
    tab: ProgramTab,
    search: String,
    group: Option<usize>,
    sort: Sort,
    has: Option<Result<BTreeSet<String>, String>>,
    updates: Option<Result<Vec<Update>, String>>,
    picked: BTreeSet<String>,
    going: BTreeMap<String, Going>,
    installed: Option<Vec<Installed>>,
    copies: Vec<(Side, Copy)>,
    /// The copies that are being put back or deleted, and why it could not be.
    copying: BTreeMap<String, Option<String>>,
    removal: Option<Removal>,
    /// The installer for another PC is being made, or Windows is asking where to put it.
    carrying: bool,
}

static LOGOS: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/logos.rs"));

/// The picture of a program of the list.
pub fn logo(id: &str) -> Option<Icon> {
    let kept = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    let name: String = id.to_lowercase().chars().map(|c| if kept(c) { c } else { '_' }).collect();
    let at = LOGOS.binary_search_by(|(one, _)| (*one).cmp(&name)).ok()?;
    Some(LOGOS[at].1.into())
}

/// What the administrator program says of it is for this page.
pub fn is_of_programs(id: &str) -> bool {
    app_of(id).is_some() || copy_of(id).is_some() || id.starts_with("program|")
}

/// The first of the ones with the same name: the window cannot draw the same line twice.
fn only_once<T>(all: Vec<T>, name: impl Fn(&T) -> &String) -> Vec<T> {
    let mut seen = BTreeSet::new();
    all.into_iter().filter(|one| seen.insert(name(one).clone())).collect()
}

impl Programs {
    // ---------- what is drawn

    pub fn tab(&self) -> ProgramTab {
        self.tab
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn group(&self) -> Option<usize> {
        self.group
    }

    pub fn sort(&self) -> Sort {
        self.sort
    }

    pub fn removal(&self) -> Option<&Removal> {
        self.removal.as_ref()
    }

    pub fn copies(&self) -> &[(Side, Copy)] {
        &self.copies
    }

    /// `Some(None)`: it is being done. `Some(Some(why))`: it could not be.
    pub fn copying(&self, copy: &str) -> Option<&Option<String>> {
        self.copying.get(copy)
    }

    pub fn going(&self, id: &str) -> Option<&Going> {
        self.going.get(id)
    }

    /// `None`: not known yet.
    pub fn has(&self, id: &str) -> Option<bool> {
        self.has.as_ref()?.as_ref().ok().map(|all| all.contains(id))
    }

    /// Why nothing can be installed.
    pub fn problem(&self) -> Option<&str> {
        let has = self.has.as_ref().and_then(|has| has.as_ref().err());
        let updates = self.updates.as_ref().and_then(|updates| updates.as_ref().err());
        let of_tab = if self.tab == ProgramTab::Update { updates } else { has };
        of_tab.map(String::as_str)
    }

    pub fn updates(&self) -> Option<&[Update]> {
        self.updates.as_ref()?.as_ref().ok().map(Vec::as_slice)
    }

    pub fn is_carrying(&self) -> bool {
        self.carrying
    }

    pub fn is_picked(&self, id: &str) -> bool {
        self.picked.contains(id)
    }

    pub fn picked(&self) -> usize {
        self.picked.len()
    }

    /// The marked ones that this PC does not have. The others are only for another PC.
    pub fn to_install(&self) -> usize {
        self.picked.iter().filter(|id| self.has(id) != Some(true)).count()
    }

    /// The ones of the list that this PC has.
    pub fn mine(&self) -> impl Iterator<Item = &'static App> {
        list::all().filter(|app| self.has(app.id) == Some(true))
    }

    /// The marked ones in the order of the page.
    fn in_order(&self) -> impl Iterator<Item = &'static App> {
        list::all().filter(|app| self.picked.contains(app.id))
    }

    /// How many are left, of the ones that are being installed or brought up to date.
    pub fn left(&self) -> usize {
        let is_left =
            |going: &&Going| matches!(going.progress, Progress::Waiting | Progress::Doing);
        self.going.values().filter(is_left).count()
    }

    /// The groups of the list with what was searched.
    pub fn apps(&self) -> Vec<(&'static str, Vec<&'static App>)> {
        let wanted = plain(self.search.trim());
        let all = GROUPS.iter().enumerate();
        let all = all.filter(|(at, _)| self.group.is_none_or(|group| group == *at));
        let found = all.map(|(_, group)| {
            let is_it = |app: &&App| plain(app.name).contains(&wanted);
            (group.name, group.apps.iter().filter(is_it).collect::<Vec<_>>())
        });
        found.filter(|(_, apps)| !apps.is_empty()).collect()
    }

    /// `None`: they are being looked at.
    pub fn installed(&self) -> Option<Vec<&Installed>> {
        let wanted = plain(self.search.trim());
        let has = |text: &str| plain(text).contains(&wanted);
        let all = self.installed.as_ref()?.iter();
        let mut all: Vec<_> = all.filter(|one| has(&one.name) || has(&one.maker)).collect();
        all.sort_by_cached_key(|one| plain(&one.name));
        match self.sort {
            Sort::Name => {}
            Sort::Size => all.sort_by_key(|one| std::cmp::Reverse(one.bytes)),
            Sort::Newest => all.sort_by(|a, b| b.date.cmp(&a.date)),
        }
        Some(all)
    }

    pub fn find(&self, id: &str) -> Option<&Installed> {
        self.installed.iter().flatten().find(|one| one.id == id)
    }

    // ---------- what happens

    /// Each time that the person goes there: it may have changed.
    pub fn enter(&mut self) -> Vec<ProgramOrder> {
        let work = match self.tab {
            ProgramTab::Install => vec![ProgramWork::Has],
            // it asks to the internet: not again while something is being done
            ProgramTab::Update if self.left() > 0 => vec![],
            ProgramTab::Update => vec![ProgramWork::Updates],
            ProgramTab::Remove => vec![ProgramWork::Installed, ProgramWork::Copies],
        };
        work.into_iter().map(ProgramOrder::Work).collect()
    }

    pub fn update(&mut self, message: ProgramMessage) -> Vec<ProgramOrder> {
        match message {
            ProgramMessage::Tab(tab) => {
                if self.tab != tab {
                    self.tab = tab;
                    self.search.clear();
                    return self.enter();
                }
            }
            ProgramMessage::Search(text) => self.search = text,
            ProgramMessage::Group(group) => self.group = group,
            ProgramMessage::Sort(sort) => self.sort = sort,
            ProgramMessage::Pick(id, true) => {
                self.picked.insert(id);
            }
            ProgramMessage::Pick(id, false) => {
                self.picked.remove(&id);
            }
            ProgramMessage::InstallPicked => {
                let ids = self.in_order().filter(|app| self.has(app.id) != Some(true));
                let ids: Vec<String> = ids.map(|app| app.id.into()).collect();
                self.picked.clear();
                return self.start(Change::Install, ids);
            }
            ProgramMessage::PickMine => {
                let mine: Vec<String> = self.mine().map(|app| app.id.into()).collect();
                self.picked.extend(mine);
            }
            ProgramMessage::PickNone => self.picked.clear(),
            ProgramMessage::Carry => {
                let ids: Vec<String> = self.in_order().map(|app| app.id.into()).collect();
                if !ids.is_empty() && !self.carrying {
                    self.carrying = true;
                    return vec![ProgramOrder::Work(ProgramWork::Carry(ids))];
                }
            }
            ProgramMessage::Carried(_) => self.carrying = false,
            ProgramMessage::Upgrade(id) => return self.start(Change::Upgrade, vec![id]),
            ProgramMessage::UpgradeAll => {
                let ids = self.updates().unwrap_or_default().iter().map(|one| one.id.clone());
                let ids = ids.collect();
                return self.start(Change::Upgrade, ids);
            }
            ProgramMessage::Uninstall(id) => return self.uninstall(&id),
            ProgramMessage::ItsWindow => return self.again(Some(How::ItsWindow)),
            ProgramMessage::ByForce => return self.again(None),
            ProgramMessage::Tick(at, picked) => {
                let removal = self.removal.as_mut().filter(|removal| !removal.is_working());
                if let Some(item) = removal.and_then(|removal| removal.items.get_mut(at)) {
                    item.picked = picked;
                }
            }
            ProgramMessage::Take => return self.take(),
            ProgramMessage::Close => {
                if self.removal.as_ref().is_some_and(|removal| !removal.is_working()) {
                    self.removal = None;
                }
            }
            ProgramMessage::PutBack(copy) => {
                let request = Request::PutBack { copy: copy.clone() };
                return self.of_copy(copy, ProgramWork::PutBack, request);
            }
            ProgramMessage::Forget(copy) => {
                let request = Request::Forget { copy: copy.clone() };
                return self.of_copy(copy, ProgramWork::Forget, request);
            }

            ProgramMessage::Listed(all) => self.installed = Some(only_once(all, |one| &one.id)),
            ProgramMessage::Copied(all) => {
                self.copying.retain(|id, _| all.iter().any(|(_, copy)| copy.id == *id));
                self.copies = all;
            }
            ProgramMessage::Has(all) => self.has = Some(all.map(|all| all.into_iter().collect())),
            ProgramMessage::Updates(all) => {
                self.updates = Some(all.map(|all| only_once(all, |one| &one.id)));
            }
            ProgramMessage::Changed(id, problem) => {
                let progress = problem.map_or(Progress::Done, Progress::Failed);
                return self.ended(&id, progress);
            }
            ProgramMessage::Learned(facts, how) => {
                if let Some(removal) = &mut self.removal {
                    removal.facts = facts;
                }
                return self.go(how);
            }
            ProgramMessage::Uninstalled(ended) => return self.uninstalled(ended),
            ProgramMessage::Looked(all) => {
                if let Some(removal) = &mut self.removal {
                    removal.add(Side::Person, all);
                    removal.items.sort_by_key(|item| item.left.sure);
                    let is_clean = removal.items.is_empty();
                    removal.step = if is_clean { Step::Ended } else { Step::Choosing };
                }
                return vec![ProgramOrder::Work(ProgramWork::Installed)];
            }
            ProgramMessage::Took(at, problem) => self.took(Side::Person, at, problem),
            ProgramMessage::TakeEnded => {
                if let Some(removal) = &mut self.removal {
                    removal.person = false;
                }
                return self.taken();
            }
            ProgramMessage::CopyEnded(copy, problem) => return self.copy_ended(copy, problem),
        }
        Vec::new()
    }

    fn start(&mut self, change: Change, ids: Vec<String>) -> Vec<ProgramOrder> {
        let mut orders = Vec::new();
        for id in ids {
            let going = self.going.get(&id).map(|going| &going.progress);
            if matches!(going, Some(Progress::Waiting | Progress::Doing)) {
                continue;
            }
            let going = Going { change, progress: Progress::Waiting, as_person: false };
            self.going.insert(id.clone(), going);
            orders.push(ProgramOrder::Ask(app_id(&id), Request::Program { change, id }));
        }
        orders
    }

    fn ended(&mut self, id: &str, progress: Progress) -> Vec<ProgramOrder> {
        let Some(going) = self.going.get_mut(id) else { return Vec::new() };
        let went_well = !matches!(progress, Progress::Failed(_));
        (going.progress, going.as_person) = (progress, false);
        if went_well {
            if let Some(Ok(has)) = &mut self.has {
                has.insert(id.into());
            }
            if let (Change::Upgrade, Some(Ok(updates))) = (going.change, &mut self.updates) {
                updates.retain(|update| update.id != id);
            }
        }
        Vec::new()
    }

    // ---------- a program that goes

    fn uninstall(&mut self, id: &str) -> Vec<ProgramOrder> {
        if self.removal.as_ref().is_some_and(Removal::is_working) {
            return Vec::new();
        }
        let Some(one) = self.find(id) else { return Vec::new() };
        let origin = one.origin.clone();
        let work = match &origin {
            Origin::Program(program) => ProgramWork::Learn(program.clone()),
            Origin::Store(package) => ProgramWork::RemoveApp(package.clone()),
        };
        self.removal = Some(Removal {
            id: one.id.clone(),
            name: one.name.clone(),
            step: Step::Removing,
            how: Some(How::Alone),
            items: Vec::new(),
            problem: None,
            is_a_part: matches!(&origin, Origin::Program(program) if program.is_a_part()),
            origin,
            facts: Box::default(),
            as_person: false,
            person: false,
            windows: false,
            sent: Vec::new(),
        });
        vec![ProgramOrder::Work(work)]
    }

    fn again(&mut self, how: Option<How>) -> Vec<ProgramOrder> {
        let stays = |removal: &Removal| removal.step == Step::Stays;
        if self.removal.as_ref().is_some_and(stays) { self.go(how) } else { Vec::new() }
    }

    fn go(&mut self, how: Option<How>) -> Vec<ProgramOrder> {
        let Some(removal) = &mut self.removal else { return Vec::new() };
        let Origin::Program(program) = &removal.origin else { return Vec::new() };
        (removal.how, removal.problem, removal.as_person) = (how, None, false);
        removal.items.clear();
        removal.step = if how.is_some() { Step::Removing } else { Step::Looking };
        if program.root != Root::Person {
            let (root, key) = (program.root, program.key.clone());
            return vec![ProgramOrder::Ask(
                removal.id.clone(),
                Request::Uninstall { root, key, how },
            )];
        }
        let program = program.clone();
        vec![ProgramOrder::Work(match how {
            Some(how) => ProgramWork::Uninstall { program, how },
            None => ProgramWork::Look { program, facts: removal.facts.clone() },
        })]
    }

    /// The window ran its uninstaller.
    fn uninstalled(&mut self, ended: Result<Ended, String>) -> Vec<ProgramOrder> {
        let Some(removal) = &mut self.removal else { return Vec::new() };
        let mut orders = Vec::new();
        match ended {
            Ok(Ended { gone: true, reboot }) => {
                orders.extend(reboot.then_some(ProgramOrder::Restart));
            }
            Ok(_) => {
                removal.step = Step::Stays;
                return Vec::new();
            }
            Err(why) => {
                (removal.step, removal.problem) = (Step::Stays, Some(why));
                return Vec::new();
            }
        }
        // from here the administrator program is waited for again
        removal.as_person = false;
        orders.push(match &removal.origin {
            Origin::Store(_) => {
                removal.step = Step::Ended;
                ProgramOrder::Work(ProgramWork::Installed)
            }
            Origin::Program(program) if program.root == Root::Person => {
                removal.step = Step::Looking;
                let (program, facts) = (program.clone(), removal.facts.clone());
                ProgramOrder::Work(ProgramWork::Look { program, facts })
            }
            Origin::Program(_) => {
                removal.step = Step::Looking;
                ProgramOrder::Ask(removal.id.clone(), Request::LookForLeft)
            }
        });
        orders
    }

    fn take(&mut self) -> Vec<ProgramOrder> {
        let Some(removal) = &mut self.removal else { return Vec::new() };
        if removal.is_working() || removal.picked().next().is_none() {
            return Vec::new();
        }
        for item in &mut removal.items {
            item.problem = None;
        }
        let all = removal.items.iter().enumerate().filter(|(_, item)| item.picked && !item.gone);
        let (person, windows): (Vec<_>, Vec<_>) =
            all.partition(|(_, item)| item.side == Side::Person);
        let items: Vec<u32> = windows.iter().map(|(_, item)| item.number as u32).collect();
        // the window has the things themselves, and the administrator program knows its own by their number
        let (sent, person): (Vec<usize>, Vec<Left>) =
            person.into_iter().map(|(at, item)| (at, item.left.clone())).unzip();
        removal.sent = sent;
        (removal.person, removal.windows) = (!person.is_empty(), !items.is_empty());
        removal.step = Step::Taking;
        let mut orders = Vec::new();
        if removal.person {
            let (name, facts) = (removal.name.clone(), removal.facts.clone());
            orders.push(ProgramOrder::Work(ProgramWork::Take { name, left: person, facts }));
        }
        if removal.windows {
            orders.push(ProgramOrder::Ask(removal.id.clone(), Request::Remove { items }));
        }
        orders
    }

    /// `at`: for the person, its place among the ones that were sent; for Windows, its number.
    fn took(&mut self, side: Side, at: usize, problem: Option<String>) {
        let Some(removal) = &mut self.removal else { return };
        let is_it = |item: &Item| item.side == Side::Windows && item.number == at;
        let place = match side {
            Side::Person => removal.sent.get(at).copied(),
            Side::Windows => removal.items.iter().position(is_it),
        };
        if let Some(item) = place.and_then(|place| removal.items.get_mut(place)) {
            (item.gone, item.problem) = (problem.is_none(), problem);
        }
    }

    fn taken(&mut self) -> Vec<ProgramOrder> {
        let Some(removal) = &mut self.removal else { return Vec::new() };
        if removal.person || removal.windows || removal.step != Step::Taking {
            return Vec::new();
        }
        removal.step = Step::Ended;
        [ProgramWork::Copies, ProgramWork::Installed].map(ProgramOrder::Work).into()
    }

    // ---------- the copies

    fn of_copy(
        &mut self,
        copy: String,
        work: fn(String) -> ProgramWork,
        request: Request,
    ) -> Vec<ProgramOrder> {
        let side = self.copies.iter().find(|(_, one)| one.id == copy).map(|(side, _)| *side);
        if self.copying.get(&copy) == Some(&None) {
            return Vec::new();
        }
        let Some(side) = side else { return Vec::new() };
        self.copying.insert(copy.clone(), None);
        vec![match side {
            Side::Person => ProgramOrder::Work(work(copy)),
            Side::Windows => ProgramOrder::Ask(copy_id(&copy), request),
        }]
    }

    fn copy_ended(&mut self, copy: String, problem: Option<String>) -> Vec<ProgramOrder> {
        if problem.is_some() {
            self.copying.insert(copy, problem);
        } else {
            self.copying.remove(&copy);
        }
        [ProgramWork::Copies, ProgramWork::Installed].map(ProgramOrder::Work).into()
    }

    // ---------- what the administrator program says

    pub fn heard(&mut self, event: Event) -> Vec<ProgramOrder> {
        match event {
            Event::Step { id } => {
                if let Some(going) = app_of(&id).and_then(|id| self.going.get_mut(id)) {
                    going.progress = Progress::Doing;
                }
            }
            Event::AsPerson { id } => return self.as_person(&id),
            Event::Found { left, .. } => {
                if let Some(removal) = &mut self.removal {
                    removal.add(Side::Windows, [left]);
                }
            }
            Event::Uninstalled { gone, .. } => {
                if let Some(removal) = self.removal.as_mut().filter(|_| gone) {
                    removal.step = Step::Looking;
                }
            }
            Event::Took { item, error, .. } => self.took(Side::Windows, item as usize, error),
            Event::Done { id, state, error, reboot } => {
                if let Some(app) = app_of(&id) {
                    let well = if reboot { Progress::Reboot } else { Progress::Done };
                    return self.ended(app, error.map_or(well, Progress::Failed));
                }
                if let Some(copy) = copy_of(&id) {
                    return self.copy_ended(copy.into(), error);
                }
                return self.done(state == Some(true), error);
            }
            _ => {}
        }
        Vec::new()
    }

    fn as_person(&mut self, id: &str) -> Vec<ProgramOrder> {
        if let Some(app) = app_of(id) {
            let Some(going) = self.going.get_mut(app) else { return Vec::new() };
            going.as_person = true;
            let work = ProgramWork::Change { change: going.change, id: app.into() };
            return vec![ProgramOrder::Work(work)];
        }
        let Some(removal) = &mut self.removal else { return Vec::new() };
        let (Origin::Program(program), Some(how)) = (&removal.origin, removal.how) else {
            return Vec::new();
        };
        removal.as_person = true;
        let program = program.clone();
        vec![ProgramOrder::Work(ProgramWork::Uninstall { program, how })]
    }

    fn done(&mut self, well: bool, error: Option<String>) -> Vec<ProgramOrder> {
        let Some(removal) = &mut self.removal else { return Vec::new() };
        if removal.step == Step::Taking {
            removal.windows = false;
            return self.taken();
        }
        let Origin::Program(program) = &removal.origin else { return Vec::new() };
        if !well {
            (removal.step, removal.problem) = (Step::Stays, error);
            return Vec::new();
        }
        removal.step = Step::Looking;
        let (program, facts) = (program.clone(), removal.facts.clone());
        vec![ProgramOrder::Work(ProgramWork::Look { program, facts })]
    }

    /// The administrator program will not do more of it. `why`: it did not even start, or ended in the middle.
    pub fn stopped(&mut self, request: &Request, why: Option<String>) -> Vec<ProgramOrder> {
        let Some(why) = why else { return Vec::new() };
        match request {
            Request::Program { id, .. } => {
                if self.going.get(id).is_some_and(|going| !going.as_person) {
                    return self.ended(id, Progress::Failed(why));
                }
            }
            Request::PutBack { copy } | Request::Forget { copy } => {
                return self.copy_ended(copy.clone(), Some(why));
            }
            Request::Uninstall { .. } | Request::LookForLeft => {
                if let Some(removal) = self.removal.as_mut().filter(|one| !one.as_person) {
                    (removal.step, removal.problem) = (Step::Stays, Some(why));
                }
            }
            Request::Remove { .. } => {
                if let Some(removal) = &mut self.removal {
                    removal.windows = false;
                    let is_left = |item: &&mut Item| item.side == Side::Windows && item.picked;
                    for item in removal.items.iter_mut().filter(is_left).filter(|i| !i.gone) {
                        item.problem = Some(why.clone());
                    }
                }
                return self.taken();
            }
            _ => {}
        }
        Vec::new()
    }
}
