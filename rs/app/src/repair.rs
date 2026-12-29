//! The state of the page that repairs Windows, looks at the connection, and tells what failed.

use std::collections::{BTreeMap, VecDeque};
use std::net::IpAddr;

use optieleven_core::clean::Side;
use optieleven_core::link::{Event, Request};
use optieleven_core::network::Adapter;
use optieleven_core::network::dns::Dns;
use optieleven_core::network::lag::{Stretch, Verdict, verdict};
use optieleven_core::repair::battery::Battery;
use optieleven_core::repair::crashes::{Crash, Kind, Module, Report, module};
use optieleven_core::repair::{Ending, Going, Repair};

use crate::speed::{Phase, Speed};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepairTab {
    #[default]
    Fix,
    Net,
    Crashes,
}

impl RepairTab {
    pub const ALL: [Self; 3] = [Self::Fix, Self::Net, Self::Crashes];

    /// In Spanish.
    pub fn name(self) -> &'static str {
        match self {
            Self::Fix => "Arreglar",
            Self::Net => "Red e Internet",
            Self::Crashes => "Fallos y reinicios",
        }
    }
}

/// How many signals of the live line are kept: one each second.
pub const BEATS: usize = 60;
/// How many moments of the speed test are drawn.
pub const MOMENTS: usize = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    /// In milliseconds. `None`: it did not answer.
    pub router: Option<f64>,
    pub internet: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RepairMessage {
    Tab(RepairTab),
    /// The person wants it.
    Run(Repair),
    Going(Repair, Going),
    Ended(Repair, Result<Ending, String>),
    Battery(Option<Battery>),
    /// The ones in use, and the servers that the person had before.
    Adapters(Vec<Adapter>, Vec<IpAddr>),
    Beat(u32, Beat),
    DnsTime(Dns, Option<f64>),
    Dns(Dns),
    StartLag,
    /// The seconds that are left.
    LagGoing(u8),
    LagEnded(Stretch, Stretch),
    StartSpeed,
    StopSpeed,
    Speed(Speed),
    SpeedEnded(Result<Speed, String>),
    Crashes(Option<Report>),
    ReadCrashes,
    /// To paste it in a forum or in a chat of help.
    Copy(String),
    Copied(bool),
    /// The page of Windows with the detail of each day.
    Reliability,
}

/// What it asks to the thread of the tools.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepairWork {
    Repair(Repair),
    Battery,
    Adapters,
    /// A signal each second to the router and to the Internet, until `Rest`.
    Watch {
        watch: u32,
        router: Option<IpAddr>,
    },
    Rest,
    DnsTimes(Vec<IpAddr>),
    Lag {
        router: Option<IpAddr>,
    },
    Speed,
    StopSpeed,
    Crashes,
    Copy(String),
    Reliability,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RepairOrder {
    Work(RepairWork),
    /// For the administrator program.
    Ask(String, Request),
    Restart,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Idle,
    /// `None`: it waits, or says nothing yet.
    Doing(Option<Going>),
    Ended(Result<Ending, String>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Lag {
    #[default]
    Idle,
    Doing(u8),
    Ended {
        router: Stretch,
        internet: Stretch,
        verdict: Verdict,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Testing {
    #[default]
    Idle,
    Doing(Speed),
    Ended(Speed),
    Failed(String),
}

#[derive(Clone, Debug, Default)]
pub struct Repairs {
    tab: RepairTab,
    states: BTreeMap<Repair, State>,
    /// `None` outside: it has not been read. Inside: this PC has none.
    battery: Option<Option<Battery>>,
    adapters: Option<Vec<Adapter>>,
    had: Vec<IpAddr>,
    watch: u32,
    is_watching: bool,
    beats: VecDeque<Beat>,
    times: BTreeMap<Dns, Option<f64>>,
    dns: State,
    wanted: Option<Dns>,
    lag: Lag,
    speed: Testing,
    /// Megabits of each moment of the test, and if it was of upload.
    moments: Vec<(f64, bool)>,
    crashes: Option<Option<Report>>,
    copied: Option<bool>,
}

impl Repairs {
    pub fn tab(&self) -> RepairTab {
        self.tab
    }

    pub fn state(&self, repair: Repair) -> &State {
        const IDLE: &State = &State::Idle;
        self.states.get(&repair).unwrap_or(IDLE)
    }

    pub fn battery(&self) -> Option<&Battery> {
        self.battery.as_ref()?.as_ref()
    }

    pub fn adapters(&self) -> Option<&[Adapter]> {
        self.adapters.as_deref()
    }

    /// The one that goes to the Internet: Windows says it first.
    pub fn adapter(&self) -> Option<&Adapter> {
        self.adapters.as_ref()?.first()
    }

    pub fn beats(&self) -> &VecDeque<Beat> {
        &self.beats
    }

    /// The servers that are in use, when they are of the list or the automatic ones.
    pub fn now(&self) -> Option<Dns> {
        Dns::known(&self.adapter()?.own)
    }

    /// The person had servers of their own, and now there are others.
    pub fn had(&self) -> &[IpAddr] {
        match self.adapter() {
            Some(one) if one.own != self.had => &self.had,
            _ => &[],
        }
    }

    pub fn time(&self, dns: Dns) -> Option<Option<f64>> {
        self.times.get(&dns).copied()
    }

    /// The quickest of the ones that can be chosen.
    pub fn quickest(&self) -> Option<Dns> {
        let all = self.times.iter().filter_map(|(dns, time)| Some((*dns, (*time)?)));
        all.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(dns, _)| dns)
    }

    pub fn dns(&self) -> (&State, Option<Dns>) {
        (&self.dns, self.wanted)
    }

    pub fn lag(&self) -> &Lag {
        &self.lag
    }

    pub fn speed(&self) -> &Testing {
        &self.speed
    }

    pub fn moments(&self) -> &[(f64, bool)] {
        &self.moments
    }

    /// `None` outside: it is being read. Inside: it could not be.
    pub fn crashes(&self) -> Option<Option<&Report>> {
        self.crashes.as_ref().map(Option::as_ref)
    }

    pub fn copied(&self) -> Option<bool> {
        self.copied
    }

    /// Each time that the person goes to the page.
    pub fn enter(&mut self) -> Vec<RepairOrder> {
        self.show(self.tab)
    }

    /// The person goes to another page: nobody looks at the line.
    pub fn leave(&mut self) -> Vec<RepairOrder> {
        match std::mem::take(&mut self.is_watching) {
            true => vec![RepairOrder::Work(RepairWork::Rest)],
            false => Vec::new(),
        }
    }

    pub fn show(&mut self, tab: RepairTab) -> Vec<RepairOrder> {
        let mut orders = if tab == RepairTab::Net { Vec::new() } else { self.leave() };
        self.tab = tab;
        self.copied = None;
        let work = match tab {
            // the report of Windows takes some seconds, and it does not change in a day
            RepairTab::Fix if self.battery.is_none() => RepairWork::Battery,
            RepairTab::Fix => return orders,
            RepairTab::Net => RepairWork::Adapters,
            RepairTab::Crashes => RepairWork::Crashes,
        };
        orders.push(RepairOrder::Work(work));
        orders
    }

    pub fn update(&mut self, message: RepairMessage) -> Vec<RepairOrder> {
        let work = match message {
            RepairMessage::Tab(tab) if tab != self.tab => return self.show(tab),
            RepairMessage::Tab(_) => return Vec::new(),
            RepairMessage::Run(repair) => return self.run(repair),
            RepairMessage::Going(repair, going) => {
                self.states.insert(repair, State::Doing(Some(going)));
                return Vec::new();
            }
            RepairMessage::Ended(repair, ended) => {
                let restart = ended == Ok(Ending::Restart);
                self.states.insert(repair, State::Ended(ended));
                return if restart { vec![RepairOrder::Restart] } else { Vec::new() };
            }
            RepairMessage::Battery(battery) => {
                self.battery = Some(battery);
                return Vec::new();
            }
            RepairMessage::Adapters(adapters, had) => return self.connected(adapters, had),
            RepairMessage::Beat(watch, beat) => {
                if watch == self.watch && self.is_watching {
                    if self.beats.len() == BEATS {
                        self.beats.pop_front();
                    }
                    self.beats.push_back(beat);
                }
                return Vec::new();
            }
            RepairMessage::DnsTime(dns, time) => {
                self.times.insert(dns, time);
                return Vec::new();
            }
            RepairMessage::Dns(to) => return self.use_dns(to),
            RepairMessage::StartLag => {
                if matches!(self.lag, Lag::Doing(_)) || matches!(self.speed, Testing::Doing(_)) {
                    return Vec::new();
                }
                self.lag = Lag::Doing(20);
                RepairWork::Lag { router: self.router() }
            }
            RepairMessage::LagGoing(left) => {
                self.lag = Lag::Doing(left);
                return Vec::new();
            }
            RepairMessage::LagEnded(router, internet) => {
                let wifi = self.adapter().is_some_and(|one| one.wifi);
                let verdict = verdict(&router, &internet, wifi);
                self.lag = Lag::Ended { router, internet, verdict };
                return Vec::new();
            }
            RepairMessage::StartSpeed => {
                if matches!(self.lag, Lag::Doing(_)) || matches!(self.speed, Testing::Doing(_)) {
                    return Vec::new();
                }
                self.moments.clear();
                self.speed = Testing::Doing(Speed::default());
                RepairWork::Speed
            }
            RepairMessage::StopSpeed => {
                self.speed = Testing::Idle;
                self.moments.clear();
                RepairWork::StopSpeed
            }
            RepairMessage::Speed(now) => {
                // one that was stopped can say one more thing
                if matches!(self.speed, Testing::Doing(_)) {
                    let moment = match now.phase {
                        Phase::Down => now.down,
                        Phase::Up => now.up,
                        Phase::Start | Phase::Ping => None,
                    };
                    if let Some(megabits) = moment.filter(|_| self.moments.len() < MOMENTS) {
                        self.moments.push((megabits, now.phase == Phase::Up));
                    }
                    self.speed = Testing::Doing(now);
                }
                return Vec::new();
            }
            RepairMessage::SpeedEnded(ended) => {
                if matches!(self.speed, Testing::Doing(_)) {
                    self.speed = ended.map_or_else(Testing::Failed, Testing::Ended);
                }
                return Vec::new();
            }
            RepairMessage::Crashes(report) => {
                self.crashes = Some(report);
                return Vec::new();
            }
            RepairMessage::ReadCrashes => {
                self.crashes = None;
                self.copied = None;
                RepairWork::Crashes
            }
            RepairMessage::Copy(text) => RepairWork::Copy(text),
            RepairMessage::Copied(done) => {
                self.copied = Some(done);
                return Vec::new();
            }
            RepairMessage::Reliability => RepairWork::Reliability,
        };
        vec![RepairOrder::Work(work)]
    }

    fn run(&mut self, repair: Repair) -> Vec<RepairOrder> {
        if matches!(self.state(repair), State::Doing(_)) {
            return Vec::new();
        }
        self.states.insert(repair, State::Doing(None));
        vec![match repair.side() {
            Side::Person => RepairOrder::Work(RepairWork::Repair(repair)),
            Side::Windows => RepairOrder::Ask(repair.id(), Request::Repair { repair }),
        }]
    }

    fn router(&self) -> Option<IpAddr> {
        self.adapter()?.gateway
    }

    fn connected(&mut self, adapters: Vec<Adapter>, had: Vec<IpAddr>) -> Vec<RepairOrder> {
        let before = self.router();
        self.adapters = Some(adapters);
        self.had = had;
        if self.tab != RepairTab::Net {
            return Vec::new();
        }
        let mut orders = Vec::new();
        if !self.is_watching || before != self.router() {
            self.watch += 1;
            self.beats.clear();
            let work = RepairWork::Watch { watch: self.watch, router: self.router() };
            self.is_watching = self.adapter().is_some();
            orders.push(RepairOrder::Work(if self.is_watching { work } else { RepairWork::Rest }));
        }
        let own = self.adapter().map(|one| one.dns.clone()).unwrap_or_default();
        self.times.clear();
        orders.push(RepairOrder::Work(RepairWork::DnsTimes(own)));
        orders
    }

    fn use_dns(&mut self, to: Dns) -> Vec<RepairOrder> {
        if matches!(self.dns, State::Doing(_)) || self.adapter().is_none() {
            return Vec::new();
        }
        self.dns = State::Doing(None);
        self.wanted = Some(to);
        vec![RepairOrder::Ask(to.id(), Request::Dns { to })]
    }

    /// What the administrator program says.
    pub fn heard(&mut self, event: Event) -> Vec<RepairOrder> {
        match event {
            Event::Going { id, going } => match Repair::of(&id) {
                Some(repair) => self.update(RepairMessage::Going(repair, going)),
                None => Vec::new(),
            },
            Event::Repaired { id, ending } => match Repair::of(&id) {
                Some(repair) => self.update(RepairMessage::Ended(repair, Ok(ending))),
                None => Vec::new(),
            },
            Event::Done { id, error, .. } => {
                if Dns::of(&id).is_some() {
                    self.dns = State::Ended(error.map_or(Ok(Ending::Done), Err));
                    return vec![RepairOrder::Work(RepairWork::Adapters)];
                }
                if let (Some(repair), Some(why)) = (Repair::of(&id), error) {
                    self.states.insert(repair, State::Ended(Err(why)));
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// The administrator program ended with that. What it did not answer about does not stay busy.
    pub fn stopped(&mut self, request: &Request, why: Option<String>) {
        let ended = why.map_or(State::Idle, |why| State::Ended(Err(why)));
        match request {
            Request::Repair { repair } if matches!(self.state(*repair), State::Doing(_)) => {
                self.states.insert(*repair, ended);
            }
            Request::Dns { .. } if matches!(self.dns, State::Doing(_)) => self.dns = ended,
            _ => {}
        }
    }
}

pub fn is_of_repairs(id: &str) -> bool {
    Repair::of(id).is_some() || Dns::of(id).is_some()
}

/// What the person sees when that is needed, and what it does. In Spanish.
pub fn words(repair: Repair) -> [&'static str; 2] {
    match repair {
        Repair::Files => [
            "Windows va raro o da errores",
            "Busca los archivos dañados de Windows y los cambia por otros buenos. De 15 a 30 minutos.",
        ],
        Repair::Network => [
            "Hay conexión, pero no carga nada",
            "Deja la red como el primer día. Útil después de quitar una VPN o un antivirus.",
        ],
        Repair::Updates => [
            "Las actualizaciones fallan o se atascan",
            "Borra lo que Windows Update dejó a medias, para que empiece de cero.",
        ],
        Repair::Disk => [
            "Hay archivos que no se abren",
            "Busca errores en el disco de Windows sin apagar el PC. De 1 a 5 minutos.",
        ],
        Repair::Components => [
            "Windows ocupa cada vez más",
            "Quita las versiones viejas que dejan las actualizaciones. De 5 a 15 minutos.",
        ],
        Repair::Names => [
            "Una web no abre y las demás sí",
            "Windows olvida dónde estaba cada web y lo pregunta otra vez.",
        ],
        Repair::Store => [
            "Microsoft Store o Game Pass no descargan",
            "Vacía la caché de la Store. Tus apps y juegos no se tocan.",
        ],
        Repair::Icons => [
            "Iconos en blanco o equivocados",
            "Windows los dibuja otra vez. El escritorio desaparece un momento.",
        ],
    }
}

/// What it found, for the person.
pub fn result(repair: Repair, ending: Ending) -> &'static str {
    match (repair, ending) {
        (Repair::Files, Ending::Nothing) => "Los archivos de Windows están bien.",
        (Repair::Files, Ending::Fixed) => "Había archivos dañados y ya están cambiados.",
        (Repair::Files, Ending::Stays) => {
            "Quedan archivos dañados que Windows no pudo cambiar. Reinicia y repítelo."
        }
        (Repair::Disk, Ending::Nothing) => "El disco no tiene errores.",
        (Repair::Disk, Ending::Fixed) => "Había errores en el disco y ya están arreglados.",
        (Repair::Disk, Ending::Restart) => {
            "Hay errores que Windows arreglará solo cuando reinicies el PC."
        }
        (Repair::Updates, Ending::Done) => "Listo. Busca actualizaciones otra vez.",
        (_, Ending::Restart) => "Listo. Reinicia el PC para terminar.",
        (_, Ending::Stays) => "Algo no se pudo arreglar.",
        (_, Ending::Nothing | Ending::Fixed | Ending::Done) => "Listo.",
    }
}

/// What the lag test says, and what can be done.
pub fn says(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Fine => {
            "Tu conexión va estable: si un juego da tirones en línea, mira el servidor del juego o los FPS."
        }
        Verdict::NoInternet => {
            "El router responde, pero internet no: no hay conexión o tu red bloquea el ping."
        }
        Verdict::Nobody => "No responde nadie: no hay conexión o tu red bloquea el ping.",
        Verdict::Unknown => {
            "Hay cortes, pero tu router no contesta al ping: no se puede saber si están en tu casa o fuera."
        }
        Verdict::Outside => {
            "En tu casa va bien: los cortes están fuera, en tu operador o más allá. Repítelo a otra hora y, si sigue igual, enséñale estos números a tu operador."
        }
        Verdict::Wifi => {
            "Los cortes empiezan en tu casa, entre el PC y el router. Con Wi-Fi es lo más habitual: prueba con cable, acércate al router o usa la banda de 5 GHz."
        }
        Verdict::Cable => {
            "Los cortes empiezan en tu casa, entre el PC y el router: prueba con otro cable o en otro puerto del router."
        }
    }
}

/// How much the answers slow down while the connection is busy. The limits are the ones of the Waveform test.
pub fn busy(more: f64) -> &'static str {
    match more {
        ..30.0 => "Bien: descargar mientras juegas apenas se nota.",
        ..60.0 => "Sube un poco: en juegos rápidos puede notarse si alguien descarga a la vez.",
        _ => {
            "Sube mucho: si alguien descarga o sube archivos, los juegos en línea pueden dar tirones. Se arregla en el router, activando SQM o QoS, o limitando la velocidad de las descargas."
        }
    }
}

/// Name and what it means, with the holes to fill in: the code of a blue screen, or the file where a program failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    /// `None`: the name of the program.
    pub title: Option<(&'static str, Option<String>)>,
    pub text: (&'static str, Option<String>),
    /// The repair that helps.
    pub helps: Option<Repair>,
}

pub fn tell(crash: &Crash) -> Told {
    let told = |title, text| Told { title: Some((title, None)), text: (text, None), helps: None };
    match crash.kind {
        Kind::Blue(code) => {
            let (text, helps) = blue(code);
            let title = Some(("Pantalla azul, código {0}", Some(format!("0x{code:X}"))));
            Told { title, text: (text, None), helps }
        }
        Kind::Hardware => told(
            "Error grave de hardware",
            "Lo avisó el propio procesador, la memoria o la placa. Quita cualquier overclock (también XMP o EXPO) y revisa temperaturas y fuente.",
        ),
        Kind::Disk => told(
            "Un disco está fallando",
            "Tiene sectores dañados o él mismo avisa de que va a fallar. Haz copia de lo importante ya.",
        ),
        Kind::Graphics => told(
            "El driver de la gráfica falló",
            "Es lo típico cuando un juego se queda en negro o se cierra sin aviso. Reinstala el driver, quita el overclock de la gráfica y mira su temperatura.",
        ),
        Kind::Power => told(
            "El PC se apagó o reinició de golpe",
            "Windows no llegó a cerrarse ni dejó un código: corte de luz, batería agotada, botón de reinicio, fuente o temperatura. Si pasa jugando, mira primero la fuente y las temperaturas.",
        ),
        Kind::Held => told(
            "Se apagó manteniendo pulsado el botón",
            "Normalmente porque el PC no respondía. Mira qué más hay en esta lista de la misma hora.",
        ),
        Kind::Memory => told(
            "Windows se quedó sin memoria",
            "Los juegos pueden cerrarse por esto. Cierra lo que no uses y deja el archivo de paginación en automático.",
        ),
        Kind::Program => Told { title: None, text: program(crash), helps: None },
    }
}

/// Only the codes with a clear meaning.
fn blue(code: u32) -> (&'static str, Option<Repair>) {
    match code {
        0x116 | 0x117 | 0x119 | 0x113 | 0xEA => (
            "Apunta a la gráfica: reinstala su driver desde la web de NVIDIA, AMD o Intel y quita el overclock si lo tiene.",
            None,
        ),
        0x124 | 0x9C => (
            "Apunta al hardware: quita cualquier overclock (también el perfil XMP o EXPO de la memoria), y revisa temperaturas y fuente.",
            None,
        ),
        0x1A | 0x4E | 0x12B => (
            "Apunta a la memoria: pasa el Diagnóstico de memoria de Windows y prueba sin XMP o EXPO.",
            None,
        ),
        0x7A | 0x24 | 0x77 | 0xF4 => (
            "Apunta al disco: haz copia de lo importante y comprueba el disco.",
            Some(Repair::Disk),
        ),
        0xA | 0xD1 | 0x9F | 0x133 | 0xC2 | 0x3B => (
            "Suele ser un driver: actualiza los de gráfica, red y chipset, o quita el último que instalaste.",
            None,
        ),
        _ => ("Busca ese código en la web de Microsoft para saber a qué apunta.", None),
    }
}

fn program(crash: &Crash) -> (&'static str, Option<String>) {
    const GAME: &str =
        "Se cerró por un fallo. Si es un juego, comprueba sus archivos desde Steam o su launcher.";
    let Some(file) = &crash.module else { return ("Dejó de responder.", None) };
    let is_own = file.eq_ignore_ascii_case(&format!("{}.exe", crash.name));
    match module(file) {
        Module::Graphics => {
            ("Falló dentro del driver de la gráfica: reinstálalo desde la web de su marca.", None)
        }
        Module::Overlay => (
            "Falló dentro de una ventana superpuesta ({0}): prueba a desactivarla.",
            Some(file.clone()),
        ),
        Module::Windows => (GAME, None),
        Module::Other if is_own || file.is_empty() => (GAME, None),
        Module::Other => ("Se cerró por un fallo en {0}.", Some(file.clone())),
    }
}
