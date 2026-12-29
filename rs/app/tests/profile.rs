//! What is in Settings for all the tweaks together: profiles, the restore point and the technical details.
#![cfg(feature = "demo")]

use optieleven_app::hands::HandOrder;
use optieleven_app::profile::{ProfileMessage, ProfileWork, Restore};
use optieleven_app::state::{Dialog, Message, Order, Settings, State};
use optieleven_core::catalog::built_in;
use optieleven_core::engine::Change;
use optieleven_core::history::Entry;
use optieleven_core::link::{Event, Request};

/// All of them known, and only these on.
fn with_on(on: &[&str]) -> State {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es");
    let all = state.tweaks().iter().map(|t| (t.id.clone(), Some(on.contains(&&*t.id)))).collect();
    state.update(Message::Read(all));
    state
}

fn say(state: &mut State, message: ProfileMessage) -> Vec<Order> {
    state.update(Message::Profile(message))
}

fn ids(all: &[&str]) -> Vec<String> {
    all.iter().map(|id| id.to_string()).collect()
}

fn notice(state: &State) -> &str {
    &state.notice().unwrap().text
}

#[test]
fn saves_what_is_on() {
    let mut s = with_on(&["ui-ext"]);
    let orders = say(&mut s, ProfileMessage::Save);
    assert_eq!(orders, [Order::Hand(HandOrder::Profile(ProfileWork::Save(ids(&["ui-ext"]))))]);
    say(&mut s, ProfileMessage::Saved(Ok("mine.json".into())));
    assert_eq!(notice(&s), "Perfil guardado: mine.json");
    let mut none = with_on(&[]);
    assert_eq!(say(&mut none, ProfileMessage::Save), []);
    assert_eq!(notice(&none), "Todavía no tienes ningún ajuste activado.");
}

#[test]
fn a_profile_is_shown_before_it_is_applied() {
    let mut s = with_on(&["ui-ext"]);
    let one_way = s.tweaks().iter().find(|t| !t.reversible && !t.retired).unwrap().id.clone();
    let retired = s.tweaks().iter().find(|t| t.retired).unwrap().id.clone();
    let file = ids(&["ui-ext", "ui-endtask", &one_way, &retired, "of another version"]);
    assert_eq!(say(&mut s, ProfileMessage::Loaded(Ok(file))), []);
    let Some(Dialog::Several { names, .. }) = s.dialog() else { panic!("{:?}", s.dialog()) };
    assert_eq!(names.len(), 1, "{names:?}");
    let orders = s.update(Message::Yes);
    assert_eq!(orders, [Order::Send(Request::Apply { ids: ids(&["ui-endtask"]) })]);
}

#[test]
fn a_profile_with_nothing_new_or_that_is_not_one() {
    let mut s = with_on(&["ui-ext"]);
    say(&mut s, ProfileMessage::Loaded(Ok(ids(&["ui-ext"]))));
    assert!(s.dialog().is_none());
    assert_eq!(notice(&s), "Ya tienes todo lo de ese perfil.");
    let why = "El archivo no es un perfil de OptiEleven.";
    say(&mut s, ProfileMessage::Loaded(Err(why.into())));
    assert_eq!(notice(&s), why);
}

#[test]
fn a_restore_point_says_how_it_goes() {
    let mut s = with_on(&[]);
    assert_eq!(s.update(Message::Point), [Order::Send(Request::Point)]);
    assert_eq!(*s.point(), Restore::Making);
    assert_eq!(s.update(Message::Point), [], "only one at a time");
    let done = |error: Option<&str>| {
        let (id, error) = ("point".into(), error.map(str::to_string));
        Message::Admin(Event::Done { id, state: Some(error.is_none()), error, reboot: false })
    };
    s.update(done(None));
    s.update(Message::Admin(Event::End));
    assert_eq!(*s.point(), Restore::Made);
    assert!(s.notice().is_none() && s.steps().is_none());
    s.update(Message::Point);
    s.update(done(Some("acceso denegado")));
    s.update(Message::Admin(Event::End));
    assert_eq!(*s.point(), Restore::Failed("acceso denegado".into()));
}

#[test]
fn a_restore_point_that_the_person_did_not_allow() {
    use optieleven_app::state::Gone;
    let mut s = with_on(&[]);
    s.update(Message::Point);
    s.update(Message::AdminGone(Gone::Refused));
    assert!(matches!(s.point(), Restore::Failed(_)), "{:?}", s.point());
}

#[test]
fn the_technical_details_are_only_for_who_wants_them() {
    let mut s = with_on(&[]);
    let change = Change { what: "HKCU:\\K\\N".into(), before: "1".into(), after: "0".into() };
    let entry = Entry {
        time: "2026-12-29T10:00:00".into(),
        action: "apply".into(),
        id: "ui-ext".into(),
        ok: true,
        changes: vec![change],
        ..Entry::default()
    };
    s.update(Message::HistoryRead(vec![entry]));
    let of = |s: &State| {
        let t = s.tweaks().iter().find(|t| t.id == "ui-ext").unwrap();
        (s.technical(t), s.history()[0].entries[0].changes.clone())
    };
    assert_eq!(of(&s), (vec![], vec![]));
    let orders = s.update(Message::Details(true));
    assert!(matches!(&orders[..], [Order::Save(settings)] if settings.details));
    let (tweak, history) = of(&s);
    assert!(tweak[0].ends_with(r"\Explorer\Advanced\HideFileExt = 0"), "{tweak:?}");
    assert_eq!(history, [r"HKCU:\K\N: 1 → 0"]);
    // each tweak says something
    for t in s.tweaks() {
        assert!(!s.technical(t).is_empty(), "{}", t.id);
    }
}

#[test]
fn the_search_finds_them() {
    use optieleven_app::state::Page;
    for (text, name) in [("backup", "Punto de restauración"), ("exportar", "Perfil")] {
        let mut s = with_on(&[]);
        s.update(Message::Search(text.into()));
        assert!(s.suggestions().iter().any(|found| found.text == name), "{text}");
        s.update(Message::Chosen(name.into()));
        assert_eq!(s.page(), Page::Settings);
    }
}
