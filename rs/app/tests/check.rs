//! What the page that checks the PC does with each thing that happens, without a window.

#![cfg(feature = "demo")]

use optieleven_app::check::{Brain, CheckMessage as M, CheckOrder as O, Stand, Talk};
use optieleven_app::demo_check;
use optieleven_app::hands::HandOrder;
use optieleven_app::state::{Dialog, Message, Order, Page, Settings, State, Tab};
use optieleven_core::catalog::built_in;
use optieleven_core::check::ai::{Left, Model, Trouble};
use optieleven_core::check::facts::{Facts, From, Health, Shape};
use optieleven_core::check::rules::{DefenderJob, Level, Part, Place};
use optieleven_core::history::Entry;
use optieleven_core::link::{Event, Request};

struct Window {
    state: State,
    number: u64,
}

impl Window {
    fn new() -> Self {
        Self::with(Settings::default())
    }
    fn with(settings: Settings) -> Self {
        let mut state = State::new(built_in().tweaks, settings, "es-ES");
        let on = state.tweaks().iter().map(|t| (t.id.clone(), Some(true))).collect();
        state.update(Message::Read(on));
        let mut window = Self { state, number: 0 };
        window.tell(M::BrainIs(Ok(Brain::Ours)));
        window
    }
    fn tell(&mut self, message: M) -> Vec<Order> {
        self.state.update(Message::Check(message))
    }
    fn start(&mut self) {
        self.number += 1;
        assert_eq!(self.tell(M::Start), [Order::Check(O::Look { number: self.number })]);
    }
    fn read(&mut self, facts: Facts) {
        let (number, facts) = (self.number, Box::new(facts));
        assert_eq!(self.tell(M::Read { number, facts, private: vec!["Persona".into()] }), []);
    }
    fn checked() -> Self {
        let mut window = Self::new();
        window.start();
        window.read(demo_check::facts());
        window
    }
    fn keys(&self) -> Vec<&str> {
        self.state.check().points().iter().map(|point| point.key.as_str()).collect()
    }
    fn opened(&self) -> &str {
        self.state.check().opened().map_or("", |point| &point.key)
    }
    fn said(&mut self, text: &str) {
        let said = Ok((text.into(), Some(Left { reports: 1, questions: 10 })));
        self.tell(M::Said { number: self.number, said });
    }
    fn send(&mut self, request: Request, id: &str, state: Option<bool>, message: M) {
        assert_eq!(self.tell(message), [Order::Send(request)]);
        assert!(self.state.row(id).busy);
        self.state.update(Message::Admin(Event::Step { id: id.into() }));
        let error = state.is_none().then(|| "No.".to_string());
        self.state.update(Message::Admin(Event::Done {
            id: id.into(),
            state,
            error,
            reboot: false,
        }));
        self.state.update(Message::Admin(Event::End));
    }
}

fn open(key: &str, open: bool) -> M {
    M::Open(key.into(), open)
}

fn fix(key: &str) -> M {
    M::Fix(key.into())
}

#[test]
fn the_parts_light_up_and_then_the_points_are_there() {
    let mut w = Window::new();
    assert!(w.state.check().report().is_none() && !w.state.check().is_looking());
    w.start();
    assert!(w.state.check().is_looking());
    // it does not start twice
    assert_eq!(w.tell(M::Start), []);
    w.tell(M::Looked { number: 1, part: Part::Ram });
    w.tell(M::Looked { number: 1, part: Part::Disk(0) });
    let check = w.state.check();
    assert!(check.has_looked(Part::Ram) && !check.has_looked(Part::Cpu));
    assert!(check.has_looked(Part::Disk(3)), "they are read together");
    w.read(demo_check::facts());
    assert_eq!(w.keys()[..3], ["disk-1", "updates", "signatures"]);
    assert_eq!(w.state.level(Part::Disk(1)), Some(Level::Risk));
    assert_eq!(w.state.level(Part::Disk(0)), Some(Level::Fine));
    // the first one is open, so that there is something to read
    assert_eq!(w.opened(), "disk-1");
}

#[test]
fn what_is_late_does_not_land_on_another_check() {
    let mut w = Window::checked();
    w.start();
    assert_eq!(w.keys(), [""; 0]);
    let late = M::Read { number: 1, facts: Box::default(), private: Vec::new() };
    w.tell(late);
    w.tell(M::Looked { number: 1, part: Part::Cpu });
    w.tell(M::Said { number: 1, said: Err(Trouble::Slow) });
    let check = w.state.check();
    assert!(check.is_looking() && check.report().is_none() && !check.has_looked(Part::Cpu));
    assert!(check.explained().is_none());
}

#[test]
fn one_open_at_a_time() {
    let mut w = Window::checked();
    w.tell(open("signatures", true));
    // the window closes the other one, and says so
    w.tell(open("disk-1", false));
    assert_eq!(w.opened(), "signatures");
    w.tell(open("signatures", false));
    assert_eq!(w.opened(), "");
    w.tell(M::Pick(Part::Ram));
    assert_eq!(w.opened(), "ram-speed");
    // a part that could not be read has none
    w.tell(M::Pick(Part::Disk(7)));
    assert_eq!(w.opened(), "ram-speed");
    assert_eq!(w.state.check().picked(), Some(Part::Ram));
}

#[test]
fn a_piece_shows_only_its_points_until_it_is_pressed_again() {
    let mut w = Window::new();
    w.start();
    w.read(demo_check::facts());
    assert_eq!(w.state.check().picked(), None);
    w.tell(M::Pick(Part::Ram));
    w.tell(M::Pick(Part::Gpu));
    assert_eq!(w.state.check().picked(), Some(Part::Gpu));
    w.tell(M::Pick(Part::Gpu));
    assert_eq!(w.state.check().picked(), None);
    w.tell(M::Pick(Part::Gpu));
    w.start();
    assert_eq!(w.state.check().picked(), None);
}

#[test]
fn a_pc_that_says_nothing() {
    let mut w = Window::new();
    w.start();
    w.read(Facts::default());
    assert_eq!(w.keys(), [""; 0]);
    assert!(!w.state.check().report().unwrap().unread.is_empty());
    assert_eq!(w.opened(), "");
}

#[test]
fn the_drawing_is_the_one_of_this_pc() {
    let mut w = Window::new();
    assert!(!w.state.check().is_laptop());
    w.tell(M::ShapeIs(Some(Shape::Laptop)));
    assert!(w.state.check().is_laptop());
    w.start();
    assert!(w.state.check().is_laptop());
    // Windows does not say it now: it is still the same PC
    w.read(Facts::default());
    assert!(w.state.check().is_laptop());
}

#[test]
fn the_recommended_settings_count() {
    let mut w = Window::new();
    let first = w.state.shown(Tab::Recommended)[0].id.clone();
    w.state.update(Message::Read(vec![(first, Some(false))]));
    w.start();
    w.read(demo_check::facts());
    assert!(w.keys().contains(&"tweaks"));
    assert_eq!(w.tell(fix("tweaks")), []);
    assert_eq!((w.state.page(), w.state.tab()), (Page::Optimize, Tab::Recommended));
}

#[test]
fn defender_is_asked_through_the_administrator_program() {
    let mut w = Window::checked();
    let request = Request::Defender { job: DefenderJob::Update };
    w.send(request.clone(), "defender|update", Some(true), fix("signatures"));
    assert!(w.state.is_fixed("signatures") && !w.state.is_fixed("disk-1"));
    let notice = w.state.notice().unwrap();
    assert_eq!((notice.text.as_str(), &notice.undo), ("El antivirus está al día.", &None));
    // its light changes when nothing else is wrong with that part
    assert_eq!(w.state.level(Part::Windows), Some(Level::Better));
    let id = "startup|user|Example".to_string();
    let off = Request::Startup { from: From::User, name: "Example".into(), off: true };
    w.send(off, &id, Some(true), fix("startup-gone"));
    // the update that did not go in is still there: only Windows can put it
    assert_eq!(w.state.level(Part::Windows), Some(Level::Better));
    // it is done
    assert_eq!(w.tell(fix("signatures")), []);
    // another check looks again
    w.start();
    w.read(demo_check::facts());
    assert!(!w.state.is_fixed("signatures"));
    w.send(request, "defender|update", None, fix("signatures"));
    assert!(!w.state.is_fixed("signatures"));
    assert_eq!(w.state.fix_row("signatures").unwrap().problem.as_deref(), Some("No."));
}

#[test]
fn a_dead_program_is_turned_off_and_comes_back() {
    let mut w = Window::checked();
    let id = "startup|user|Example";
    let ask = |off| Request::Startup { from: From::User, name: "Example".into(), off };
    let [risk, better, fine] = w.state.counts();
    assert_eq!(risk, 1);
    w.send(ask(true), id, Some(true), fix("startup-gone"));
    assert_eq!(w.state.counts(), [risk, better - 1, fine + 1]);
    let point = |key| *w.state.check().points().iter().find(|point| point.key == key).unwrap();
    assert_eq!(w.state.stand(point("startup-gone")), Stand::Fixed);
    assert_eq!(w.state.stand(point("disk-1")), Stand::Risk);
    assert!(w.state.is_fixed("startup-gone"));
    let notice = w.state.notice().unwrap();
    assert!(notice.text.contains("Example"), "{}", notice.text);
    assert_eq!(notice.undo, Some((vec![id.into()], false)));
    assert_eq!(w.state.update(Message::UndoNotice), [Order::Send(ask(false))]);
    w.state.update(Message::Admin(Event::Done {
        id: id.into(),
        state: Some(true),
        error: None,
        reboot: false,
    }));
    w.state.update(Message::Admin(Event::End));
    // somebody has turned it on again in Windows, and another check finds it
    w.start();
    w.read(demo_check::facts());
    assert!(!w.state.is_fixed("startup-gone"));
    assert_eq!(w.tell(fix("startup-gone")), [Order::Send(ask(true))]);
}

#[test]
fn it_can_be_undone_another_day() {
    let mut w = Window::new();
    let id = "startup|user|Example";
    let entry = Entry {
        time: "2026-12-29T10:00:00".into(),
        id: id.into(),
        action: "apply".into(),
        ok: true,
        ..Entry::default()
    };
    let orders = w.state.update(Message::HistoryRead(vec![entry.clone()]));
    assert_eq!(orders, [Order::Read(vec![id.into()])]);
    w.state.update(Message::Read(vec![(id.into(), Some(true))]));
    let line = w.state.history()[0].entries[0].clone();
    assert!(line.can_undo && line.name.contains("Example"), "{line:?}");
    // it is known now
    assert_eq!(w.state.update(Message::HistoryRead(vec![entry])), []);
    let undo = Request::Startup { from: From::User, name: "Example".into(), off: false };
    assert_eq!(w.state.update(Message::UndoEntry(id.into())), [Order::Send(undo)]);
}

#[test]
fn the_other_buttons() {
    let mut facts = demo_check::facts();
    facts.disks.as_mut().unwrap()[1].health = Health::Good;
    facts.crashes.as_mut().unwrap().reads.clear();
    facts.odd = Some(vec![optieleven_core::check::facts::Odd {
        path: r"C:\x\a.pdf.exe".into(),
        why: optieleven_core::check::facts::OddWhy::Hides,
    }]);
    let mut w = Window::new();
    w.start();
    w.read(facts);
    assert_eq!(w.tell(fix("screen-1")), [Order::Check(O::Open(Place::Screen))]);
    assert!(matches!(w.tell(fix("driver"))[..], [Order::Check(O::Site(_))]));
    // these only have steps
    assert_eq!(w.tell(fix("ram-speed")), []);
    assert_eq!(w.tell(fix("nobody")), []);
    assert_eq!(w.state.page(), Page::Home);
    assert!(matches!(w.tell(fix("odd-1"))[..], [Order::Files(_)]));
    assert_eq!(w.state.page(), Page::Files);
    assert_eq!(w.state.files().checked().unwrap().name, "a.pdf.exe");
}

const SAID: &str = r#"{"summary": "Va mal.", "answer": "Por el disco.",
    "points": [{"key": "screen-1", "why": "Lo notarás."}, {"key": "disk-1", "why": ""}]}"#;

#[test]
fn nothing_goes_out_without_a_yes() {
    let mut w = Window::checked();
    assert_eq!(w.tell(M::Explain), []);
    let Some(Dialog::AskAi { text, .. }) = w.state.dialog().cloned() else { panic!() };
    assert!(text.contains(r#""key": "disk-1""#));
    assert_eq!(w.state.update(Message::No), []);
    assert_eq!(w.state.settings().ai, None);
    assert!(!w.state.check().is_busy());

    w.tell(M::Explain);
    let orders = w.state.update(Message::Yes);
    let [Order::Save(settings), Order::Check(O::Say { number: 1, text: sent, model })] =
        &orders[..]
    else {
        panic!("{orders:?}")
    };
    // what goes out is what was read
    assert_eq!((settings.ai, sent, *model), (Some(true), &text, Model::Opus));
    assert!(w.state.check().is_explaining());
    // one at a time
    assert_eq!(w.tell(M::Explain), []);
    w.said(SAID);
    assert!(!w.state.check().is_busy());
    assert_eq!(w.state.check().explained().unwrap().as_ref().unwrap().summary, "Va mal.");
    assert_eq!(w.state.check().left(), Some(Left { reports: 1, questions: 10 }));
    // the order changes, but what is a risk stays first
    assert_eq!(w.keys()[..2], ["disk-1", "screen-1"]);
    assert_eq!(w.state.check().why("screen-1"), Some("Lo notarás."));
    assert_eq!(w.state.check().why("disk-1"), None);
}

#[test]
fn asks_a_question() {
    let mut w = Window::with(Settings { ai: Some(true), ..Settings::default() });
    // without a check there is nothing to ask about
    w.tell(M::Typing("¿Por qué?".into()));
    assert_eq!(w.tell(M::Ask), []);
    w.start();
    w.read(demo_check::facts());
    assert_eq!(w.tell(M::Ask), [], "there is no question");
    // Enter comes with its text: the box says late what is written in it
    w.tell(M::Typing("  Soy".into()));
    let orders = w.tell(M::Entered("  Soy Persona  ".into()));
    let [Order::Check(O::Say { text, .. })] = &orders[..] else { panic!("{orders:?}") };
    assert!(text.contains(r#""question": "Soy ***""#), "{text}");
    let check = w.state.check();
    assert_eq!((check.question(), check.is_busy()), ("", true));
    w.said(SAID);
    let talk = Talk { question: "Soy Persona".into(), said: Some(Ok("Por el disco.".into())) };
    assert_eq!(w.state.check().talks(), [talk]);
    assert!(w.state.check().explained().is_none());
}

#[test]
fn a_trouble_can_be_tried_again() {
    let mut w = Window::with(Settings { ai: Some(true), ..Settings::default() });
    w.start();
    w.read(demo_check::facts());
    w.tell(M::Entered("¿Por qué?".into()));
    assert_eq!(w.state.check().question(), "");
    w.tell(M::Said { number: 1, said: Err(Trouble::Offline) });
    // it does not have to be written again
    assert_eq!(w.state.check().question(), "¿Por qué?");
    w.tell(M::Explain);
    w.said("Hola");
    assert_eq!(w.state.check().explained(), Some(&Err(Trouble::Strange)));
    assert_eq!(w.tell(M::Explain).len(), 1);
}

#[test]
fn what_went_to_the_ai_is_in_the_history() {
    let mut w = Window::new();
    assert!(!w.state.has_sent());
    let orders = w.state.update(Message::WentToAi { text: "{the report}".into(), went: true });
    let [Order::Note(entry)] = &orders[..] else { panic!("{orders:?}") };
    w.state.update(Message::HistoryRead(vec![*entry.clone()]));
    assert!(w.state.has_sent());

    assert_eq!(w.tell(M::SeeSent), []);
    assert_eq!(w.state.page(), Page::History);
    let line = w.state.history()[0].entries[0].clone();
    assert_eq!((line.action, line.ok, line.can_undo), ("Enviado", true, false));
    assert_eq!(w.state.update(Message::SeeSent(line.sent.unwrap())), []);
    assert!(matches!(w.state.dialog(), Some(Dialog::Sent(text)) if text == "{the report}"));
    assert_eq!(w.state.update(Message::Yes), []);
    assert!(w.state.dialog().is_none() && !w.state.check().is_busy());

    // what is copied to ask for help says that it was sent, and not what it said
    let orders = w.state.update(Message::CopyHistory);
    let [Order::Hand(HandOrder::CopyHistory(text))] = &orders[..] else { panic!("{orders:?}") };
    assert!(text.contains("Informe para la IA") && !text.contains("the report"), "{text}");

    let orders = w.state.update(Message::WentToAi { text: String::new(), went: false });
    assert!(matches!(&orders[..], [Order::Note(entry)] if !entry.ok));
}

#[test]
fn the_report_can_go_to_another_ai() {
    // neither a permission nor somebody to ask
    let mut w = Window::new();
    w.tell(M::BrainIs(Ok(Brain::None)));
    assert_eq!(w.tell(M::Copy), []);
    w.start();
    w.read(demo_check::facts());
    let copy = |w: &mut Window| match &w.tell(M::Copy)[..] {
        [Order::Check(O::Copy(text))] => text.clone(),
        orders => panic!("{orders:?}"),
    };
    let text = copy(&mut w);
    assert!(text.starts_with("Eres un experto") && text.contains(r#""key": "disk-1""#), "{text}");
    assert!(!text.contains("Mi pregunta") && w.state.dialog().is_none());
    w.tell(M::Copied(true));
    assert_eq!(w.state.check().copied(), Some(true));
    // with a question, and without the name of the person
    w.tell(M::Typing("Soy Persona. ¿Por qué?".into()));
    assert_eq!(w.state.check().copied(), None);
    let text = copy(&mut w);
    assert!(
        text.contains("Mi pregunta: Soy ***. ¿Por qué?") && !text.contains("Persona"),
        "{text}"
    );
}

#[test]
fn the_key_of_claude() {
    let mut w = Window::checked();
    w.tell(M::BrainIs(Ok(Brain::None)));
    assert!(w.state.check().wants_key());
    assert_eq!(w.tell(M::Explain), []);
    assert!(w.state.dialog().is_none(), "there is nobody to ask");
    w.tell(M::Key("hola".to_string().into()));
    assert_eq!(w.tell(M::SaveKey), []);
    assert!(w.state.check().key_problem().is_some());
    w.tell(M::Key(format!("sk-ant-test-{}", "0".repeat(40)).into()));
    assert!(matches!(w.tell(M::SaveKey)[..], [Order::Check(O::SaveKey(_))]));
    w.tell(M::BrainIs(Err(())));
    assert!(w.state.check().key_problem().is_some());
    w.tell(M::BrainIs(Ok(Brain::Own)));
    let check = w.state.check();
    assert!(!check.wants_key() && !check.is_typing_key() && check.key_problem().is_none());
    // Claude does not accept it
    w.tell(M::Explain);
    w.state.update(Message::Yes);
    w.tell(M::Said { number: 1, said: Err(Trouble::Key) });
    assert!(w.state.check().wants_key());
    w.tell(M::BrainIs(Ok(Brain::Own)));
    assert!(!w.state.check().wants_key() && w.state.check().explained().is_none());
    assert_eq!(w.tell(M::ForgetKey), [Order::Check(O::ForgetKey)]);
}

#[test]
fn a_key_can_be_added_before_the_check_and_with_our_server() {
    let mut w = Window::new();
    assert!(!w.state.check().wants_key());
    w.tell(M::WantKey);
    assert!(w.state.page() == Page::Check && w.state.check().wants_key());
    w.tell(M::NotNow);
    assert!(!w.state.check().wants_key());
    w.tell(M::WantKey);
    w.tell(M::BrainIs(Ok(Brain::Own)));
    assert!(!w.state.check().wants_key());
}

#[test]
fn the_preferences_of_the_ai() {
    let mut w = Window::with(Settings { ai: Some(true), ..Settings::default() });
    assert!(
        matches!(&w.tell(M::Model(Model::Haiku))[..], [Order::Save(s)] if s.model == Model::Haiku)
    );
    assert!(matches!(&w.tell(M::Forbid)[..], [Order::Save(s)] if s.ai.is_none()));
    assert_eq!(w.tell(M::WantKey), []);
    assert_eq!(w.state.page(), Page::Check);
}
