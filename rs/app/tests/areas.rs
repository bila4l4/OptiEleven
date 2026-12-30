//! The menu, the guide for a slow PC and the words that a person searches with.
#![cfg(feature = "demo")]

use optieleven_app::areas::Area;
use optieleven_app::check::CheckMessage;
use optieleven_app::clean::CleanMessage;
use optieleven_app::guide::{Advice, Goal};
use optieleven_app::play::GameTab;
use optieleven_app::programs::ProgramTab;
use optieleven_app::repair::RepairTab;
use optieleven_app::space::CleanTab;
use optieleven_app::spots::Spot;
use optieleven_app::state::{Dialog, Message, Page, Settings, State, Tab, Target};
use optieleven_app::tools::ToolTab;
use optieleven_core::catalog::built_in;
use optieleven_core::clean::{Junk, Side};

fn state(language: &str) -> State {
    State::new(built_in().tweaks, Settings::default(), language)
}

/// All the settings known, and the recommended ones off.
fn known() -> State {
    let mut s = state("es");
    let all = s
        .tweaks()
        .iter()
        .map(|t| (t.id.clone(), Some(!t.presets.iter().any(|preset| preset == "recommended"))))
        .collect();
    s.update(Message::Read(all));
    s
}

#[test]
fn each_part_of_the_menu_opens_and_the_menu_says_where_it_is() {
    let mut s = known();
    assert_eq!(s.area(), Some(Area::Home));
    for area in Area::ALL {
        for (spot, _) in area.parts() {
            s.update(Message::Part(*spot));
            assert_eq!((s.spot(), s.area()), (*spot, Some(area)));
        }
    }
    // from any other place too, and with a press of the menu
    for area in Area::ALL.into_iter().rev() {
        s.update(Message::Place(area.first()));
        assert_eq!((s.spot(), s.area()), (area.first(), Some(area)));
    }
}

#[test]
fn a_part_of_the_same_page_does_not_leave_it() {
    let mut s = known();
    s.update(Message::Place(Spot::Optimize(Tab::Recommended)));
    s.update(Message::Part(Spot::Optimize(Tab::Privacy)));
    assert_eq!(s.area(), Some(Area::Optimize));
    // the settings for playing are the same page in another place
    s.update(Message::Part(Spot::Games(GameTab::Mine)));
    s.update(Message::Part(Spot::Optimize(Tab::Games)));
    assert_eq!((s.page(), s.area()), (Page::Optimize, Some(Area::Games)));
}

#[test]
fn each_setting_is_in_one_part_only() {
    let s = known();
    let parts = [Tab::Performance, Tab::Looks, Tab::Games, Tab::Privacy];
    for t in s.tweaks().iter().filter(|t| !t.retired) {
        let places = parts.into_iter().filter(|tab| s.shown(*tab).iter().any(|own| own.id == t.id));
        assert_eq!(places.collect::<Vec<_>>(), [Tab::of(t)], "{}", t.id);
    }
    assert!(parts.into_iter().all(|tab| s.shown(tab).len() > 1));
}

#[test]
fn the_guide_goes_step_by_step() {
    let mut s = known();
    s.update(Message::Place(Goal::Slow.spot()));
    assert_eq!((s.page(), s.area()), (Page::Slow, None));
    assert!(Advice::ALL.into_iter().all(|step| s.step(step).is_some()), "nothing is done yet");

    // to choose what starts, and back
    s.update(Message::Step(Advice::Startup));
    assert_eq!(s.spot(), Spot::Optimize(Tab::Startup));
    assert!(s.is_guided());
    s.update(Message::Go(Page::Slow));
    assert!(!s.is_guided());
    assert_eq!(s.step(Advice::Startup), None);

    // the settings are asked there, and are done when they are applied
    s.update(Message::Step(Advice::Settings));
    assert_eq!(s.page(), Page::Slow);
    assert!(matches!(s.dialog(), Some(Dialog::Several { .. })), "{:?}", s.dialog());
    s.update(Message::No);
    assert!(s.step(Advice::Settings).is_some());
    let all = s.tweaks().iter().map(|t| (t.id.clone(), Some(true))).collect();
    s.update(Message::Read(all));
    assert_eq!(s.step(Advice::Settings), None);

    // and to delete, only when something was deleted
    s.update(Message::Step(Advice::Clean));
    assert_eq!(s.spot(), Spot::Clean(CleanTab::Junk));
    s.update(Message::Go(Page::Slow));
    assert!(s.step(Advice::Clean).is_some());
    s.update(Message::Clean(CleanMessage::Freed(Junk::Bin, Side::Person, 10)));
    assert_eq!(s.step(Advice::Clean), None);

    s.update(Message::Step(Advice::Check));
    assert_eq!(s.spot(), Spot::In(Page::Check));
    // to go somewhere else is to leave the guide
    s.update(Message::Place(Area::Games.first()));
    assert!(!s.is_guided());
}

#[test]
fn how_much_can_be_deleted_is_looked_at_only_once() {
    let mut s = known();
    let looks = |orders: Vec<_>| format!("{orders:?}").contains("Measure");
    assert!(looks(s.update(Message::Go(Page::Home))));
    assert_eq!(s.goal(Goal::Full), "Borra lo que sobra");
    for junk in Junk::ALL {
        s.update(Message::Clean(CleanMessage::Measured(junk, Some(1 << 30))));
    }
    assert!(s.goal(Goal::Full).ends_with(" para borrar"), "{}", s.goal(Goal::Full));
    assert!(!looks(s.update(Message::Go(Page::Home))));
    assert!(!looks(s.update(Message::Go(Page::Slow))));
    assert!(looks(s.update(Message::Go(Page::Clean))), "its own page always looks");
}

#[test]
fn the_search_understands_how_a_person_says_it() {
    let of = |language: &str, text: &str| {
        let mut s = state(language);
        s.update(Message::Search(text.into()));
        let found = s.suggestions();
        found.first().map(|found| found.target.clone())
    };
    let spot = |spot| Some(Target::Spot(spot));
    for (language, text, wanted) in [
        ("es", "mi ordenador va muy lento", Goal::Slow.spot()),
        ("es", "LENTO", Goal::Slow.spot()),
        ("es", "espacio", Goal::Full.spot()),
        ("es", "virus", Goal::File.spot()),
        ("es", "historial", Spot::In(Page::History)),
        ("es", "herramientas", Spot::Tools(ToolTab::Shortcuts)),
        ("es", "anuncios", Spot::Tools(ToolTab::Popups)),
        ("es", "sin internet", Spot::Repair(RepairTab::Net)),
        ("es", "desinstalar", Goal::Programs.spot()),
        ("en", "my pc is slow", Goal::Slow.spot()),
        ("en", "speed up", Goal::Slow.spot()),
        ("fr", "mon ordinateur est lent", Goal::Slow.spot()),
        ("ar", "بطيء", Goal::Slow.spot()),
    ] {
        assert_eq!(of(language, text), spot(wanted), "{language}: {text}");
    }
    assert_eq!(of("es", "qwerty"), None);
}

#[test]
fn a_result_says_where_it_is_and_can_be_chosen_by_what_is_seen() {
    let mut s = known();
    s.update(Message::Search("desinstalar".into()));
    let found = s.suggestions();
    let one = found.iter().find(|one| one.text == "Desinstalar programas").unwrap();
    assert_eq!(one.shown(), "Desinstalar programas  ·  Programas");
    let shown = one.shown();
    // the box writes the one that the arrow is on
    s.update(Message::Search(shown.clone()));
    assert_eq!(s.suggestions().len(), found.len());
    s.update(Message::Chosen(shown));
    assert_eq!(s.spot(), Spot::Programs(ProgramTab::Remove));
    // a place of the menu needs no more
    s.update(Message::Search("protec".into()));
    assert_eq!(s.suggestions()[0].shown(), "Protección");
}

#[test]
fn a_setting_that_was_searched_is_seen_in_its_place() {
    let mut s = known();
    s.update(Message::Search("extensiones de".into()));
    let text = s.suggestions()[0].shown();
    s.update(Message::Chosen(text));
    assert_eq!((s.is_one_result(), s.spot()), (true, Spot::Optimize(Tab::Looks)));
}

#[test]
fn a_look_at_the_pc_opens_where_it_is_said() {
    let mut s = known();
    s.update(Message::Place(Spot::Parts));
    assert_eq!(s.spot(), Spot::Parts);
    s.update(Message::Home(optieleven_app::home::HomeMessage::Check));
    assert_eq!(s.spot(), Spot::In(Page::Check));
    s.update(Message::Check(CheckMessage::Start));
    assert_eq!(s.area(), Some(Area::Fix));
}
