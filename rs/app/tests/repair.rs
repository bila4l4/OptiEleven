//! The page that repairs, without a window.
#![cfg(feature = "demo")]

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use optieleven_app::demo;
use optieleven_app::hands::HandOrder;
use optieleven_app::repair::{
    BEATS, Beat, Lag, RepairMessage, RepairTab, RepairWork, State as Repairing, Testing, busy, tell,
};
use optieleven_app::speed::{Phase, Speed, jitter, megabits};
use optieleven_app::state::{Dialog, Gone, Message, Order, Page, Settings, State};
use optieleven_app::worker::Orders;
use optieleven_core::catalog::built_in;
use optieleven_core::link::{Event, Request};
use optieleven_core::network::dns::Dns;
use optieleven_core::network::lag::{Verdict, stretch};
use optieleven_core::repair::crashes::{Crash, DAYS, Kind};
use optieleven_core::repair::{Ending, Going, Repair};

fn state() -> State {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    assert_eq!(state.update(Message::Go(Page::Repair)), [work(RepairWork::Battery)]);
    state
}

fn work(work: RepairWork) -> Order {
    Order::Hand(HandOrder::Repair(work))
}

fn ask(repair: Repair) -> Order {
    Order::Send(Request::Repair { repair })
}

fn tell_it(state: &mut State, message: RepairMessage) -> Vec<Order> {
    state.update(Message::Repair(message))
}

fn connected(state: &mut State) -> Vec<Order> {
    tell_it(state, RepairMessage::Adapters(vec![optieleven_app::demo_hands::adapter()], vec![]))
}

fn done(id: String, error: Option<&str>) -> Message {
    let error = error.map(str::to_string);
    Message::Admin(Event::Done { id, state: Some(error.is_none()), error, reboot: false })
}

#[test]
fn a_repair_of_windows_says_how_it_goes_and_how_it_ended() {
    let mut s = state();
    let files = Repair::Files;
    assert_eq!(tell_it(&mut s, RepairMessage::Run(files)), [ask(files)]);
    // twice is once
    assert_eq!(tell_it(&mut s, RepairMessage::Run(files)), []);
    let going = Going { step: 2, steps: 2, percent: 40 };
    s.update(Message::Admin(Event::Going { id: files.id(), going }));
    assert_eq!(*s.repairs().state(files), Repairing::Doing(Some(going)));
    s.update(Message::Admin(Event::Repaired { id: files.id(), ending: Ending::Fixed }));
    s.update(done(files.id(), None));
    assert_eq!(s.update(Message::Admin(Event::End)), [Order::ReadHistory]);
    assert_eq!(*s.repairs().state(files), Repairing::Ended(Ok(Ending::Fixed)));
    assert!(!s.restart_pending());
}

#[test]
fn what_has_consequences_is_asked_before() {
    let mut s = state();
    for one in [Repair::Network, Repair::Updates, Repair::Icons] {
        assert_eq!(tell_it(&mut s, RepairMessage::Run(one)), []);
        assert_eq!(s.dialog(), Some(&Dialog::Repair(one)));
        s.update(Message::No);
        assert_eq!(*s.repairs().state(one), Repairing::Idle);
    }
    tell_it(&mut s, RepairMessage::Run(Repair::Icons));
    // of the person: the administrator program has nothing to do with it
    assert_eq!(s.update(Message::Yes), [work(RepairWork::Repair(Repair::Icons))]);
    tell_it(&mut s, RepairMessage::Run(Repair::Network));
    assert_eq!(s.update(Message::Yes), [ask(Repair::Network)]);
    s.update(Message::Admin(Event::Repaired { id: Repair::Network.id(), ending: Ending::Restart }));
    assert!(s.restart_pending());
}

#[test]
fn a_repair_that_could_not_be_done_says_why() {
    let mut s = state();
    tell_it(&mut s, RepairMessage::Run(Repair::Disk));
    tell_it(&mut s, RepairMessage::Run(Repair::Files));
    s.update(done(Repair::Disk.id(), Some("No queda sitio en el disco.")));
    assert_eq!(s.update(Message::Admin(Event::End)), [Order::ReadHistory, ask(Repair::Files)]);
    let failed = |s: &State, one| matches!(s.repairs().state(one), Repairing::Ended(Err(_)));
    assert!(failed(&s, Repair::Disk));
    // the program goes: the one that was being done says it too
    s.update(Message::AdminGone(Gone::Lost));
    assert!(failed(&s, Repair::Files));
}

#[test]
fn the_line_is_only_looked_at_while_it_is_on_the_screen() {
    let mut s = state();
    let net = RepairMessage::Tab(RepairTab::Net);
    assert_eq!(tell_it(&mut s, net.clone()), [work(RepairWork::Adapters)]);
    let router = Some([192, 168, 1, 1].into());
    let times = RepairWork::DnsTimes(vec![[192, 168, 1, 1].into()]);
    let watch = work(RepairWork::Watch { watch: 1, router });
    assert_eq!(connected(&mut s), [watch, work(times.clone())]);
    let beat = Beat { router: Some(1.0), internet: Some(9.0) };
    for _ in 0..BEATS + 5 {
        tell_it(&mut s, RepairMessage::Beat(1, beat));
    }
    assert_eq!(s.repairs().beats().len(), BEATS);
    // the same connection again: the line goes on
    assert_eq!(connected(&mut s), [work(times)]);
    assert_eq!(s.repairs().beats().len(), BEATS);
    assert_eq!(s.update(Message::Go(Page::History))[0], work(RepairWork::Rest));
    tell_it(&mut s, RepairMessage::Beat(1, Beat::default()));
    assert_eq!(s.repairs().beats().back(), Some(&beat), "a late one does not count");
    assert_eq!(s.update(Message::Go(Page::Repair)), [work(RepairWork::Adapters)]);
}

#[test]
fn the_dns_change_and_the_ones_of_before_can_come_back() {
    let mut s = state();
    tell_it(&mut s, RepairMessage::Tab(RepairTab::Net));
    connected(&mut s);
    assert_eq!(s.repairs().now(), Some(Dns::Auto));
    for (dns, time) in [(Dns::Auto, None), (Dns::Google, Some(20.0)), (Dns::Quad9, Some(12.0))] {
        tell_it(&mut s, RepairMessage::DnsTime(dns, time));
    }
    assert_eq!(s.repairs().quickest(), Some(Dns::Quad9));
    let to = Dns::Quad9;
    assert_eq!(tell_it(&mut s, RepairMessage::Dns(to)), [Order::Send(Request::Dns { to })]);
    assert_eq!(tell_it(&mut s, RepairMessage::Dns(Dns::Google)), [], "one at a time");
    assert_eq!(s.update(done(to.id(), None)), [work(RepairWork::Adapters)]);
    let own = vec!["10.0.0.9".parse().unwrap()];
    let now = optieleven_core::network::Adapter {
        own: to.servers(),
        ..optieleven_app::demo_hands::adapter()
    };
    tell_it(&mut s, RepairMessage::Adapters(vec![now.clone()], own.clone()));
    assert_eq!((s.repairs().now(), s.repairs().had()), (Some(to), &own[..]));
    let back = optieleven_core::network::Adapter { own: own.clone(), ..now };
    tell_it(&mut s, RepairMessage::Adapters(vec![back], own));
    assert_eq!((s.repairs().now(), s.repairs().had().len()), (None, 0), "they are in use");
}

#[test]
fn only_one_test_of_the_line_at_a_time() {
    let mut s = state();
    tell_it(&mut s, RepairMessage::Tab(RepairTab::Net));
    connected(&mut s);
    let router = Some([192, 168, 1, 1].into());
    assert_eq!(tell_it(&mut s, RepairMessage::StartLag), [work(RepairWork::Lag { router })]);
    assert_eq!(tell_it(&mut s, RepairMessage::StartSpeed), []);
    let bad = stretch(&[Some(3.0), None, Some(80.0), Some(4.0)]);
    tell_it(&mut s, RepairMessage::LagEnded(bad, bad));
    assert!(matches!(s.repairs().lag(), Lag::Ended { verdict: Verdict::Wifi, .. }));

    assert_eq!(tell_it(&mut s, RepairMessage::StartSpeed), [work(RepairWork::Speed)]);
    assert_eq!(tell_it(&mut s, RepairMessage::StartLag), []);
    let now = Speed { phase: Phase::Down, down: Some(90.0), ..Speed::default() };
    tell_it(&mut s, RepairMessage::Speed(now.clone()));
    assert_eq!(s.repairs().moments(), [(90.0, false)]);
    assert_eq!(tell_it(&mut s, RepairMessage::StopSpeed), [work(RepairWork::StopSpeed)]);
    // what it still had to say
    tell_it(&mut s, RepairMessage::Speed(now.clone()));
    tell_it(&mut s, RepairMessage::SpeedEnded(Ok(now)));
    assert_eq!(*s.repairs().speed(), Testing::Idle);
}

#[test]
fn the_numbers_of_the_speed_test() {
    assert_eq!(megabits(1_250_000, 1.0), 10.0);
    assert_eq!(jitter(&[10.0, 12.0, 9.0]), Some(2.5));
    assert_eq!(jitter(&[10.0]), None);
    let speed = Speed { ping: Some(10.0), busy: Some(75.0), ..Speed::default() };
    assert_eq!(speed.more(), Some(65.0));
    let quicker = Speed { ping: Some(10.0), busy: Some(8.0), ..Speed::default() };
    assert_eq!(quicker.more(), Some(0.0));
    assert!(busy(29.0).starts_with("Bien") && busy(30.0).starts_with("Sube un poco"));
    assert!(busy(60.0).starts_with("Sube mucho"));
}

#[test]
fn tells_what_failed_and_what_helps() {
    let crash = |kind, name: &str, module: Option<&str>| Crash {
        kind,
        name: name.into(),
        module: module.map(Into::into),
        count: 1,
        last: 0,
    };
    let disk = tell(&crash(Kind::Blue(0x7A), "", None));
    assert_eq!(disk.title.unwrap().1.as_deref(), Some("0x7A"));
    assert_eq!(disk.helps, Some(Repair::Disk));
    let text = |module| tell(&crash(Kind::Program, "Juego", module)).text;
    assert_eq!(text(None).0, "Dejó de responder.");
    assert!(text(Some("nvwgf2umx.dll")).0.contains("driver"));
    assert_eq!(text(Some("DiscordHook64.dll")).1.as_deref(), Some("DiscordHook64.dll"));
    // its own file, or one of Windows, says nothing
    assert_eq!(text(Some("Juego.exe")), text(Some("ntdll.dll")));
    assert_eq!(text(Some("motor.dll")).1.as_deref(), Some("motor.dll"));
}

#[test]
fn the_search_finds_it_by_what_goes_wrong() {
    let mut s = State::new(built_in().tweaks, Settings::default(), "en");
    let texts = |s: &mut State, text: &str| {
        s.update(Message::Search(text.into()));
        s.suggestions().into_iter().map(|one| one.text).collect::<Vec<_>>()
    };
    assert_eq!(texts(&mut s, "bsod"), ["Crashes and restarts"]);
    assert!(texts(&mut s, "sfc").len() == 1);
    let speed = texts(&mut s, "mbps").remove(0);
    let orders = s.update(Message::Chosen(speed));
    assert_eq!((s.page(), s.repairs().tab()), (Page::Repair, RepairTab::Net));
    assert_eq!(orders.last(), Some(&work(RepairWork::Adapters)));
}

struct Pc {
    state: State,
    orders: Orders,
    heard: Receiver<Message>,
}

impl Pc {
    fn new() -> Self {
        let (say, heard) = channel();
        let orders = demo::start(Duration::ZERO, move |message| {
            let _ = say.send(message);
        });
        let state = State::new(built_in().tweaks, Settings::default(), "es");
        Self { state, orders, heard }
    }
    fn tell(&mut self, message: Message) {
        for order in self.state.update(message) {
            self.orders.send(order);
        }
    }
    fn until(&mut self, is_so: impl Fn(&State) -> bool) {
        while !is_so(&self.state) {
            let message = self.heard.recv_timeout(Duration::from_secs(10)).expect("it is said");
            self.tell(message);
        }
    }
}

#[test]
fn the_whole_way_on_a_made_up_pc() {
    let mut pc = Pc::new();
    pc.tell(Message::Go(Page::Repair));
    pc.until(|s| s.repairs().battery().is_some());
    pc.tell(Message::Repair(RepairMessage::Run(Repair::Files)));
    let ended = |s: &State, one| matches!(s.repairs().state(one), Repairing::Ended(Ok(_)));
    pc.until(|s| ended(s, Repair::Files));
    pc.tell(Message::Repair(RepairMessage::Run(Repair::Store)));
    pc.until(|s| ended(s, Repair::Store) && !s.history().is_empty());
    assert_eq!(pc.state.history()[0].entries[0].action, "Reparado");

    pc.tell(Message::Repair(RepairMessage::Tab(RepairTab::Net)));
    pc.until(|s| !s.repairs().beats().is_empty() && s.repairs().time(Dns::Quad9).is_some());
    pc.tell(Message::Repair(RepairMessage::Dns(Dns::Cloudflare)));
    pc.until(|s| s.repairs().now() == Some(Dns::Cloudflare));
    pc.tell(Message::Repair(RepairMessage::StartSpeed));
    pc.until(|s| matches!(s.repairs().speed(), Testing::Ended(_)));
    assert!(pc.state.repairs().moments().len() > 50);

    pc.tell(Message::Repair(RepairMessage::Tab(RepairTab::Crashes)));
    pc.until(|s| s.repairs().crashes().is_some());
    let report = pc.state.repairs().crashes().unwrap().unwrap();
    assert_eq!(report.days.len(), DAYS);
    let text = pc.state.crashes_text();
    assert!(text.contains("Pantalla azul, código 0x7A x1, 2026-12-26"), "{text}");
}
