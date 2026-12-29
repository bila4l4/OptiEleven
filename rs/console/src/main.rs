//! `OptiEleven-Console.exe`: the same tweaks without a window, for the terminal and for scripts. It answers 0 when all went
//! well, 1 when it could not begin, 2 without a restore point and 3 when a tweak failed.

use std::process::ExitCode;

use optieleven_admin::environment;
use optieleven_admin::opening::open;
use optieleven_console::{HELP, Order, chosen, of_profile, table};
use optieleven_core::catalog::{Tweak, built_in};
use optieleven_core::engine::Engine;
use optieleven_core::folders::Folders;
use optieleven_core::icon::Wants;
use optieleven_core::link::{Event, Request};
use optieleven_core::ours::{self, Lock};
use optieleven_core::pipe::{person_at_the_desk, this_account};
use optieleven_core::profile;
use optieleven_core::real::RealSystem;
use optieleven_core::special::special;
use optieleven_core::store::Store;
use optieleven_core::words::{Words, language, windows_language};
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};
use windows::Win32::UI::Shell::IsUserAnAdmin;

fn main() -> ExitCode {
    let words = words();
    let Some(order) = Order::of(std::env::args().skip(1)) else {
        println!("{HELP}");
        return ExitCode::from(1);
    };
    match run(order, &words) {
        Ok(code) => ExitCode::from(code),
        Err(why) => {
            eprintln!("{}", words.t(&why));
            ExitCode::from(1)
        }
    }
}

fn words() -> Words {
    let saved = Folders::of_this_pc().ok().map(|folders| Wants::load(&folders.user));
    let saved = saved.and_then(|wants| wants.language);
    Words::new(language(saved.as_deref(), &windows_language()))
}

/// How each one is now, without administrator.
fn states(tweaks: &[Tweak]) -> Result<Vec<(String, Option<bool>)>, String> {
    let folders = Folders::of_this_pc().map_err(|e| e.message)?;
    let mut sys = RealSystem::new(Box::new(|_, _| {}));
    let person = person_at_the_desk().ok();
    let other_account = person.is_some() && person != this_account().ok();
    let mut store = Store::open(&folders.secure.join("backup.json")).map_err(|e| e.message)?;
    let engine = Engine { sys: &mut sys, store: &mut store, other_account, specials: special };
    Ok(tweaks.iter().map(|t| (t.id.clone(), engine.check(t).unwrap_or(None))).collect())
}

fn run(order: Order, words: &Words) -> Result<u8, String> {
    let is_change = order != Order::Status;
    // SAFETY: no pointers.
    if is_change && !unsafe { IsUserAnAdmin() }.as_bool() {
        return Err("Hay que ejecutarlo como administrador.".into());
    }
    // no DLL and no variable that a program of the person can put; and two at once would write the same copies
    if is_change {
        // SAFETY: no pointers.
        unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }
            .and_then(|()| environment::renew())
            .map_err(|e| e.message())?;
        let only = Lock::take("console");
        let is_open = ours::find(ours::WINDOW).or(ours::find(ours::SMALL)).is_some();
        if is_open || only.is_none() {
            return Err("Cierra OptiEleven y prueba otra vez.".into());
        }
    }
    let tweaks = built_in().tweaks;
    let states = states(&tweaks)?;
    let state = |t: &Tweak| states.iter().find(|(id, _)| *id == t.id).and_then(|(_, on)| *on);
    let ids = match order {
        Order::Status => {
            print!("{}", table(&tweaks, words, &state));
            return Ok(0);
        }
        Order::Preset(preset) => chosen(&tweaks, preset, &state),
        Order::Profile(file) => {
            let ids = profile::load(&file).map_err(|e| e.message)?;
            let (take, out) = of_profile(&tweaks, &ids, &state);
            for id in out {
                let name = tweaks.iter().find(|t| t.id == id).map_or(id, |t| words.of(&t.name));
                println!("{}: {name}", words.t("No se aplica desde aquí"));
            }
            take
        }
    };
    if ids.is_empty() {
        println!("{}", words.t("No hay nada que cambiar."));
        return Ok(0);
    }
    apply(ids, &tweaks, words)
}

fn apply(ids: Vec<String>, tweaks: &[Tweak], words: &Words) -> Result<u8, String> {
    let person = person_at_the_desk().or_else(|_| this_account()).map_err(|e| e.message)?;
    let (mut work, note) = open(person).map_err(|e| e.message)?;
    if let Some(note) = note {
        println!("{}", words.t(&note));
    }
    let name = |id: &str| {
        tweaks.iter().find(|t| t.id == id).map_or_else(|| id.to_string(), |t| words.of(&t.name))
    };
    let (mut code, mut restart) = (0, false);
    work.answer(Request::Apply { ids }, &mut |event| match event {
        Event::Point => println!("{}", words.t("Creando punto de restauración (puede tardar un minuto)...")),
        // without that safety net, nothing changes when nobody is looking
        Event::NoPoint { why } => {
            eprintln!("{}", words.t(&why));
            eprintln!("{}", words.t("Sin punto de restauración no se aplica nada. Activa la Protección del sistema en C: y vuelve a probar."));
            code = 2;
        }
        Event::Done { id, error: Some(why), .. } => {
            eprintln!("{}: {}", name(&id), words.t(&why));
            code = 3;
        }
        Event::Done { id, reboot, .. } => {
            println!("{}: {}", name(&id), words.t("Aplicado"));
            restart |= reboot;
        }
        _ => {}
    });
    if restart {
        println!("{}", words.t("Reinicia el equipo para completar los cambios."));
    }
    Ok(code)
}
