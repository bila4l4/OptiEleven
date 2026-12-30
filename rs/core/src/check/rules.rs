//! From what was read to a few points. What one point explains is not said again by another: a disk that fails, the
//! blue screens and the restarts are one problem with one fix.

use std::path::PathBuf;

use regex_lite::Regex;
use serde::{Deserialize, Serialize};

use super::facts::{
    Card, Cause, Crashes, Disk, Facts, From, GB, Health, Maker, OddWhy, Shape, StickKind, Version,
};
use crate::files::name;
use crate::words::Words;

/// A sentence in Spanish, ready to be translated, and what goes inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase {
    text: &'static str,
    parts: Vec<String>,
}

impl Phrase {
    pub fn of(&self, words: &Words) -> String {
        let parts: Vec<_> = self.parts.iter().map(String::as_str).collect();
        words.with(self.text, &parts)
    }
}

fn t(text: &'static str) -> Phrase {
    Phrase { text, parts: Vec::new() }
}

fn with<const N: usize>(text: &'static str, parts: [&dyn ToString; N]) -> Phrase {
    Phrase { text, parts: parts.map(|part| clean(&part.to_string())).into() }
}

/// Without what could turn the text around or break it: names are written by anybody.
pub fn clean(name: &str) -> String {
    const MOST: usize = 80;
    let shown = name::shown(name).replace(char::is_control, " ");
    if shown.chars().count() <= MOST {
        return shown;
    }
    shown.chars().take(MOST - 1).chain(['…']).collect()
}

/// The piece of the drawing that a point belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Cpu,
    Ram,
    Gpu,
    /// With its number.
    Disk(u32),
    Screen,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Risk,
    Better,
    Fine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    /// Small letters, numbers and hyphens. The AI names the points by it.
    pub key: String,
    pub part: Part,
    pub level: Level,
    pub title: Phrase,
    pub text: Vec<Phrase>,
    pub fix: Option<Fix>,
}

/// All that a button can do. Nothing here comes from the AI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    Defender(DefenderJob),
    /// Stops opening with Windows a program that is not there any more.
    Startup {
        from: From,
        name: String,
    },
    /// Check this file.
    File(PathBuf),
    Open(Place),
    /// The page of the drivers of who made the graphics card.
    Site(Maker),
    /// What the person has to do.
    Steps(Vec<Phrase>),
    /// The recommended settings.
    Tweaks,
    /// The list of what opens with Windows.
    Openings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DefenderJob {
    On,
    Update,
    Scan,
}

/// A page of Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Updates,
    /// Where Windows keeps the drivers that it does not install by itself.
    Drivers,
    Security,
    Storage,
    Screen,
    StartupApps,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub points: Vec<Point>,
    /// What Windows did not say.
    pub unread: Vec<Part>,
}

const READS: u32 = 3;
const POWER_CUTS: u32 = 3;
const GRAPHICS_FAILURES: u32 = 2;
const HOT: u32 = 90;
const DRIVER_MONTHS: u32 = 12;
const SIGNATURE_DAYS: u32 = 3;
const UPDATE_DAYS: u32 = 45;
const DAYS_ON: u32 = 7;
const STARTUP_MANY: usize = 12;
const PROGRAM_FAILURES: u32 = 3;
const PROGRAMS_MOST: usize = 3;
const ODD_MOST: usize = 5;
const BATTERY_OLD: u8 = 70;
const CABLE_SLOW: u64 = 100;

/// Home and Pro: the first number of a version of Windows 11, and the last day with security fixes, in days since 1970.
/// Looked at in the pages of Microsoft on 2026-12-29.
const SUPPORT: [(u32, u32); 4] = [
    // 22H2: 2024-10-08, 23H2: 2025-11-11, 24H2: 2026-10-13, 25H2: 2027-10-12
    (22621, 20004),
    (22631, 20403),
    (26100, 20739),
    (26200, 21103),
];

pub fn report(facts: &Facts) -> Report {
    let mut points = Points(Vec::new());
    let crashes = facts.crashes.clone().unwrap_or_default();
    let explained = disks(facts, &crashes, &mut points);
    security(facts, &mut points);
    failures(facts, &crashes, explained, &mut points);
    space(facts, &mut points);
    cards(facts, &crashes, &mut points);
    screens(facts, &mut points);
    memory(facts, &crashes, &mut points);
    programs(facts, &crashes, &mut points);
    others(facts, &mut points);
    let unread = fine(facts, &mut points);
    let mut points = points.0;
    // the order of above stays inside each level
    points.sort_by_key(|point| point.level);
    Report { points, unread }
}

struct Points(Vec<Point>);

impl Points {
    fn add(
        &mut self,
        key: impl Into<String>,
        part: Part,
        level: Level,
        title: Phrase,
        text: Vec<Phrase>,
        fix: Option<Fix>,
    ) {
        self.0.push(Point { key: key.into(), part, level, title, text, fix });
    }

    fn has(&self, part: Part) -> bool {
        self.0.iter().any(|point| point.part == part)
    }
}

/// `C:`, or its name if it has no letter.
fn called(disk: &Disk) -> String {
    let letters: Vec<_> = disk.volumes.iter().map(|volume| format!("{}:", volume.letter)).collect();
    if letters.is_empty() { disk.name.clone() } else { letters.join(" ") }
}

fn of_windows(facts: &Facts) -> Option<&Disk> {
    facts.disks.iter().flatten().find(|disk| disk.windows)
}

/// The restarts that a disk that fails explains.
#[derive(Clone, Copy, Default)]
struct Explained {
    blue: bool,
    power: bool,
}

fn disks(facts: &Facts, crashes: &Crashes, points: &mut Points) -> Explained {
    let mut explained = Explained::default();
    for disk in facts.disks.iter().flatten() {
        let reads: u32 =
            crashes.reads.iter().filter(|(number, _)| *number == disk.number).map(|(_, n)| n).sum();
        let failing = disk.health == Health::Failing || crashes.warned.contains(&disk.number);
        if !failing && reads < READS {
            continue;
        }
        let mut text = Vec::new();
        if failing {
            text.push(t("Lo avisa el propio disco."));
        }
        if reads >= READS {
            text.push(with("Ha dado {0} errores de lectura en 30 días.", [&reads]));
        }
        // without the disk of Windows, the PC does not go off
        let blue = crashes.blue.iter().filter(|blue| blue.cause == Cause::Disk).count();
        let power = if disk.windows { crashes.power as usize } else { 0 };
        let blue = if disk.windows { blue } else { 0 };
        explained.blue |= blue > 0;
        explained.power |= power > 0;
        match blue + power {
            0 => {}
            1 => text.push(t("Puede ser la causa del último reinicio.")),
            all => text.push(with("Puede ser la causa de los {0} reinicios.", [&all])),
        }
        let steps = vec![
            t("Copia ya lo importante a otro disco o a la nube."),
            t("Cambia el disco. Hasta entonces, no guardes en él nada que no puedas perder."),
        ];
        points.add(
            format!("disk-{}", disk.number),
            Part::Disk(disk.number),
            Level::Risk,
            with("El disco {0} está fallando", [&called(disk)]),
            text,
            Some(Fix::Steps(steps)),
        );
    }
    explained
}

fn security(facts: &Facts, points: &mut Points) {
    let part = Part::Windows;
    if let Some(antivirus) = &facts.antivirus {
        let mut threats = antivirus.threats.iter();
        if let Some(first) = threats.next() {
            let text = match threats.len() {
                0 => with("{0} sigue en el PC.", [first]),
                more => with("{0} y {1} más siguen en el PC.", [first, &more]),
            };
            points.add(
                "threats",
                part,
                Level::Risk,
                t("Hay una amenaza sin quitar"),
                vec![text],
                Some(Fix::Defender(DefenderJob::Scan)),
            );
        }
        if !antivirus.defender && antivirus.other.is_none() {
            points.add(
                "antivirus",
                part,
                Level::Risk,
                t("No tienes antivirus"),
                vec![t("Microsoft Defender está apagado y no hay otro.")],
                Some(Fix::Defender(DefenderJob::On)),
            );
        }
    }
    for (index, odd) in facts.odd.iter().flatten().take(ODD_MOST).enumerate() {
        let name = odd.path.file_name().unwrap_or_default().to_string_lossy();
        let (level, title, text) = match odd.why {
            OddWhy::Hides => (
                Level::Risk,
                t("Un archivo esconde lo que es"),
                with("{0} parece un documento, pero es un programa.", [&name]),
            ),
            OddWhy::Impostor => (
                Level::Risk,
                t("Un programa se hace pasar por Windows"),
                with("{0} se llama como una pieza de Windows, pero está en otra carpeta.", [&name]),
            ),
            OddWhy::Starts => (
                Level::Better,
                t("Un programa raro se abre con Windows"),
                with("{0} está en una carpeta de descargas o temporal.", [&name]),
            ),
            OddWhy::Runs => (
                Level::Better,
                t("Un programa sin firma está abierto"),
                with("{0} está en una carpeta de descargas o temporal.", [&name]),
            ),
        };
        let fix = Some(Fix::File(odd.path.clone()));
        points.add(format!("odd-{}", index + 1), part, level, title, vec![text], fix);
    }
    let old = facts.windows.as_ref().is_some_and(is_over);
    if let (true, Some(windows)) = (old, &facts.windows) {
        points.add(
            "support",
            part,
            Level::Risk,
            t("Tu Windows ya no recibe arreglos de seguridad"),
            vec![with(
                "Tienes la versión {0}. Instala la nueva: no se pierde nada.",
                [&windows.name],
            )],
            Some(Fix::Open(Place::Updates)),
        );
    }
    if let Some(updates) = &facts.updates {
        let days_on = facts.days_on.unwrap_or(0);
        let fix = Some(Fix::Open(Place::Updates));
        if updates.days >= UPDATE_DAYS && !old {
            let text = with("La última actualización se instaló hace {0} días.", [&updates.days]);
            let title = t("Windows no se actualiza");
            points.add("updates", part, Level::Risk, title, vec![text], fix);
        } else if let (Some(failed), false) = (&updates.failed, updates.restart) {
            let text =
                with("Windows no pudo instalar la {0} (error {1}).", [&failed.name, &failed.code]);
            let then = t(
                "Busca actualizaciones otra vez. Si vuelve a fallar, en Arreglar está «Las actualizaciones fallan o se atascan».",
            );
            let title = t("Una actualización no se instala");
            points.add("updates", part, Level::Better, title, vec![text, then], fix);
        } else if updates.restart && days_on >= DAYS_ON {
            let text = with(
                "Hay una actualización a medias y el PC lleva {0} días sin reiniciar.",
                [&days_on],
            );
            points.add("updates", part, Level::Better, t("Falta reiniciar"), vec![text], fix);
        }
    }
    if let Some(antivirus) = &facts.antivirus {
        if antivirus.defender && antivirus.defender_days > SIGNATURE_DAYS {
            let days = antivirus.defender_days;
            points.add(
                "signatures",
                part,
                Level::Better,
                t("El antivirus está sin poner al día"),
                vec![with("Su lista de amenazas tiene {0} días.", [&days])],
                Some(Fix::Defender(DefenderJob::Update)),
            );
        }
        // the other antivirus may bring its own
        if facts.firewall == Some(false) && antivirus.other.is_none() {
            points.add(
                "firewall",
                part,
                Level::Risk,
                t("El firewall está apagado"),
                vec![t("Otros equipos de tu red pueden intentar entrar en este.")],
                Some(Fix::Open(Place::Security)),
            );
        }
    }
}

fn is_over(windows: &Version) -> bool {
    windows.of_people
        && SUPPORT.iter().any(|(build, last)| *build == windows.build && windows.today > *last)
}

fn failures(facts: &Facts, crashes: &Crashes, explained: Explained, points: &mut Points) {
    let blue = |cause| crashes.blue.iter().filter(|blue| blue.cause == cause).count() as u32;
    let own = main_card(facts);
    let graphics = crashes.graphics + blue(Cause::Graphics);
    if graphics >= GRAPHICS_FAILURES || blue(Cause::Graphics) > 0 {
        let mut text = vec![match graphics {
            1 => t("Ha dejado Windows en pantalla azul en los últimos 30 días."),
            all => with("Ha fallado {0} veces en 30 días.", [&all]),
        }];
        if let Some(months) = own.and_then(|card| card.driver_months).filter(is_old) {
            text.push(with("Su controlador tiene {0} meses: empieza por ahí.", [&months]));
        }
        points.add(
            "graphics",
            Part::Gpu,
            Level::Risk,
            t("La gráfica se bloquea"),
            text,
            Some(driver_fix(own)),
        );
    }
    if blue(Cause::Memory) > 0 {
        let steps = vec![
            t("Busca «Diagnóstico de memoria de Windows» en Inicio y reinicia."),
            t("Si la memoria va con un perfil XMP o EXPO, quítalo en la BIOS y prueba unos días."),
            t("Si sigue, prueba los módulos de uno en uno."),
        ];
        points.add(
            "memory-errors",
            Part::Ram,
            Level::Risk,
            t("La memoria puede estar fallando"),
            vec![t("Windows se ha parado con un error de memoria en los últimos 30 días.")],
            Some(Fix::Steps(steps)),
        );
    }
    let hardware = crashes.hardware + blue(Cause::Hardware);
    if hardware > 0 {
        let mut text = vec![t("Windows ha apuntado un error grave de una pieza.")];
        if crashes.power > 0 && !explained.power {
            text.push(t("También se ha apagado de golpe."));
        }
        let steps = vec![
            t("Quita cualquier overclock, también el del procesador."),
            t("Limpia el polvo y mira que giren todos los ventiladores."),
            t("Si sigue, llévalo a revisar: di que Windows apunta errores WHEA."),
        ];
        points.add(
            "hardware",
            Part::Cpu,
            Level::Risk,
            t("Una pieza del PC da errores"),
            text,
            Some(Fix::Steps(steps)),
        );
    } else if crashes.power >= POWER_CUTS && !explained.power {
        let first = if facts.shape == Some(Shape::Laptop) {
            t("Prueba con el cargador puesto y sin él.")
        } else {
            t("Mira que el cable esté bien metido y prueba otro enchufe.")
        };
        let steps = vec![
            first,
            t("Si pasa al jugar, suele ser calor: limpia el polvo y mira los ventiladores."),
            t("Si sigue, puede ser la fuente de alimentación: llévalo a revisar."),
        ];
        points.add(
            "power",
            Part::Cpu,
            Level::Risk,
            t("El PC se apaga de golpe"),
            vec![with("Ha pasado {0} veces en 30 días, sin ningún aviso antes.", [&crashes.power])],
            Some(Fix::Steps(steps)),
        );
    }
    let disk = if explained.blue { 0 } else { blue(Cause::Disk) };
    let rest = blue(Cause::Other) + disk;
    if rest > 0 {
        let last =
            crashes.blue.iter().find(|blue| matches!(blue.cause, Cause::Other | Cause::Disk));
        let code = format!("0x{:X}", last.map_or(0, |blue| blue.code));
        let text = match rest {
            1 => with("Ha pasado una vez en 30 días, con el código {0}.", [&code]),
            all => with("Ha pasado {0} veces en 30 días. El último código es {1}.", [&all, &code]),
        };
        points.add(
            "restarts",
            Part::Windows,
            Level::Better,
            t("Windows se para con pantalla azul"),
            vec![text, t("Casi siempre es un controlador.")],
            Some(Fix::Open(Place::Drivers)),
        );
    }
}

fn is_old(months: &u32) -> bool {
    *months > DRIVER_MONTHS
}

/// The one that plays.
fn main_card(facts: &Facts) -> Option<&Card> {
    let cards = facts.cards.as_ref()?;
    cards.iter().find(|card| card.own).or(cards.first())
}

fn driver_fix(card: Option<&Card>) -> Fix {
    match card.and_then(|card| card.maker) {
        Some(maker) => Fix::Site(maker),
        None => Fix::Open(Place::Drivers),
    }
}

fn space(facts: &Facts, points: &mut Points) {
    let Some(disk) = of_windows(facts) else { return };
    // the letter of Windows is the first one of its disk
    let Some(volume) = disk.volumes.first() else { return };
    let little = volume.free < 50 * GB && volume.free < volume.size / 10;
    if little || volume.free < 5 * GB {
        let level = if volume.free < 5 * GB { Level::Risk } else { Level::Better };
        let left = format!("{:.0}", volume.free as f64 / GB as f64);
        points.add(
            format!("space-{}", volume.letter.to_ascii_lowercase()),
            Part::Disk(disk.number),
            level,
            with("Casi no queda sitio en {0}", [&format!("{}:", volume.letter)]),
            vec![
                with("Quedan {0} GB.", [&left]),
                t("Sin sitio, Windows no se actualiza bien y todo va más lento."),
            ],
            Some(Fix::Open(Place::Storage)),
        );
    }
    if disk.hard && disk.health != Health::Failing {
        points.add(
            "slow-disk",
            Part::Disk(disk.number),
            Level::Better,
            t("Windows está en un disco lento"),
            vec![t("Es un disco duro. Con un SSD, el PC y los juegos se abren mucho antes.")],
            Some(Fix::Steps(vec![
                t("Compra un SSD. Con 1 TB hay para Windows y varios juegos."),
                t("Pasa Windows a él con el programa de su fabricante."),
            ])),
        );
    }
}

fn cards(facts: &Facts, crashes: &Crashes, points: &mut Points) {
    let hot = facts.cards.iter().flatten().filter_map(|card| card.heat).max();
    if let Some(heat) = hot.filter(|heat| *heat >= HOT) {
        points.add(
            "heat",
            Part::Gpu,
            Level::Risk,
            t("La gráfica está muy caliente"),
            vec![with("Ahora mismo está a {0} °C.", [&heat])],
            Some(Fix::Steps(vec![
                t("Limpia el polvo y mira que giren todos los ventiladores."),
                t("Deja sitio para que salga el aire por detrás y por arriba."),
            ])),
        );
    }
    // said with the failures of the card
    if points.0.iter().any(|point| point.key == "graphics") || crashes.graphics >= GRAPHICS_FAILURES
    {
        return;
    }
    let card = main_card(facts);
    if let Some(months) = card.and_then(|card| card.driver_months).filter(is_old) {
        points.add(
            "driver",
            Part::Gpu,
            Level::Better,
            t("El controlador de la gráfica es antiguo"),
            vec![with("Tiene {0} meses. Los nuevos arreglan fallos y mejoran juegos.", [&months])],
            Some(driver_fix(card)),
        );
    }
}

fn screens(facts: &Facts, points: &mut Points) {
    let screens = facts.screens.iter().flatten();
    for (index, screen) in screens.clone().enumerate() {
        // 0 and 1 mean "the one of the hardware"; one apart is the same (59.94)
        if screen.hz <= 1 || screen.best <= screen.hz + 1 {
            continue;
        }
        let title = if screen.main {
            t("Tu pantalla puede ir más fluida")
        } else {
            t("La otra pantalla puede ir más fluida")
        };
        points.add(
            format!("screen-{}", index + 1),
            Part::Screen,
            Level::Better,
            title,
            vec![with("Va a {0} Hz y llega a {1} Hz.", [&screen.hz, &screen.best])],
            Some(Fix::Open(Place::Screen)),
        );
    }
    let own = facts.cards.iter().flatten().find(|card| card.own);
    let main = screens.clone().find(|screen| screen.main);
    if let (Some(Shape::Tower), Some(own), Some(main)) = (facts.shape, own, main)
        && !main.own_card
    {
        points.add(
            "cable",
            Part::Gpu,
            Level::Better,
            t("La pantalla no está enchufada a la gráfica"),
            vec![with("Sale por {0}, y tienes una {1}.", [&main.card, &own.name])],
            Some(Fix::Steps(vec![
                t("Apaga el PC."),
                t("Pasa el cable de la pantalla a la gráfica: sus salidas están más abajo, por detrás."),
            ])),
        );
    }
}

/// The speed that a kit for playing is sold at. The rest have no profile to turn on.
pub fn rated(part: &str) -> Option<u32> {
    // G.Skill, Corsair, Kingston, HyperX, Crucial and Team, and by how much the number is multiplied
    const KITS: [(&str, u32); 6] = [
        (r"^F[45]-(\d{4})[CJ]", 1),
        (r"^CM\w+M\d[A-Z](\d{4})[CZ]\d", 1),
        (r"^(?:KF|HX)[45](\d{2})C", 100),
        (r"^KHX(\d{4})C", 1),
        (r"^BL\d+G(\d{2})C\d{2}U", 100),
        (r"^TEAMGROUP-UD[45]-(\d{4})", 1),
    ];
    let part = part.trim();
    // the ones of Corsair for laptops
    if part.starts_with("CMSX") {
        return None;
    }
    KITS.iter().find_map(|(pattern, times)| {
        let found = Regex::new(pattern).expect("a constant").captures(part)?;
        Some(found[1].parse::<u32>().ok()? * times)
    })
}

fn memory(facts: &Facts, crashes: &Crashes, points: &mut Points) {
    let Some(ram) = &facts.ram else { return };
    let part = Part::Ram;
    // of the whole board: different kits run at the slowest one
    let desktop: Vec<_> =
        ram.sticks.iter().filter(|s| s.kind == StickKind::Desktop && s.speed > 0).collect();
    let speed = desktop.iter().map(|stick| stick.speed).min();
    let sold: Option<Vec<u32>> = desktop.iter().map(|stick| rated(&stick.part)).collect();
    if let (Some(mut speed), Some(rated)) = (speed, sold.and_then(|all| all.into_iter().min())) {
        // some boards give the clock, half of what the box says
        if (speed * 2).abs_diff(rated) * 20 <= rated {
            speed *= 2;
        }
        if speed * 100 < rated * 95 {
            points.add(
                "ram-speed",
                part,
                Level::Better,
                t("La memoria va más lenta de lo que has pagado"),
                vec![with("Va a {0} MT/s y es de {1}.", [&speed, &rated])],
                Some(Fix::Steps(vec![
                    t("Reinicia y entra en la BIOS: suele ser con Supr o F2."),
                    t("Activa el perfil XMP o EXPO de la memoria, guarda y sal."),
                    t("Si después el PC se vuelve inestable, déjalo como estaba."),
                ])),
            );
        }
    }
    if let [stick] = ram.sticks.as_slice()
        && stick.kind != StickKind::Other
    {
        let size = stick.bytes / GB;
        points.add(
            "ram-one",
            part,
            Level::Better,
            t("Tienes un solo módulo de memoria"),
            vec![t("Con dos iguales, muchos juegos van más fluidos.")],
            Some(Fix::Steps(vec![
                t("Mira en el manual de tu PC si queda una ranura libre."),
                with("Pon otro módulo igual, de {0} GB.", [&size]),
            ])),
        );
    }
    if crashes.out_of_memory > 0 {
        let size = ram.bytes.div_ceil(GB);
        points.add(
            "ram-full",
            part,
            Level::Better,
            t("Windows se queda sin memoria"),
            vec![with("Ha pasado en los últimos 30 días, con {0} GB.", [&size])],
            Some(Fix::Steps(vec![
                t("Cierra el navegador y lo que no uses antes de jugar."),
                t("Si te pasa a menudo, añade memoria."),
            ])),
        );
    }
}

fn programs(facts: &Facts, crashes: &Crashes, points: &mut Points) {
    let part = Part::Windows;
    if let Some(program) = facts.startup.iter().flatten().find(|program| program.gone) {
        points.add(
            "startup-gone",
            part,
            Level::Better,
            t("Windows abre un programa que ya no está"),
            vec![with("Lo busca cada vez que enciendes: {0}.", [&program.name])],
            Some(Fix::Startup { from: program.from, name: program.name.clone() }),
        );
    }
    let count = facts.startup.as_ref().map_or(0, Vec::len);
    if count > STARTUP_MANY {
        points.add(
            "startup-many",
            part,
            Level::Better,
            t("Se abren muchos programas al encender"),
            vec![with("Son {0}. Quita los que no uses a diario.", [&count])],
            Some(Fix::Openings),
        );
    }
    let often = crashes.programs.iter().filter(|(_, times)| *times >= PROGRAM_FAILURES);
    for (index, (name, times)) in often.take(PROGRAMS_MOST).enumerate() {
        points.add(
            format!("app-{}", index + 1),
            part,
            Level::Better,
            with("{0} falla a menudo", [name]),
            vec![with("Se ha cerrado por un error {0} veces en 30 días.", [times])],
            Some(Fix::Steps(vec![
                t("Ponlo al día, o quítalo y vuelve a instalarlo."),
                t("Si es un juego, usa «Verificar archivos» en su tienda."),
            ])),
        );
    }
}

fn others(facts: &Facts, points: &mut Points) {
    if let Some(first) = facts.devices.iter().flatten().next() {
        points.add(
            "device",
            Part::Windows,
            Level::Better,
            t("Un aparato no funciona bien"),
            vec![if first.is_empty() {
                t("Windows no sabe qué es ni tiene un controlador que le sirva.")
            } else {
                with("Windows no tiene un controlador que le sirva a {0}.", [first])
            }],
            Some(Fix::Open(Place::Drivers)),
        );
    }
    if facts.shape == Some(Shape::Laptop) && facts.plugged == Some(false) {
        points.add(
            "power",
            Part::Windows,
            Level::Better,
            t("El portátil no está enchufado"),
            vec![t("Con la batería, el procesador y la gráfica bajan mucho su velocidad. Enchúfalo para jugar.")],
            None,
        );
    }
    if let Some(left) = facts.battery.filter(|left| *left < BATTERY_OLD) {
        points.add(
            "battery",
            Part::Windows,
            Level::Better,
            t("La batería está gastada"),
            vec![with("Aguanta el {0} % de lo que aguantaba nueva.", [&left])],
            Some(Fix::Steps(vec![
                t("Juega con el cargador puesto."),
                t("Cuando te moleste, cámbiala en el servicio del fabricante."),
            ])),
        );
    }
    if let Some(speed) = facts.cable.filter(|speed| (1..=CABLE_SLOW).contains(speed)) {
        points.add(
            "network",
            Part::Windows,
            Level::Better,
            t("El cable de red va lento"),
            vec![with("Va a {0} Mb/s, y lo normal son 1000.", [&speed])],
            Some(Fix::Steps(vec![
                t("Cambia el cable por uno que ponga Cat 5e o más."),
                t("Si sigue igual, prueba otra boca del router."),
            ])),
        );
    }
    if facts.tweaks > 0 {
        let title = match facts.tweaks {
            1 => t("Falta un ajuste recomendado"),
            count => with("Faltan {0} ajustes recomendados", [&count]),
        };
        points.add(
            "tweaks",
            Part::Windows,
            Level::Better,
            title,
            vec![t("Son seguros y se pueden deshacer.")],
            Some(Fix::Tweaks),
        );
    }
}

/// One line for each part that was read and has nothing. Gives the ones that could not be read.
fn fine(facts: &Facts, points: &mut Points) -> Vec<Part> {
    let mut unread = Vec::new();
    let mut say = |points: &mut Points, key: String, part, known: Option<(Phrase, Phrase)>| {
        let Some((title, text)) = known else { return unread.push(part) };
        if !points.has(part) {
            points.add(key, part, Level::Fine, title, vec![text], None);
        }
    };
    let failures = facts.crashes.is_some();
    let cpu = facts.cpu.as_ref().filter(|_| failures);
    let cpu =
        cpu.map(|name| (t("El procesador va bien"), with("{0}. Sin errores en 30 días.", [name])));
    say(points, "cpu".into(), Part::Cpu, cpu);

    let ram = facts.ram.as_ref().filter(|ram| failures && !ram.sticks.is_empty());
    let ram = ram.map(|ram| {
        let size = ram.bytes.div_ceil(GB);
        (t("La memoria va bien"), with("{0} GB. Sin errores en 30 días.", [&size]))
    });
    say(points, "ram".into(), Part::Ram, ram);

    let card = main_card(facts).filter(|_| failures);
    let card = card.map(|card| {
        let text = match card.heat {
            Some(heat) => with("{0}, a {1} °C ahora.", [&card.name, &heat]),
            None => with("{0}. Sin fallos en 30 días.", [&card.name]),
        };
        (t("La gráfica va bien"), text)
    });
    say(points, "gpu".into(), Part::Gpu, card);

    let known = |disk: &&Disk| disk.health != Health::Unknown;
    let disks: Vec<_> = facts.disks.iter().flatten().filter(known).collect();
    if disks.is_empty() {
        say(points, String::new(), Part::Disk(0), None);
    }
    for disk in disks {
        let title = with("El disco {0} está sano", [&called(disk)]);
        let known = Some((title, with("{0}. No avisa de ningún fallo.", [&disk.name])));
        say(points, format!("disk-{}", disk.number), Part::Disk(disk.number), known);
    }

    let said = |screen: &&super::facts::Screen| screen.hz > 1;
    let screen = facts.screens.iter().flatten().filter(said).max_by_key(|screen| screen.main);
    let screen = screen.map(|screen| {
        let text = with("Va a {0} Hz, lo más que da.", [&screen.hz]);
        (t("La pantalla va a tope"), text)
    });
    say(points, "screen".into(), Part::Screen, screen);

    const SECURITY: [&str; 6] =
        ["threats", "antivirus", "support", "updates", "signatures", "firewall"];
    let Some((antivirus, _)) = facts.antivirus.as_ref().zip(facts.updates.as_ref()) else {
        unread.push(Part::Windows);
        return unread;
    };
    let bad =
        |point: &Point| SECURITY.contains(&point.key.as_str()) || point.key.starts_with("odd-");
    if !points.0.iter().any(bad) {
        let who = antivirus.other.as_deref().unwrap_or("Microsoft Defender");
        let text = with("Te protege {0} y las actualizaciones están al día.", [&who]);
        let title = t("Windows está protegido");
        points.add("windows", Part::Windows, Level::Fine, title, vec![text], None);
    }
    unread
}
