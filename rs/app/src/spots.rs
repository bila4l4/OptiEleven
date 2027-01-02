//! What the search finds besides the pages: the parts of the tools, by their name and by what the person sees going wrong.

use optieleven_core::network::dns::Dns;
use optieleven_core::repair::Repair;
use optieleven_core::tools::toolbox::Tool;

use crate::areas::Area;
use crate::edition::STORE;
use crate::play::GameTab;
use crate::programs::ProgramTab;
use crate::repair::{self, RepairTab};
use crate::space::CleanTab;
use crate::state::{Page, Tab};
use crate::tools::{self, ToolTab};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Games(GameTab),
    Repair(RepairTab),
    Clean(CleanTab),
    Programs(ProgramTab),
    Tools(ToolTab),
    Optimize(Tab),
    /// What the PC is made of.
    Parts,
    /// Something of a page that has no parts.
    In(Page),
}

/// The parts of a page that another window of ours can ask for, with what is written after `--page`.
const PARTS: [(&str, Spot); 23] = [
    ("check.parts", Spot::Parts),
    ("optimize.recommended", Spot::Optimize(Tab::Recommended)),
    ("optimize.performance", Spot::Optimize(Tab::Performance)),
    ("optimize.looks", Spot::Optimize(Tab::Looks)),
    ("optimize.games", Spot::Optimize(Tab::Games)),
    ("optimize.privacy", Spot::Optimize(Tab::Privacy)),
    ("optimize.startup", Spot::Optimize(Tab::Startup)),
    ("games.mine", Spot::Games(GameTab::Mine)),
    ("games.session", Spot::Games(GameTab::Session)),
    ("games.fps", Spot::Games(GameTab::Fps)),
    ("clean.junk", Spot::Clean(CleanTab::Junk)),
    ("clean.large", Spot::Clean(CleanTab::Large)),
    ("clean.same", Spot::Clean(CleanTab::Same)),
    ("clean.disk", Spot::Clean(CleanTab::Disk)),
    ("programs.install", Spot::Programs(ProgramTab::Install)),
    ("programs.update", Spot::Programs(ProgramTab::Update)),
    ("programs.remove", Spot::Programs(ProgramTab::Remove)),
    ("repair.fix", Spot::Repair(RepairTab::Fix)),
    ("repair.net", Spot::Repair(RepairTab::Net)),
    ("repair.crashes", Spot::Repair(RepairTab::Crashes)),
    ("tools.windows", Spot::Tools(ToolTab::Shortcuts)),
    ("tools.popups", Spot::Tools(ToolTab::Popups)),
    ("tools.defaults", Spot::Tools(ToolTab::Defaults)),
];

impl Spot {
    pub fn page(self) -> Page {
        match self {
            Self::Games(_) => Page::Games,
            Self::Repair(_) => Page::Repair,
            Self::Clean(_) => Page::Clean,
            Self::Programs(_) => Page::Programs,
            Self::Tools(_) => Page::Tools,
            Self::Optimize(_) => Page::Optimize,
            Self::Parts => Page::Check,
            Self::In(page) => page,
        }
    }

    /// What is written after `--page`. A part without a word of its own opens its page.
    pub fn word(self) -> &'static str {
        let part = PARTS.iter().find(|(_, spot)| *spot == self);
        part.map_or_else(|| self.page().word(), |(word, _)| word)
    }

    /// Only the parts: `Page::named` knows the rest.
    pub fn named(word: &str) -> Option<Self> {
        PARTS.iter().find(|(name, _)| name.eq_ignore_ascii_case(word)).map(|(_, spot)| *spot)
    }

    /// How one window says it to another one.
    pub fn number(self) -> usize {
        let part = PARTS.iter().position(|(_, spot)| *spot == self);
        let page = || Page::ALL.iter().position(|page| *page == self.page()).unwrap_or(0);
        part.map_or_else(page, |part| Page::ALL.len() + part)
    }

    pub fn numbered(number: usize) -> Option<Self> {
        let part = || PARTS.get(number.checked_sub(Page::ALL.len())?).map(|(_, spot)| *spot);
        Page::ALL.get(number).map(|page| Self::In(*page)).or_else(part)
    }
}

/// The name in Spanish, other words for it, and where it is.
pub fn all() -> Vec<(&'static str, &'static str, Spot)> {
    use Spot::{Clean, Games, In, Programs, Repair as Fix};
    let (fix, net) = (Fix(RepairTab::Fix), Fix(RepairTab::Net));
    let mut all = vec![
        ("Deshacer cambios", "historial volver atras history undo changes", In(Page::History)),
        (
            "Herramientas de Windows",
            "accesos utilidades tools shortcuts",
            Spot::Tools(ToolTab::Shortcuts),
        ),
        (
            "Sesión de juego",
            "booster boost cerrar programas liberar memoria ram rendimiento free memory session",
            Games(GameTab::Session),
        ),
        (
            "Medir FPS",
            "benchmark fotogramas presentmon tirones stutter frames",
            Games(GameTab::Fps),
        ),
        ("Test de velocidad", "internet megas mbps descarga subida speed bandwidth", net),
        (
            "Prueba de lag",
            "ping latencia jitter perdida paquetes cortes tirones online packet loss",
            net,
        ),
        ("Servidores DNS", "cloudflare google quad9 1.1.1.1 8.8.8.8", net),
        (
            "Fallos y reinicios",
            "pantalla azul pantallazo bsod crash cierra apaga solo blue screen",
            Fix(RepairTab::Crashes),
        ),
        ("Estado de la batería", "portatil capacidad ciclos battery laptop", fix),
        ("Archivos grandes", "pesados espacio big large files", Clean(CleanTab::Large)),
        ("Descargas olvidadas", "viejas antiguas downloads old forgotten", Clean(CleanTab::Large)),
        ("Archivos repetidos", "duplicados copias duplicate", Clean(CleanTab::Same)),
        ("Qué ocupa el disco", "espacio lleno almacenamiento storage full", Clean(CleanTab::Disk)),
        ("Papelera de reciclaje", "vaciar recycle bin trash", Clean(CleanTab::Junk)),
        (
            "Piezas del PC",
            "hardware bios placa base procesador grafica tpm especificaciones specs motherboard",
            Spot::Parts,
        ),
        ("Liberar memoria", "ram free memory lento", In(Page::Home)),
        (
            "Ventanas molestas",
            "anuncios emergentes publicidad avisos bloquear popups ads block",
            Spot::Tools(ToolTab::Popups),
        ),
        (
            "Apps predeterminadas",
            "navegador pdf correo abrir con cambiado default apps browser",
            Spot::Tools(ToolTab::Defaults),
        ),
        ("Barra flotante", "widget memoria escritorio floating bar toolbar", In(Page::Settings)),
        (
            "Icono junto al reloj",
            "bandeja tray ventana pequeña atajo teclas inicio boost shortcut",
            In(Page::Settings),
        ),
        (
            "Actualizarse sola",
            "version nueva actualizacion novedades buscar optieleven update new",
            In(Page::Settings),
        ),
        (
            "Pedir permiso cada vez",
            "administrador uac control de cuentas aviso admin prompt permission",
            In(Page::Settings),
        ),
        (
            "Punto de restauración",
            "copia seguridad sistema volver atras backup restore point",
            In(Page::Settings),
        ),
        (
            "Perfil",
            "exportar importar guardar ajustes otro pc profile export import",
            In(Page::Settings),
        ),
        (
            "Mostrar detalles técnicos",
            "registro claves servicios tareas experto registry expert",
            In(Page::Settings),
        ),
        (
            "Instalar programas",
            "winget chrome discord steam install apps",
            Programs(ProgramTab::Install),
        ),
        ("Actualizar programas", "winget versiones update upgrade", Programs(ProgramTab::Update)),
        (
            "Desinstalar programas",
            "quitar restos bloatware uninstall remove",
            Programs(ProgramTab::Remove),
        ),
    ];
    all.extend(Tool::ALL.map(|tool| {
        let [name, more] = tools::words(tool);
        (name, more, Spot::Tools(ToolTab::Shortcuts))
    }));
    all.extend(Repair::ALL.map(|one| {
        let more = match one {
            Repair::Files => "sfc scannow dism reparar windows corrupto",
            Repair::Network => "winsock tcp ip wifi restablecer reset network",
            Repair::Updates => "windows update softwaredistribution error 0x80070002 0x800f0831",
            Repair::Disk => "chkdsk sectores disk check",
            Repair::Components => "winsxs dism limpiar component store",
            Repair::Names => "dns flushdns cache",
            Repair::Store => "wsreset xbox tienda",
            Repair::Icons => "iconcache escritorio icons blank",
        };
        (repair::words(one)[0], more, if one == Repair::Names { net } else { fix })
    }));
    if STORE {
        // on these two pages there are also things that this edition does not have
        let gone = ["Servidores DNS", repair::words(Repair::Names)[0]];
        all.retain(|(name, _, spot)| {
            let kept = ["Barra flotante", "Icono junto al reloj"].contains(name);
            Area::of(*spot).is_some()
                && (*spot != In(Page::Settings) || kept)
                && !gone.contains(name)
        });
    }
    all
}

/// The name of the servers and what they are for. In Spanish.
pub fn dns_words(dns: Dns) -> [&'static str; 2] {
    match dns {
        Dns::Auto => ["Automático", "Los del router o tu operador"],
        Dns::Cloudflare => ["Cloudflare", "Rápido y sin registro de consultas"],
        Dns::Google => ["Google", "Estable en casi cualquier país"],
        Dns::Quad9 => ["Quad9", "Bloquea dominios de malware"],
        Dns::Own => ["Los que tenías", "Escritos a mano antes de cambiarlos aquí"],
    }
}
