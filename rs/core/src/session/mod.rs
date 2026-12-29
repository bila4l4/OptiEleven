//! The game session: what is closed and paused while the person plays, and how it comes back.
//!
//! The programs are of the person, and the window closes them and opens them again. The services and the power mode are of the
//! administrator program, which writes down each one before it changes it.

pub mod person;

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::special::BEST_PERFORMANCE;
use crate::system::{Error, Result, System};
use crate::time;

/// A program that can wait while the person plays.
#[derive(Debug, PartialEq, Eq)]
pub struct App {
    pub name: &'static str,
    /// The ones that open it again, and with what, so that no window comes out. In lower case.
    pub opens: &'static [(&'static str, &'static str)],
    /// The rest of what it runs.
    pub others: &'static [&'static str],
    /// Closed if the person has not said otherwise.
    pub usual: bool,
    /// It can be running without anybody having opened it: then it is left alone.
    pub needs_window: bool,
    /// What the person has to know. In Spanish.
    pub about: &'static str,
}

const fn app(
    name: &'static str,
    opens: &'static [(&'static str, &'static str)],
    others: &'static [&'static str],
    usual: bool,
    about: &'static str,
) -> App {
    App { name, opens, others, usual, needs_window: false, about }
}

const RESTORE: &str = "--restore-last-session";

pub const APPS: [App; 15] = [
    app("OneDrive", &[("onedrive.exe", "/background")], &[], true, "Sincronización de archivos"),
    app(
        "Microsoft Teams",
        &[("ms-teams.exe", ""), ("teams.exe", "")],
        &[],
        true,
        "Chat de trabajo",
    ),
    // Windows opens these two by itself
    app("Widgets", &[], &["widgets.exe", "widgetservice.exe"], true, "Noticias y tiempo"),
    app("Enlace móvil", &[], &["phoneexperiencehost.exe"], true, "Conexión con el móvil"),
    app(
        "Adobe Creative Cloud",
        &[("creative cloud.exe", "--showwindow=false --onOSstartup=true")],
        &["ccxprocess.exe", "adobeipcbroker.exe", "coresync.exe"],
        true,
        "Actualizador y sincronización",
    ),
    app(
        "Docker Desktop",
        &[("docker desktop.exe", "")],
        &["com.docker.backend.exe"],
        true,
        "Contenedores y su máquina virtual",
    ),
    app("Google Drive", &[("googledrivefs.exe", "")], &[], false, "Sincronización de archivos"),
    app("Dropbox", &[("dropbox.exe", "/systemstartup")], &[], false, "Sincronización de archivos"),
    app("Slack", &[("slack.exe", "")], &[], false, "Chat de trabajo"),
    app("Telegram", &[("telegram.exe", "")], &[], false, "Mensajes y llamadas"),
    app("Zoom", &[("zoom.exe", "")], &[], false, "Corta la reunión si estás en una"),
    app(
        "Wallpaper Engine",
        &[("wallpaper32.exe", ""), ("wallpaper64.exe", "")],
        &[],
        false,
        "Fondos de pantalla animados",
    ),
    App {
        name: "Navegadores",
        opens: &[
            ("chrome.exe", RESTORE),
            ("msedge.exe", RESTORE),
            ("firefox.exe", ""),
            ("brave.exe", RESTORE),
            ("opera.exe", ""),
        ],
        others: &[],
        usual: false,
        needs_window: true,
        about: "Lo que no hayas guardado en una web se pierde",
    },
    app("Spotify", &[("spotify.exe", "")], &[], false, "Música"),
    app("Discord", &[("discord.exe", "")], &[], false, "Déjalo abierto si hablas mientras juegas"),
];

impl App {
    pub fn find(name: &str) -> Option<&'static Self> {
        APPS.iter().find(|app| app.name == name)
    }

    pub fn has(&self, program: &str) -> bool {
        self.others.contains(&program) || self.opens.iter().any(|(one, _)| *one == program)
    }
}

/// What Windows does behind and can wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rest {
    Updates,
    Telemetry,
    Search,
    Preload,
    Printer,
}

impl Rest {
    pub const ALL: [Self; 5] =
        [Self::Updates, Self::Telemetry, Self::Search, Self::Preload, Self::Printer];
    pub const USUAL: [Self; 2] = [Self::Updates, Self::Telemetry];

    pub fn services(self) -> &'static [&'static str] {
        match self {
            Self::Updates => &["wuauserv", "BITS", "DoSvc"],
            Self::Telemetry => &["DiagTrack"],
            Self::Search => &["WSearch"],
            Self::Preload => &["SysMain"],
            Self::Printer => &["Spooler"],
        }
    }

    /// What it is, and what the person will notice. In Spanish.
    pub fn words(self) -> [&'static str; 2] {
        match self {
            Self::Updates => ["Windows Update", "Nada se descarga a mitad de partida"],
            Self::Telemetry => ["Telemetría", "Los datos de uso que se envían a Microsoft"],
            Self::Search => {
                ["Indexación de búsqueda", "Buscar en Inicio va más lento mientras tanto"]
            }
            Self::Preload => ["SysMain", "Carga antes los programas que más usas"],
            Self::Printer => ["Cola de impresión", "No se puede imprimir mientras tanto"],
        }
    }
}

/// `boost.json`, as 2.9 writes it: a session that it left on can be ended here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    #[serde(rename = "Inicio")]
    pub since: String,
    /// Only 2.9: here the programs are of the window.
    #[serde(rename = "Apps")]
    pub apps: Option<Vec<OldApp>>,
    #[serde(rename = "Servicios")]
    pub services: Option<Vec<String>>,
    /// The ones that stopped because they need one of those.
    #[serde(rename = "Dependientes", skip_serializing_if = "Option::is_none")]
    pub needing: Option<Vec<String>>,
    #[serde(rename = "Overlay")]
    pub mode: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct OldApp {
    pub name: String,
    pub paths: Option<Vec<String>>,
}

pub const FILE: &str = "boost.json";

impl Kept {
    pub fn load(file: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(file).ok()?;
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
    }

    fn save(&self, file: &Path) -> Result<()> {
        let could_not = |_| Error::new("No se pudo guardar cómo estaba.");
        let new = file.with_extension("json.new");
        let text = serde_json::to_vec(self).map_err(|e| Error::new(e.to_string()))?;
        std::fs::write(&new, text).map_err(could_not)?;
        std::fs::rename(&new, file).map_err(could_not)
    }
}

pub const START: &str = "session|start";
pub const END: &str = "session|end";

/// Pauses that and, with `power`, gives all the power. Returns what could not be done; the rest is done.
pub fn start<S: System>(
    sys: &mut S,
    file: &Path,
    rests: &[Rest],
    power: bool,
) -> Result<Vec<String>> {
    if file.exists() {
        return Err(Error::new("Ya hay una sesión de juego en marcha."));
    }
    let mut kept = Kept { since: time::now(), ..Kept::default() };
    let mut problems = Vec::new();
    for rest in rests {
        for name in rest.services() {
            if !sys.is_running(name) {
                continue;
            }
            // written down before: if this ends here, it can come back
            let needing = sys.needing(name);
            if !needing.is_empty() {
                kept.needing.get_or_insert_default().extend(needing);
            }
            kept.services.get_or_insert_default().push((*name).into());
            kept.save(file)?;
            if let Err(e) = sys.run_service(name, false) {
                problems.push(format!("{name}: {}", e.message));
            }
        }
    }
    if power {
        match sys.power_mode() {
            Ok(before) if before.eq_ignore_ascii_case(BEST_PERFORMANCE) => {}
            Ok(before) => {
                kept.mode = Some(before);
                kept.save(file)?;
                if let Err(e) = sys.set_power_mode(BEST_PERFORMANCE) {
                    problems.push(e.message);
                }
            }
            Err(e) => problems.push(e.message),
        }
    }
    Ok(problems)
}

/// Everything as it was. What cannot come back stays written, to try it again.
pub fn end<S: System>(sys: &mut S, file: &Path) -> Result<()> {
    const OFF: i32 = 4;
    let Some(kept) = Kept::load(file) else {
        // one that cannot be read does not say what to do
        let _ = std::fs::remove_file(file);
        return Ok(());
    };
    let mut left = Kept { since: kept.since, ..Kept::default() };
    let mut problems = Vec::new();
    for name in kept.services.unwrap_or_default() {
        // only the ones that a session pauses: the file does not get to choose
        if !Rest::ALL.iter().any(|rest| rest.services().contains(&name.as_str())) {
            continue;
        }
        // it is not there any more, or the person has turned it off since
        if !matches!(sys.service(&name), Ok(Some(state)) if state.start != OFF) {
            continue;
        }
        if let Err(e) = sys.run_service(&name, true) {
            problems.push(format!("{name}: {}", e.message));
            left.services.get_or_insert_default().push(name);
        }
    }
    // after the ones that they need. Only an administrator can have written them
    for name in kept.needing.unwrap_or_default() {
        if !matches!(sys.service(&name), Ok(Some(state)) if state.start != OFF) {
            continue;
        }
        if let Err(e) = sys.run_service(&name, true) {
            problems.push(format!("{name}: {}", e.message));
            left.needing.get_or_insert_default().push(name);
        }
    }
    if let Some(mode) = kept.mode
        && let Err(e) = sys.set_power_mode(&mode)
    {
        problems.push(e.message);
        left.mode = Some(mode);
    }
    if problems.is_empty() {
        return std::fs::remove_file(file)
            .map_err(|_| Error::new("No se pudo guardar cómo estaba."));
    }
    left.save(file)?;
    Err(Error::new(problems.join("\n")))
}
