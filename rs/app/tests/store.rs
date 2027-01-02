//! The edition of the Microsoft Store: nothing in it asks for administrator permission, and nothing says that it is missing.
#![cfg(all(feature = "demo", feature = "store"))]

use optieleven_app::areas::Area;
use optieleven_app::boost::BoostTab;
use optieleven_app::check::{CheckMessage, CheckOrder};
use optieleven_app::clean::CleanMessage;
use optieleven_app::edition::report_of;
use optieleven_app::guide::Goal;
use optieleven_app::hands::HandOrder;
use optieleven_app::home::Matter;
use optieleven_app::state::{Dialog, Message, Order, Page, Settings, State, Target};
use optieleven_app::tray::TrayWork;
use optieleven_app::updates::UpdateMessage;
use optieleven_core::catalog::built_in;
use optieleven_core::check::facts::{Antivirus, Facts};
use optieleven_core::check::rules::{Fix, Place};
use optieleven_core::clean::{Junk, Side};

fn state() -> State {
    State::new(built_in().tweaks, Settings::default(), "es")
}

/// Where the menu takes to.
fn places() -> Vec<optieleven_app::spots::Spot> {
    Area::shown().iter().flat_map(|area| area.parts()).map(|(spot, _)| *spot).collect()
}

#[test]
fn our_updater_never_starts() {
    let mut s = state();
    assert!(s.update(Message::Updates(UpdateMessage::Look)).is_empty());
    assert!(s.update(Message::Updates(UpdateMessage::Bring)).is_empty());
    assert!(s.updates().around().is_none());
}

#[test]
fn what_went_to_the_ai_can_be_read() {
    let mut s = state();
    let mut all = Vec::new();
    for text in ["the first", "the last"] {
        let orders = s.update(Message::WentToAi { text: text.into(), went: true });
        let [Order::Note(entry)] = &orders[..] else { panic!("{orders:?}") };
        all.push(*entry.clone());
        s.update(Message::HistoryRead(all.clone()));
    }
    assert!(s.has_sent());
    assert!(s.update(Message::Check(CheckMessage::SeeSent)).is_empty());
    assert!(matches!(s.dialog(), Some(Dialog::Sent(text)) if text == "the last"));
}

#[test]
fn there_are_no_settings_of_windows() {
    let mut s = state();
    assert!(s.tweaks().is_empty());
    assert_eq!(s.recommended_left(), 0);
    s.update(Message::Read(Vec::new()));
    assert_eq!(s.matter(), Some(Matter::NotLooked));
}

#[test]
fn what_a_person_wants_to_do_is_in_the_menu() {
    let places = places();
    for goal in Goal::shown() {
        assert!(places.contains(&goal.spot()), "{goal:?}");
    }
}

#[test]
fn the_search_only_finds_what_is_there() {
    let places = places();
    let words = [
        "ajustes",
        "instalar",
        "desinstalar",
        "programas",
        "privacidad",
        "deshacer",
        "fps",
        "dns",
        "barra",
        "icono",
        "perfil",
        "actualizar",
        "reparar",
        "anuncios",
        "inicio",
        "encender",
        "ventanas",
        "internet",
        "espacio",
        "juegos",
    ];
    let mut found = 0;
    for word in words {
        let mut s = state();
        s.update(Message::Search(word.into()));
        for one in s.suggestions() {
            let Target::Spot(spot) = one.target else { panic!("{word}: {}", one.text) };
            assert!(places.contains(&spot), "{word}: {spot:?}");
            let gone = ["DNS", "Actualizarse", "permiso", "Perfil"];
            assert!(!gone.iter().any(|gone| one.text.contains(gone)), "{word}: {}", one.text);
            found += 1;
        }
    }
    assert!(found >= 4, "{found}");
}

#[test]
fn each_part_of_the_menu_opens_without_the_administrator_program() {
    let mut s = state();
    for spot in places() {
        let orders = s.update(Message::Place(spot));
        assert_eq!(s.spot(), spot);
        assert!(!orders.iter().any(|order| matches!(order, Order::Send(_))), "{spot:?}");
        let updates = |order: &Order| matches!(order, Order::Hand(HandOrder::Update(_)));
        assert!(!orders.iter().any(updates), "{spot:?}");
    }
}

#[test]
fn it_only_deletes_what_is_of_the_person() {
    let mut s = state();
    let all: Vec<Junk> = s.clean().items().iter().map(|item| item.junk).collect();
    assert!(all.contains(&Junk::Temp) && all.contains(&Junk::Dumps));
    assert!(all.iter().all(|junk| junk.is_of(Side::Person)));
    // all of them are measured, also the ones that are not on the page
    for junk in Junk::ALL {
        s.update(Message::Clean(CleanMessage::Measured(junk, Some(1000))));
    }
    // the bin asks first
    for junk in all.into_iter().filter(|junk| *junk != Junk::Bin) {
        s.update(Message::Clean(CleanMessage::Measured(junk, Some(1000))));
        s.update(Message::Clean(CleanMessage::Pick(junk, true)));
    }
    s.update(Message::Clean(CleanMessage::Pick(Junk::Bin, false)));
    let orders = s.update(Message::Clean(CleanMessage::Start));
    assert!(!orders.is_empty());
    assert!(orders.iter().all(|order| matches!(order, Order::Hand(_))), "{orders:?}");
}

#[test]
fn the_antivirus_is_turned_on_in_windows() {
    let antivirus = Antivirus { defender: false, ..Antivirus::default() };
    let facts = Facts { antivirus: Some(antivirus), ..Facts::default() };
    let report = report_of(&facts);
    let point = report.points.iter().find(|point| point.key == "antivirus").expect("it is off");
    assert_eq!(point.fix, Some(Fix::Open(Place::Security)));

    let mut s = state();
    let orders = s.update(Message::Check(CheckMessage::Start));
    let Some(Order::Check(CheckOrder::Look { number })) = orders.first() else {
        panic!("{orders:?}")
    };
    let number = *number;
    s.update(Message::Check(CheckMessage::Read {
        number,
        facts: Box::new(facts),
        private: Default::default(),
    }));
    let orders = s.update(Message::Check(CheckMessage::Fix("antivirus".into())));
    assert!(matches!(orders[..], [Order::Check(CheckOrder::Open(Place::Security))]), "{orders:?}");
}

#[test]
fn the_small_window_has_no_session_of_game() {
    assert!(!BoostTab::here().contains(&BoostTab::Play));
    assert_eq!(BoostTab::here().len(), BoostTab::ALL.len() - 1);
    assert_eq!(BoostTab::named("play"), None);
}

#[test]
fn settings_look_at_the_icon() {
    let orders = state().update(Message::Go(Page::Settings));
    let looks = |order: &Order| matches!(order, Order::Hand(HandOrder::Tray(TrayWork::Look)));
    assert!(orders.iter().any(looks));
}
