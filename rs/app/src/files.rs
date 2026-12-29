//! The page that checks a file: what is known of it so far, and the key of VirusTotal.

use std::fmt;
use std::path::{Path, PathBuf};

use optieleven_core::files::answer::{
    Answer, Defender, Engines, Facts, Signature, Why, Word, answer,
};
use optieleven_core::files::links::{page_url, search_url};
use optieleven_core::files::name::{Trick, kind, shown, trick};
use optieleven_core::files::read::{Origin, ReadError, Seen};
use optieleven_core::files::virustotal::{Known, Trouble};

use crate::key::{Key, Whose};

/// What VirusTotal said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Known(Known),
    /// It has never seen the file.
    Unknown,
    /// Nothing went out.
    NoKey,
    Trouble(Trouble),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub signature: Signature,
    pub origin: Option<Origin>,
}

/// Each one comes when it is ready.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// It was a shortcut: this is what it opens.
    Really(PathBuf),
    Seen(Result<Seen, ReadError>),
    Signed(Signed),
    Scanned(Defender),
    Asked(Asked),
}

/// What is being written in the box of the key. `Debug` does not show it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Typed(String);

impl Typed {
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

impl From<String> for Typed {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl fmt::Debug for Typed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Typed(hidden)")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileMessage {
    Choose,
    Picked(Option<PathBuf>),
    Dropped(Vec<PathBuf>),
    Part {
        number: u64,
        part: Part,
    },
    AskAgain,
    ShowInFolder,
    SeeInVirusTotal,
    /// From the settings: the card that asks for one comes back.
    WantKey,
    /// `Err`: it could not be saved or taken away.
    KeyIs(Result<bool, ()>),
    Typed(Typed),
    SaveKey,
    ForgetKey,
    GetKey,
    NotNow,
    Link(String),
    SearchLink,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileOrder {
    LookForKey,
    Choose,
    /// It stops the one before.
    Check {
        number: u64,
        path: PathBuf,
    },
    /// Only VirusTotal, for the file that is open.
    Ask {
        number: u64,
        sha256: String,
    },
    SaveKey(Key),
    ForgetKey,
    Show(PathBuf),
    Browse(String),
}

/// The file on the screen. What is `None` is still being looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub path: PathBuf,
    pub name: String,
    pub seen: Option<Seen>,
    pub signed: Option<Signed>,
    pub defender: Option<Defender>,
    pub asked: Option<Asked>,
}

impl Checked {
    fn new(path: PathBuf) -> Self {
        let name = name(&path);
        Self { path, name, seen: None, signed: None, defender: None, asked: None }
    }

    /// The name as it is, also when it is written to look like another one.
    pub fn shown(&self) -> String {
        shown(&self.name)
    }

    /// `None` until everything is known. Only a threat does not wait.
    pub fn answer(&self) -> Option<Answer> {
        let threat = matches!(self.defender, Some(Defender::Threat(_)));
        let all = self.seen.is_some() && self.signed.is_some() && self.asked.is_some();
        if !threat && !(all && self.defender.is_some()) {
            return None;
        }
        let from_internet = self.origin().is_some_and(Origin::is_internet);
        let head = self.seen.as_ref().map_or(&[][..], |seen| &seen.head);
        Some(answer(&Facts {
            kind: kind(&self.name, head),
            trick: trick(&self.name, head, from_internet),
            from_internet,
            signature: self.signed.as_ref().map_or(Signature::None, |s| s.signature.clone()),
            defender: self.defender.clone()?,
            engines: match self.asked {
                Some(Asked::Known(known)) => Engines::Known(known),
                Some(Asked::Unknown) => Engines::Unknown,
                Some(Asked::NoKey | Asked::Trouble(_)) | None => Engines::NotAsked,
            },
        }))
    }

    /// One sentence that says what decided, and what goes in its holes.
    pub fn reason(&self, answer: Answer) -> (&'static str, Vec<String>) {
        let (flagged, all) = match self.asked {
            Some(Asked::Known(known)) => (known.flagged, known.asked),
            _ => (0, 0),
        };
        let numbers = vec![flagged.to_string(), all.to_string()];
        let who = || match self.signed.as_ref().map(|signed| &signed.signature) {
            Some(Signature::Valid(who)) => vec![who.clone()],
            _ => vec![String::new()],
        };
        let text = match answer.why {
            Why::Defender => "Microsoft Defender ha encontrado una amenaza.",
            Why::ManyEngines | Why::SomeEngines if flagged == 1 => {
                return ("Lo marca {0} de {1} antivirus.", numbers);
            }
            Why::ManyEngines | Why::SomeEngines => {
                return ("Lo marcan {0} de {1} antivirus.", numbers);
            }
            Why::FewEngines => {
                return (
                    "Lo marcan {0} de {1} antivirus, pero está bien firmado. Puede ser un error suyo.",
                    numbers,
                );
            }
            Why::Trick(Trick::Double) => "Es un programa que se hace pasar por un documento.",
            Why::Trick(Trick::Content) => {
                "Por dentro es un programa, aunque su nombre diga otra cosa."
            }
            Why::Trick(Trick::Turned | Trick::Spaces) => {
                "Su nombre está escrito para esconder que es un programa."
            }
            Why::Withdrawn => "Windows no se fía de quien lo ha firmado.",
            Why::Changed => "Alguien lo ha cambiado después de firmarlo.",
            Why::New => "Ningún antivirus lo marca, pero es muy nuevo.",
            Why::CleanSigned => {
                return ("Ningún antivirus lo marca y lo firma {0}.", who());
            }
            Why::Clean => "Ningún antivirus lo marca.",
            Why::CleanUnsigned => "Ningún antivirus lo marca, pero no está firmado.",
            Why::NobodySigned => {
                return ("Lo firma {0}, pero faltan datos de antivirus.", who());
            }
            Why::NobodyProgram => "Es un programa sin firma y faltan datos de antivirus.",
            Why::NobodyPackage => {
                "Viene de Internet y puede llevar programas dentro. Faltan datos de antivirus."
            }
            Why::Nobody => "No se ve nada raro, pero faltan datos de antivirus.",
        };
        (text, Vec::new())
    }

    pub fn origin(&self) -> Option<&Origin> {
        self.signed.as_ref()?.origin.as_ref()
    }
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

const NOT_A_KEY: &str = "Eso no es una clave de VirusTotal: tiene 64 letras y números.";
const NOT_SAVED: &str = "No se ha podido guardar el cambio de la clave.";
/// Where VirusTotal shows the key of each account.
const KEY_PAGE: &str = "https://www.virustotal.com/gui/my-apikey";

#[derive(Debug, Default)]
pub struct Files {
    /// Of the last file. What comes with another one is late.
    number: u64,
    open: Option<Checked>,
    problem: Option<&'static str>,
    only_first: bool,
    has_key: Option<bool>,
    typed: Typed,
    key_problem: Option<&'static str>,
    link: String,
    link_problem: bool,
}

impl Files {
    pub fn checked(&self) -> Option<&Checked> {
        self.open.as_ref()
    }

    /// Why the last one could not be checked. In Spanish, like all the texts in the code.
    pub fn problem(&self) -> Option<&'static str> {
        self.problem
    }

    /// More than one was dropped.
    pub fn only_first(&self) -> bool {
        self.only_first
    }

    /// `None`: it is not known yet.
    pub fn has_key(&self) -> Option<bool> {
        self.has_key
    }

    /// There is none, or VirusTotal does not accept the one there is.
    pub fn wants_key(&self) -> bool {
        let refused = Some(Asked::Trouble(Trouble::Key));
        self.has_key == Some(false) || self.open.as_ref().is_some_and(|f| f.asked == refused)
    }

    pub fn key_problem(&self) -> Option<&'static str> {
        self.key_problem
    }

    /// Something is written in the box of the key.
    pub fn is_typing(&self) -> bool {
        !self.typed.0.is_empty()
    }

    pub fn link(&self) -> &str {
        &self.link
    }

    pub fn link_problem(&self) -> bool {
        self.link_problem
    }

    /// What goes after `?` can be of the person, and the page of VirusTotal is public.
    pub fn link_is_private(&self) -> bool {
        self.link.split('#').next().is_some_and(|link| link.contains('?'))
            && search_url(&self.link).is_some()
    }

    pub fn update(&mut self, message: FileMessage) -> Vec<FileOrder> {
        match message {
            FileMessage::Choose => return vec![FileOrder::Choose],
            FileMessage::Picked(path) => return self.check(path.into_iter().collect()),
            FileMessage::Dropped(paths) => return self.check(paths),
            FileMessage::Part { number, part } => {
                if number == self.number {
                    self.part(part);
                }
            }
            FileMessage::AskAgain => return self.ask(),
            FileMessage::ShowInFolder => {
                return self.open.iter().map(|file| FileOrder::Show(file.path.clone())).collect();
            }
            FileMessage::SeeInVirusTotal => {
                let seen = self.open.as_ref().and_then(|file| file.seen.as_ref());
                let url = seen.and_then(|seen| page_url(&seen.sha256));
                return url.into_iter().map(FileOrder::Browse).collect();
            }
            FileMessage::KeyIs(Ok(has)) => {
                self.has_key = Some(has);
                self.key_problem = None;
                self.typed = Typed::default();
                let without = [Some(Asked::NoKey), Some(Asked::Trouble(Trouble::Key))];
                if has && self.open.as_ref().is_some_and(|file| without.contains(&file.asked)) {
                    return self.ask();
                }
            }
            FileMessage::KeyIs(Err(())) => self.key_problem = Some(NOT_SAVED),
            FileMessage::Typed(typed) => {
                self.typed = typed;
                self.key_problem = None;
            }
            FileMessage::SaveKey => match Key::new(Whose::VirusTotal, self.typed.text()) {
                Some(key) => return vec![FileOrder::SaveKey(key)],
                None => self.key_problem = Some(NOT_A_KEY),
            },
            FileMessage::ForgetKey => return vec![FileOrder::ForgetKey],
            FileMessage::GetKey => return vec![FileOrder::Browse(KEY_PAGE.into())],
            // they are a preference: the state keeps it
            FileMessage::NotNow | FileMessage::WantKey => {}
            FileMessage::Link(link) => {
                self.link = link;
                self.link_problem = false;
            }
            FileMessage::SearchLink => match search_url(&self.link) {
                Some(url) => return vec![FileOrder::Browse(url)],
                None => self.link_problem = !self.link.trim().is_empty(),
            },
        }
        Vec::new()
    }

    fn check(&mut self, paths: Vec<PathBuf>) -> Vec<FileOrder> {
        let more = paths.len() > 1;
        let Some(path) = paths.into_iter().next() else { return Vec::new() };
        self.number += 1;
        self.only_first = more;
        self.problem = None;
        self.open = Some(Checked::new(path.clone()));
        vec![FileOrder::Check { number: self.number, path }]
    }

    /// Again, or for the first time if there was no key.
    fn ask(&mut self) -> Vec<FileOrder> {
        let Some(file) = &mut self.open else { return Vec::new() };
        let without = matches!(file.asked, Some(Asked::NoKey | Asked::Trouble(_)));
        let Some(seen) = file.seen.as_ref().filter(|_| without) else { return Vec::new() };
        file.asked = None;
        vec![FileOrder::Ask { number: self.number, sha256: seen.sha256.clone() }]
    }

    fn part(&mut self, part: Part) {
        let Some(file) = &mut self.open else { return };
        match part {
            Part::Really(path) => *file = Checked::new(path),
            Part::Seen(Ok(seen)) => file.seen = Some(seen),
            Part::Seen(Err(ReadError::Virus)) => {
                // Defender may say its name later, or may have said it already
                if !matches!(file.defender, Some(Defender::Threat(_))) {
                    file.defender = Some(Defender::Threat(None));
                }
                // without its fingerprint there is nothing to ask
                file.asked = Some(Asked::NoKey);
            }
            Part::Seen(Err(error)) => {
                self.open = None;
                self.problem = Some(why(error));
            }
            Part::Signed(signed) => file.signed = Some(signed),
            Part::Scanned(found) => {
                let threat = matches!(file.defender, Some(Defender::Threat(_)));
                if !threat || matches!(found, Defender::Threat(Some(_))) {
                    file.defender = Some(found);
                }
            }
            Part::Asked(asked) => file.asked = Some(asked),
        }
    }
}

fn why(error: ReadError) -> &'static str {
    match error {
        ReadError::Missing => "Ese archivo ya no está.",
        ReadError::Busy => "Otro programa está usando el archivo. Ciérralo y prueba otra vez.",
        ReadError::Denied => "Windows no deja leer ese archivo con tu cuenta.",
        ReadError::Folder => "Eso es una carpeta. Suelta un archivo.",
        ReadError::Virus | ReadError::Stopped | ReadError::Other => {
            "No se ha podido leer el archivo."
        }
    }
}

/// Why VirusTotal did not answer, in a few words.
pub fn trouble(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Key => "VirusTotal no acepta tu clave",
        Trouble::Limit => "Has llegado al límite de tu clave",
        Trouble::Offline => "Sin conexión con VirusTotal",
        Trouble::Slow => "VirusTotal tarda demasiado",
        Trouble::Proxy => "Tu red pide una contraseña",
        Trouble::Down => "VirusTotal no funciona ahora",
        Trouble::Strange => "VirusTotal no ha respondido bien",
    }
}

pub fn word(word: Word) -> &'static str {
    match word {
        Word::Safe => "Seguro",
        Word::ProbablySafe => "Probablemente seguro",
        Word::Suspicious => "Sospechoso",
        Word::Dangerous => "Peligroso",
    }
}
