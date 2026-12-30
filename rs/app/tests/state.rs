//! What the window does with each thing that happens, without a window.

use optieleven_app::check::CheckOrder;
use optieleven_app::hands::HandOrder;
use optieleven_app::state::{
    Dialog, Gone, Message, Order, OurPage, Page, Progress, Settings, State, Tab, Target,
};
use optieleven_core::catalog::built_in;
use optieleven_core::history::Entry;
use optieleven_core::link::{Event, Request};

fn state() -> State {
    let mut state = State::new(built_in().tweaks, Settings::default(), "es-ES");
    let off = state.tweaks().iter().map(|t| (t.id.clone(), Some(false))).collect();
    assert_eq!(state.update(Message::Read(off)), []);
    state
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn apply(list: &[&str]) -> Order {
    Order::Send(Request::Apply { ids: ids(list) })
}

fn undo(list: &[&str]) -> Order {
    Order::Send(Request::Undo { ids: ids(list) })
}

fn switch(id: &str, on: bool) -> Message {
    Message::Switch(id.into(), on)
}

fn done(id: &str, state: Option<bool>, error: Option<&str>) -> Message {
    let error = error.map(str::to_string);
    Message::Admin(Event::Done { id: id.into(), state, error, reboot: false })
}

/// The answer of the administrator program when all goes well.
fn all_done(state: &mut State, list: &[&str], on: bool) -> Vec<Order> {
    for id in list {
        state.update(Message::Admin(Event::Step { id: id.to_string() }));
        state.update(done(id, Some(on), None));
    }
    state.update(Message::Admin(Event::End))
}

#[test]
fn a_switch_changes_only_its_row() {
    let mut s = state();
    assert_eq!(s.update(switch("ui-ext", true)), [apply(&["ui-ext"])]);
    assert!(s.row("ui-ext").busy && !s.row("ui-endtask").busy);
    assert_eq!(s.row("ui-ext").wanted, Some(true));
    assert!(s.steps().is_none(), "one change does not need the panel of steps");
    assert_eq!(all_done(&mut s, &["ui-ext"], true), [Order::ReadHistory]);
    let row = s.row("ui-ext");
    assert_eq!((row.on, row.busy, row.problem.clone()), (Some(true), false, None));
}

#[test]
fn the_notice_undoes_it() {
    let mut s = state();
    s.update(switch("ui-ext", true));
    all_done(&mut s, &["ui-ext"], true);
    let notice = s.notice().unwrap();
    assert!(notice.text.contains("Extensiones de archivo visibles"), "{}", notice.text);
    assert_eq!(s.update(Message::UndoNotice), [undo(&["ui-ext"])]);
    assert!(s.notice().is_none());
    assert_eq!(s.update(Message::UndoNotice), []);
    all_done(&mut s, &["ui-ext"], false);
    assert_eq!(s.row("ui-ext").on, Some(false));
}

#[test]
fn quick_presses_run_once_and_in_order() {
    let mut s = state();
    assert_eq!(s.update(switch("ui-ext", true)), [apply(&["ui-ext"])]);
    // the same one again while it works, and another one, which waits
    assert_eq!(s.update(switch("ui-ext", false)), []);
    assert_eq!(s.update(switch("ui-endtask", true)), []);
    assert!(s.row("ui-endtask").busy);
    let orders = all_done(&mut s, &["ui-ext"], true);
    assert_eq!(orders, [Order::ReadHistory, apply(&["ui-endtask"])]);
    // a press on what is already so does nothing
    assert_eq!(s.update(switch("ui-ext", true)), []);
}

#[test]
fn a_switch_during_apply_all_waits_or_is_already_in() {
    let mut s = state();
    s.update(Message::ApplyAll);
    let orders = s.update(Message::Yes);
    let [Order::Send(Request::Apply { ids: all })] = &orders[..] else { panic!("{orders:?}") };
    assert!(all.contains(&"ui-ext".to_string()) && !all.contains(&"ui-context".to_string()));
    assert_eq!(s.update(switch("ui-ext", true)), []);
    assert_eq!(s.update(switch("ui-context", true)), []);
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let orders = all_done(&mut s, &all, true);
    assert_eq!(orders, [Order::ReadHistory, apply(&["ui-context"])]);
}

#[test]
fn apply_all_asks_and_shows_its_steps() {
    let mut s = state();
    let left = s.recommended_left();
    assert!(left > 10, "{left}");
    assert_eq!(s.update(Message::ApplyAll), []);
    let Some(Dialog::Several { names, .. }) = s.dialog() else { panic!("{:?}", s.dialog()) };
    assert_eq!(names.len(), left);
    s.update(Message::No);
    assert!(s.dialog().is_none() && s.steps().is_none());
    s.update(Message::ApplyAll);
    s.update(Message::Yes);
    s.update(Message::Admin(Event::Point));
    assert_eq!(s.steps().unwrap().point, Some(Progress::Doing));
    let first = s.steps().unwrap().items[0].id.clone();
    s.update(Message::Admin(Event::Step { id: first.clone() }));
    assert_eq!(s.steps().unwrap().point, Some(Progress::Done));
    assert_eq!(s.steps().unwrap().items[0].progress, Progress::Doing);
    s.update(done(&first, Some(false), Some("acceso denegado")));
    assert_eq!(s.steps().unwrap().items[0].progress, Progress::Failed);
    assert_eq!(s.steps().unwrap().items[1].progress, Progress::Waiting);
    s.update(Message::Admin(Event::End));
    assert!(s.steps().is_none());
}

#[test]
fn what_has_no_undo_or_needs_a_restart_asks_first() {
    let mut s = state();
    assert_eq!(s.update(switch("app-onedrive", true)), []);
    assert!(matches!(s.dialog(), Some(Dialog::NoWayBack { .. })), "{:?}", s.dialog());
    assert!(!s.row("app-onedrive").busy);
    assert_eq!(s.update(Message::No), []);
    s.update(switch("perf-faststartup", true));
    assert!(matches!(s.dialog(), Some(Dialog::Restart { .. })), "{:?}", s.dialog());
    assert_eq!(s.update(Message::Yes), [apply(&["perf-faststartup"])]);
}

#[test]
fn one_that_fails_goes_back_and_says_why() {
    let mut s = state();
    s.update(switch("ui-ext", true));
    s.update(done("ui-ext", Some(false), Some("acceso denegado")));
    s.update(Message::Admin(Event::End));
    let row = s.row("ui-ext");
    assert_eq!((row.on, row.busy), (Some(false), false));
    assert_eq!(row.problem.as_deref(), Some("acceso denegado"));
    assert!(s.notice().is_none_or(|n| n.undo.is_none()));
    // and the next try starts clean
    s.update(switch("ui-ext", true));
    assert_eq!(s.row("ui-ext").problem, None);
}

#[test]
fn saying_no_to_windows_changes_nothing() {
    let mut s = state();
    s.update(switch("ui-ext", true));
    s.update(switch("ui-endtask", true));
    assert_eq!(s.update(Message::AdminGone(Gone::Refused)), []);
    for id in ["ui-ext", "ui-endtask"] {
        assert_eq!((s.row(id).on, s.row(id).busy), (Some(false), false));
    }
    assert!(s.row("ui-ext").problem.is_some());
    // it can be tried again
    assert_eq!(s.update(switch("ui-ext", true)), [apply(&["ui-ext"])]);
}

#[test]
fn if_the_administrator_program_dies_the_rows_are_read_again() {
    let mut s = state();
    s.update(switch("ui-ext", true));
    s.update(switch("ui-endtask", true));
    let orders = s.update(Message::AdminGone(Gone::Lost));
    assert_eq!(orders, [Order::Read(ids(&["ui-ext", "ui-endtask"])), Order::ReadHistory]);
    assert!(!s.row("ui-ext").busy && s.row("ui-ext").problem.is_some());
    // when nothing was being done, nobody has to know
    assert_eq!(s.update(Message::AdminGone(Gone::Lost)), []);
}

#[test]
fn it_cannot_start_without_undo_copies() {
    let mut s = state();
    s.update(switch("ui-ext", true));
    s.update(Message::Admin(Event::CannotStart { why: "La carpeta".into() }));
    assert_eq!(s.row("ui-ext").problem.as_deref(), Some("La carpeta"));
    assert!(!s.row("ui-ext").busy);
}

#[test]
fn without_a_restore_point_it_asks() {
    for yes in [true, false] {
        let mut s = state();
        s.update(switch("ui-ext", true));
        s.update(switch("ui-endtask", true));
        s.update(Message::Admin(Event::Point));
        assert!(s.steps().unwrap().point.is_some(), "it can take a minute: it is shown");
        assert_eq!(s.update(Message::Admin(Event::NoPoint { why: "Apagada".into() })), []);
        assert!(matches!(s.dialog(), Some(Dialog::NoPoint { why }) if why == "Apagada"));
        if yes {
            assert_eq!(s.update(Message::Yes), [Order::Send(Request::GoOnWithoutPoint)]);
            assert!(s.row("ui-ext").busy);
        } else {
            assert_eq!(s.update(Message::No), []);
            assert!(!s.row("ui-ext").busy && !s.row("ui-endtask").busy);
            assert_eq!(s.row("ui-ext").on, Some(false));
            assert_eq!(s.update(switch("ui-ext", true)), [apply(&["ui-ext"])]);
        }
    }
}

#[test]
fn what_cannot_be_read_is_not_off() {
    let mut s = state();
    let before = s.recommended_left();
    s.update(Message::Read(vec![("ui-ext".into(), None)]));
    assert_eq!(s.row("ui-ext").on, None);
    assert_eq!(s.recommended_left(), before - 1, "it is not counted as missing");
    // it can still be applied
    assert_eq!(s.update(switch("ui-ext", true)), [apply(&["ui-ext"])]);
}

#[test]
fn a_late_reading_does_not_undo_what_is_being_done() {
    let mut s = state();
    s.update(switch("ui-ext", true));
    s.update(Message::Read(vec![("ui-ext".into(), Some(false))]));
    assert!(s.row("ui-ext").busy);
    assert_eq!(s.row("ui-ext").wanted, Some(true));
}

#[test]
fn every_active_tweak_is_in_a_tab() {
    let s = state();
    let mut seen: Vec<String> = Vec::new();
    for tab in [Tab::Performance, Tab::Looks, Tab::Games, Tab::Privacy] {
        assert!(!s.shown(tab).is_empty());
        seen.extend(s.shown(tab).iter().map(|t| t.id.clone()));
    }
    seen.sort();
    let mut active: Vec<_> =
        s.tweaks().iter().filter(|t| !t.retired).map(|t| t.id.clone()).collect();
    active.sort();
    assert_eq!(seen, active);
    assert!(s.shown(Tab::Recommended).iter().all(|t| t.presets.contains(&"recommended".into())));
}

#[test]
fn a_retired_one_is_seen_only_by_who_has_it() {
    let mut s = state();
    let retired = |s: &State| s.shown(Tab::Privacy).iter().any(|t| t.retired);
    assert!(!retired(&s));
    let id = s
        .tweaks()
        .iter()
        .find(|t| t.retired && t.reversible && t.category == "Privacidad")
        .unwrap()
        .id
        .clone();
    s.update(Message::Read(vec![(id.clone(), Some(true))]));
    assert!(retired(&s));
    assert_eq!(s.update(switch(&id, false)), [undo(&[&id])]);
}

#[test]
fn the_search_finds_without_accents_and_in_english() {
    let mut s = state();
    let mut find = |text: &str| {
        s.update(Message::Search(text.into()));
        s.suggestions().iter().map(|found| found.target.clone()).collect::<Vec<_>>()
    };
    let ext = Target::Tweak("ui-ext".into());
    assert!(find("extensión").contains(&ext));
    assert!(find("EXTENSIONES DE").contains(&ext));
    assert!(find("file ext").contains(&ext));
    assert!(find("deshacer").contains(&Target::Spot(Spot::In(Page::History))));
    assert!(find("").is_empty());
    assert!(find("zzzz").is_empty());
}

#[test]
fn choosing_a_result_goes_to_it() {
    let mut s = state();
    s.update(Message::Go(Page::History));
    s.update(Message::Search("extensiones".into()));
    let text = s.suggestions()[0].text.clone();
    s.update(Message::Chosen(text));
    assert_eq!(s.page(), Page::Optimize);
    let shown: Vec<_> = s.rows().iter().map(|t| t.id.clone()).collect();
    assert_eq!(shown, ["ui-ext"]);
    s.update(Message::Pick(Tab::Games));
    assert!(s.rows().len() > 1);
}

#[test]
fn enter_looks_for_what_is_written_also_when_the_last_letters_come_late() {
    let mut s = state();
    s.update(Message::Search("archivo".into()));
    assert_eq!(s.suggestions()[0].target, Target::Spot(Spot::In(Page::Files)));
    s.update(Message::Chosen("extensiones".into()));
    assert_eq!(s.page(), Page::Optimize);
    // and what nothing matches goes nowhere
    s.update(Message::Search("historial".into()));
    s.update(Message::Chosen("zzzz".into()));
    assert_eq!(s.page(), Page::Optimize);
}

fn entry(id: &str, action: &str, ok: bool) -> Entry {
    Entry {
        time: "2026-12-28T10:00:00".into(),
        source: "tweak".into(),
        action: action.into(),
        id: id.into(),
        ok,
        ..Entry::default()
    }
}

#[test]
fn the_history_undoes_only_what_is_still_applied() {
    let mut s = state();
    s.update(Message::Read(vec![
        ("ui-ext".into(), Some(true)),
        ("app-onedrive".into(), Some(true)),
    ]));
    s.update(Message::HistoryRead(vec![
        entry("ui-ext", "apply", true),
        entry("ui-ext", "apply", true),
        entry("ui-endtask", "apply", true),
        entry("app-onedrive", "apply", true),
        entry("ui-ext", "apply", false),
    ]));
    let days = s.history();
    assert_eq!(days.len(), 1);
    let can: Vec<_> = days[0].entries.iter().map(|e| (e.id.as_str(), e.can_undo)).collect();
    assert_eq!(
        can,
        [
            ("ui-ext", false),
            ("app-onedrive", false),
            ("ui-endtask", false),
            ("ui-ext", true),
            ("ui-ext", false)
        ],
        "the newest first, and one Undo for each tweak"
    );
    assert_eq!(s.update(Message::UndoEntry("ui-ext".into())), [undo(&["ui-ext"])]);
}

#[test]
fn a_restart_that_is_pending_is_said() {
    let mut s = state();
    s.update(switch("game-hags", true));
    s.update(Message::Yes);
    let event =
        Event::Done { id: "game-hags".into(), state: Some(true), error: None, reboot: true };
    s.update(Message::Admin(event));
    s.update(Message::Admin(Event::End));
    assert!(s.restart_pending());
}

#[test]
fn removing_xbox_reads_its_notice_too() {
    let mut s = state();
    s.update(switch("app-xbox", true));
    s.update(Message::Yes);
    let orders = all_done(&mut s, &["app-xbox"], true);
    assert_eq!(orders, [Order::Read(ids(&["app-xbox-popup"])), Order::ReadHistory]);
}

#[test]
fn the_language_changes_at_once_and_is_kept() {
    let mut s = state();
    assert_eq!(s.t("Historial"), "Historial");
    let orders = s.update(Message::Language("fr".into()));
    assert_eq!(s.t("Historial"), "Historique");
    let [Order::Save(settings)] = &orders[..] else { panic!("{orders:?}") };
    assert_eq!(settings.language.as_deref(), Some("fr"));
}

#[test]
fn the_settings_of_older_versions_are_kept() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("lang.txt"), "fr").unwrap();
    std::fs::write(folder.path().join("theme.txt"), "Dark chosen").unwrap();
    let old = Settings::load(folder.path(), &[]);
    assert_eq!(old.language.as_deref(), Some("fr"));
    assert_eq!(old.theme, optieleven_app::state::Theme::Dark);
    let new = Settings { language: Some("ar".into()), ..old };
    new.save(folder.path()).unwrap();
    assert_eq!(Settings::load(folder.path(), &[]), new);
}

use optieleven_app::areas::Area;
use optieleven_app::guide::{Advice, Goal};
use optieleven_app::programs::Sort;
use optieleven_app::spots::Spot;
use optieleven_core::clean::Junk;
use optieleven_core::disk::kinds::Kind;
use optieleven_core::programs::list::GROUPS;

#[test]
fn the_texts_that_the_other_test_cannot_find_are_translated() {
    let names = Area::ALL.into_iter().flat_map(|area| {
        let own = [area.name(), area.short(), area.about()].into_iter();
        own.chain(area.parts().iter().map(|(_, name)| *name)).filter(|text| !text.is_empty())
    });
    let guide = Goal::ALL.map(Goal::name).into_iter().chain(Advice::ALL.map(Advice::name));
    let names = names.chain(guide).chain(Advice::ALL.map(Advice::button));
    let gone = [Gone::Refused, Gone::NotFound, Gone::Lost].map(Gone::why);
    let actions = ["Aplicado", "Deshecho", "No se pudo"];
    let states = [
        "Deshaciendo…",
        "Aplicando…",
        "Quitado",
        "Activado",
        "Desactivado",
        "No se sabe",
        "Tema",
        "Claro u oscuro.",
        "Color",
        "Se ve la próxima vez que abras OptiEleven.",
        "Idioma",
        "Cambia al momento.",
        "Como Windows",
        "Claro",
        "Oscuro",
        "Verde de OptiEleven",
        "El de Windows",
    ];
    const TOOLS: [&str; 24] = [
        "Actualizado",
        "Archivo",
        "Borrar",
        "Carpeta",
        "Desinstalado",
        "Desinstalar",
        "Instalado",
        "Instalar",
        "Listo",
        "Orden",
        "Probar",
        "Recuperado",
        "Recuperar",
        "Registro",
        "Servicio",
        "Todos",
        "Encendiendo…",
        "Apagando…",
        "Se abre",
        "No se abre",
        "liberados",
        "Nada",
        "Ha cambiado desde que se miró.",
        "Es la última copia que queda.",
    ];
    let kinds = Kind::ALL.map(Kind::name).into_iter();
    let junk = Junk::ALL.into_iter().flat_map(optieleven_app::clean::words);
    let programs = Sort::ALL.map(Sort::name).into_iter().chain(GROUPS.iter().map(|g| g.name));
    let texts: Vec<_> = names
        .chain(programs)
        .chain(gone)
        .chain(actions)
        .chain(states)
        .chain(junk)
        .chain(kinds)
        .chain(TOOLS)
        .chain(repairs())
        .chain(play())
        .chain(tools())
        .chain(boost())
        .collect();
    for language in ["en", "fr", "ar"] {
        let words = optieleven_core::words::Words::new(language);
        let missing: Vec<_> = texts.iter().filter(|text| !words.has(text)).collect();
        assert!(missing.is_empty(), "{language}: {missing:#?}");
    }
}

/// Of the small window.
fn boost() -> Vec<&'static str> {
    use optieleven_app::boost::{BoostTab, Scan, scan_words};
    use optieleven_core::files::answer::Defender;
    let ends = [Defender::Clean, Defender::Threat(None), Defender::Off, Defender::Failed];
    let mut all: Vec<_> = BoostTab::ALL.map(BoostTab::name).into();
    all.extend([Scan::Idle, Scan::Going].iter().map(scan_words));
    all.extend(ends.into_iter().map(|end| scan_words(&Scan::Ended(end))));
    all
}

/// Of the page of tools and of the floating bar.
fn tools() -> Vec<&'static str> {
    use optieleven_app::tools::words;
    use optieleven_core::tools::{defaults, toolbox::Tool};
    let mut all: Vec<_> = defaults::Kind::ALL.map(defaults::Kind::name).into();
    all.extend(Tool::ALL.map(|tool| words(tool)[0]));
    all.extend(optieleven_app::tray::BAR);
    all
}

fn play() -> Vec<&'static str> {
    use optieleven_app::play::{limit_words, warnings};
    use optieleven_core::fps::{Limit, Measure};
    use optieleven_core::session::{APPS, Rest};
    let mut all: Vec<_> = APPS.iter().map(|app| app.about).collect();
    all.extend(["Enlace móvil", "Navegadores"]);
    // the name of that service is the same in every language
    all.extend(Rest::ALL.into_iter().flat_map(Rest::words).filter(|text| *text != "SysMain"));
    let limits = [Limit::Graphics, Limit::Cap, Limit::Processor, Limit::Nothing];
    all.extend(limits.into_iter().flat_map(limit_words));
    let worst = Measure {
        vram: Some(99.0),
        vram_gb: Some(8.0),
        free_gb: Some(0.5),
        temp: Some(90.0),
        ..Measure::default()
    };
    all.extend(warnings(&worst).into_iter().map(|(text, _)| text));
    all.extend(["Empezada", "Terminada", "antivirus de Windows", "servicios de Windows"]);
    all.push("búsqueda de Windows");
    all
}

fn repairs() -> Vec<&'static str> {
    use optieleven_app::{repair, spots};
    use optieleven_core::network::dns::Dns;
    use optieleven_core::network::lag::Verdict;
    use optieleven_core::repair::crashes::{Crash, Kind};
    use optieleven_core::repair::{Ending, Repair};
    let mut all = Vec::new();
    let endings = [Ending::Nothing, Ending::Fixed, Ending::Stays, Ending::Restart, Ending::Done];
    for one in Repair::ALL {
        all.extend(repair::words(one));
        all.push(one.text());
        all.extend(endings.map(|ending| repair::result(one, ending)));
    }
    let verdicts = [Verdict::Fine, Verdict::NoInternet, Verdict::Nobody, Verdict::Unknown];
    all.extend(verdicts.map(repair::says));
    all.extend([Verdict::Outside, Verdict::Wifi, Verdict::Cable].map(repair::says));
    all.extend([0.0, 40.0, 90.0].map(repair::busy));
    all.extend(spots::all().into_iter().map(|(name, ..)| name));
    for dns in Dns::ALL.into_iter().chain([Dns::Own]) {
        all.extend([dns.text(), spots::dns_words(dns)[1]]);
    }
    let blues = [0x116, 0x124, 0x1A, 0x7A, 0xA, 1].map(Kind::Blue);
    let rest = [Kind::Hardware, Kind::Disk, Kind::Graphics, Kind::Power, Kind::Held, Kind::Memory];
    let modules = [None, Some("nvwgf2.dll"), Some("overlay.dll"), Some("a.dll"), Some("ntdll.dll")];
    let kinds = blues.into_iter().chain(rest).map(|kind| (kind, None));
    for (kind, module) in kinds.chain(modules.map(|module| (Kind::Program, module))) {
        let module = module.map(Into::into);
        let told = repair::tell(&Crash { kind, name: "a".into(), module, count: 1, last: 0 });
        all.extend(told.title.map(|(title, _)| title));
        all.push(told.text.0);
    }
    all.extend([
        "Automático",
        "Los que tenías",
        "Reparado",
        "Cambiado",
        "Copiado",
        "Hoy",
        "Ayer",
        "Arreglar",
        "Repetir",
        "Medir",
        "Parar",
        "Usar",
        "Copiar",
        "Subida",
        "Descarga",
        "Ping",
        "Jitter",
        "Router",
        "sin respuesta",
        "Esa reparación no es de Windows.",
        "Windows no pudo comprobar sus archivos. Reinicia y prueba otra vez.",
        "Windows no pudo restablecer la red.",
        "Windows no encontró archivos buenos con los que reparar. Comprueba tu Internet y prueba otra vez.",
        "Windows tiene cambios a medias. Reinicia y prueba otra vez.",
        "No queda sitio en el disco.",
        "Windows no pudo reparar sus archivos. Reinicia y prueba otra vez.",
        "No hay ninguna conexión.",
        "No se pudo guardar cómo estaba.",
        "Cloudflare ha recibido demasiadas pruebas seguidas. Espera unos minutos.",
        "No se pudo conectar con Cloudflare. Comprueba tu Internet y prueba otra vez.",
    ]);
    all
}

#[test]
fn enter_opens_the_first_result() {
    let mut s = state();
    s.update(Message::Search("extens".into()));
    s.update(Message::Chosen("extens".into()));
    assert_eq!(s.rows().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["ui-ext"]);
    assert_eq!(s.search(), "");

    s.update(Message::Search("zzzz".into()));
    s.update(Message::Chosen("zzzz".into()));
    assert_eq!(s.search(), "zzzz", "nothing found: it stays to be corrected");
}

#[test]
fn the_arrows_go_through_all_the_results() {
    let mut s = state();
    s.update(Message::Search("windows".into()));
    let found: Vec<String> = s.suggestions().into_iter().map(|found| found.text).collect();
    assert!(found.len() > 2);
    // the box writes the one that the arrow is on
    s.update(Message::Search(found[1].clone()));
    assert_eq!(s.search(), found[1]);
    let now: Vec<String> = s.suggestions().into_iter().map(|found| found.text).collect();
    assert_eq!(now, found);
}

#[test]
fn the_history_is_copied_without_the_name_of_the_person() {
    let mut s = state();
    let entry = |id: &str, ok: bool, error: Option<&str>| Entry {
        time: "2026-12-28T10:05:00".into(),
        id: id.into(),
        action: "apply".into(),
        ok,
        error: error.map(str::to_string),
        ..Entry::default()
    };
    s.update(Message::HistoryRead(vec![
        entry("ui-ext", true, None),
        entry(
            "one",
            false,
            Some(r#"No hay C:\Users\Ana López\a.txt ni "c:/users/Ana López" aquí"#),
        ),
        entry("two", false, Some(r"C:\USERS\Ana López\b y D:\Myusers\c")),
    ]));
    let orders = s.update(Message::CopyHistory);
    let [Order::Hand(HandOrder::CopyHistory(text))] = &orders[..] else { panic!("{orders:?}") };
    assert!(text.contains("2026-12-28") && text.contains("10:05 · "), "{text}");
    assert!(text.contains("Aplicado") && text.contains("No se pudo"), "{text}");
    assert!(!text.contains("Ana") && !text.contains("López"), "{text}");
    assert!(text.contains(r"C:\Users\…\a.txt") && text.contains(r"D:\Myusers\c"), "{text}");
    s.update(Message::HistoryCopied(true));
    assert_eq!(s.copied(), Some(true));
    s.update(Message::Go(Page::History));
    assert_eq!(s.copied(), None);
}

#[test]
fn our_pages_open_in_the_browser_and_nothing_else_happens() {
    let mut s = state();
    for (page, url) in [
        (OurPage::Opinions, "https://github.com/bila4l4/OptiEleven/discussions"),
        (OurPage::Project, "https://github.com/bila4l4/OptiEleven"),
    ] {
        assert_eq!(s.update(Message::Browse(page)), [Order::Check(CheckOrder::Browse(url))]);
    }
}
