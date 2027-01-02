//! The page that checks the PC: what was found, and what the AI says of it.

use std::collections::BTreeSet;

use optieleven_core::check::ai::{self, Answer, Left, Model, QUESTION_MOST, Trouble};
use optieleven_core::check::facts::{Disk, Facts, Maker, Shape};
use optieleven_core::check::rules::{Fix, Level, Part, Place, Point, Report};
use optieleven_core::words::Words;

use crate::edition::report_of;
use crate::files::Typed;
use crate::key::{Key, Whose};

/// Who answers the questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brain {
    /// There is no key, and our server is not there yet.
    None,
    Ours,
    /// Claude, with the key of the person.
    Own,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CheckMessage {
    Start,
    /// One part has been read.
    Looked {
        number: u64,
        part: Part,
    },
    Read {
        number: u64,
        facts: Box<Facts>,
        /// The names that do not go out.
        private: Vec<String>,
    },
    ShapeIs(Option<Shape>),
    /// A point has opened, or closed. Also the ones that the window closes by itself.
    Open(String, bool),
    /// One of the pieces: only its points are shown, and with the same one again, all of them.
    Pick(Part),
    /// The button of a point.
    Fix(String),
    Explain,
    Typing(String),
    Ask,
    /// Enter, with what is written.
    Entered(String),
    /// To the history, where each one is.
    SeeSent,
    /// The report, for the AI that the person already uses.
    Copy,
    Copied(bool),
    /// The text of the answer, and what is left of the week if it was our server.
    Said {
        number: u64,
        said: Result<(String, Option<Left>), Trouble>,
    },
    /// `Err`: the key could not be saved or taken away.
    BrainIs(Result<Brain, ()>),
    Key(Typed),
    SaveKey,
    ForgetKey,
    GetKey,
    /// From the settings: to where the key is written.
    WantKey,
    NotNow,
    Model(Model),
    /// Taking the permission back.
    Forbid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOrder {
    /// Who answers, and what the PC looks like.
    LookAround,
    Look {
        number: u64,
    },
    Say {
        number: u64,
        text: String,
        model: Model,
    },
    SaveKey(Key),
    ForgetKey,
    Open(Place),
    Site(Maker),
    Browse(&'static str),
    Copy(String),
}

/// A question and its answer. `None`: it is thinking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    pub question: String,
    pub said: Option<Result<String, Trouble>>,
}

/// Where a point goes in the page, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Risk,
    Better,
    /// It was one of the others, and not any more.
    Fixed,
    Fine,
}

const NOT_A_KEY: &str = "Eso no es una clave de Claude: empieza por sk-ant-.";
const NOT_SAVED: &str = "No se ha podido guardar el cambio de la clave.";
/// Where Claude gives the keys.
const KEY_PAGE: &str = "https://platform.claude.com/settings/keys";

#[derive(Debug, Default)]
pub struct Check {
    /// Of the last check. What comes with another one is late.
    number: u64,
    looking: bool,
    looked: BTreeSet<Part>,
    shape: Option<Shape>,
    facts: Facts,
    private: Vec<String>,
    report: Option<Report>,
    opened: Option<String>,
    /// Only what is of this piece is shown.
    picked: Option<Part>,
    /// The report that the AI explains.
    explained: Option<Result<Answer, Trouble>>,
    explaining: bool,
    talks: Vec<Talk>,
    question: String,
    left: Option<Left>,
    copied: Option<bool>,
    brain: Option<Brain>,
    typed: Typed,
    /// The person comes from the settings to write one.
    adding: bool,
    key_problem: Option<&'static str>,
}

impl Check {
    pub fn is_looking(&self) -> bool {
        self.looking
    }

    /// It has been read, in the check that is running.
    pub fn has_looked(&self, part: Part) -> bool {
        self.looked.contains(&part)
            || matches!(part, Part::Disk(_)) && self.looked.contains(&Part::Disk(0))
    }

    pub fn is_laptop(&self) -> bool {
        self.shape == Some(Shape::Laptop)
    }

    pub fn disks(&self) -> &[Disk] {
        self.facts.disks.as_deref().unwrap_or_default()
    }

    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// The piece whose points are the only ones shown.
    pub fn picked(&self) -> Option<Part> {
        self.picked
    }

    pub fn report(&self) -> Option<&Report> {
        self.report.as_ref()
    }

    /// In the order of the AI, if it has said one. A point never leaves its level.
    pub fn points(&self) -> Vec<&Point> {
        let mut points: Vec<_> = self.report.iter().flat_map(|report| &report.points).collect();
        if let Some(Ok(answer)) = &self.explained {
            let place = |key: &str| answer.order.iter().position(|(known, _)| known == key);
            points.sort_by_key(|p| (p.level, place(&p.key).unwrap_or(usize::MAX)));
        }
        points
    }

    fn point(&self, key: &str) -> Option<&Point> {
        self.report.as_ref()?.points.iter().find(|point| point.key == key)
    }

    pub fn fix(&self, key: &str) -> Option<&Fix> {
        self.point(key)?.fix.as_ref()
    }

    pub fn opened(&self) -> Option<&Point> {
        self.point(self.opened.as_deref()?)
    }

    /// What the AI adds to a point.
    pub fn why(&self, key: &str) -> Option<&str> {
        let answer = self.explained.as_ref()?.as_ref().ok()?;
        let (_, why) = answer.order.iter().find(|(known, _)| known == key)?;
        (!why.is_empty()).then_some(why)
    }

    pub fn explained(&self) -> Option<&Result<Answer, Trouble>> {
        self.explained.as_ref()
    }

    pub fn is_explaining(&self) -> bool {
        self.explaining
    }

    /// The AI is thinking.
    pub fn is_busy(&self) -> bool {
        self.explaining || self.talks.last().is_some_and(|talk| talk.said.is_none())
    }

    pub fn talks(&self) -> &[Talk] {
        &self.talks
    }

    pub fn question(&self) -> &str {
        &self.question
    }

    pub fn left(&self) -> Option<Left> {
        self.left
    }

    /// `None`: it is not known yet.
    pub fn brain(&self) -> Option<Brain> {
        self.brain
    }

    /// The person is going to write one, there is nobody to ask, or Claude does not accept the one there is.
    pub fn wants_key(&self) -> bool {
        let refused = Some(Trouble::Key);
        let last = self.talks.last().and_then(|talk| talk.said.as_ref()?.as_ref().err().copied());
        let first = self.explained.as_ref().and_then(|said| said.as_ref().err().copied());
        self.adding
            || self.brain == Some(Brain::None)
            || (self.brain == Some(Brain::Own) && (last == refused || first == refused))
    }

    pub fn is_adding_key(&self) -> bool {
        self.adding
    }

    pub fn is_typing_key(&self) -> bool {
        !self.typed.text().is_empty()
    }

    pub fn key_problem(&self) -> Option<&'static str> {
        self.key_problem
    }

    /// What would go out with this question, or with none. `None`: there is nothing to send, or nobody to send it to.
    pub(crate) fn sent(&self, words: &Words, question: &str) -> Option<String> {
        let report = self.report.as_ref()?;
        if self.is_busy() || matches!(self.brain, None | Some(Brain::None)) {
            return None;
        }
        Some(ai::sent(report, &self.facts, words, question, &self.private))
    }

    /// It goes nowhere by itself, so it needs neither somebody to ask nor a permission.
    pub(crate) fn pasted(&self, words: &Words) -> Option<String> {
        let question = self.question.trim();
        let sent = ai::sent(self.report.as_ref()?, &self.facts, words, "", &self.private);
        Some(ai::pasted(&sent, words, question, &self.private))
    }

    /// Whether the report could be copied, until the question changes.
    pub fn copied(&self) -> Option<bool> {
        self.copied
    }

    /// The person has said yes to this text.
    pub(crate) fn say(&mut self, question: String, text: String, model: Model) -> CheckOrder {
        if question.is_empty() {
            self.explaining = true;
        } else {
            self.talks.push(Talk { question, said: None });
            self.question.clear();
            self.copied = None;
        }
        CheckOrder::Say { number: self.number, text, model }
    }

    pub(crate) fn update(&mut self, message: CheckMessage) -> Vec<CheckOrder> {
        match message {
            CheckMessage::Start if !self.looking => {
                *self = Self {
                    number: self.number + 1,
                    looking: true,
                    shape: self.shape,
                    left: self.left,
                    brain: self.brain,
                    ..Self::default()
                };
                return vec![CheckOrder::Look { number: self.number }];
            }
            CheckMessage::Looked { number, part } if number == self.number => {
                self.looked.insert(part);
            }
            CheckMessage::Read { number, facts, private } if number == self.number => {
                let report = report_of(&facts);
                self.looking = false;
                self.shape = facts.shape.or(self.shape);
                let first = report.points.first().filter(|point| point.level != Level::Fine);
                self.opened = first.map(|point| point.key.clone());
                (self.facts, self.private, self.report) = (*facts, private, Some(report));
            }
            CheckMessage::ShapeIs(shape) => self.shape = shape.or(self.shape),
            CheckMessage::Open(key, true) => self.opened = Some(key),
            CheckMessage::Open(key, false) => {
                self.opened.take_if(|opened| *opened == key);
            }
            CheckMessage::Pick(part) if self.picked == Some(part) => self.picked = None,
            CheckMessage::Pick(part) => {
                let points = self.points();
                let first = points.into_iter().find(|point| point.part == part);
                if let Some(key) = first.map(|point| point.key.clone()) {
                    (self.opened, self.picked) = (Some(key), Some(part));
                }
            }
            CheckMessage::Typing(question) | CheckMessage::Entered(question) => {
                let question: String = question.chars().take(QUESTION_MOST).collect();
                if question != self.question {
                    (self.question, self.copied) = (question, None);
                }
            }
            CheckMessage::Copied(done) => self.copied = Some(done),
            CheckMessage::Said { number, said } if number == self.number => self.said(said),
            CheckMessage::BrainIs(Ok(brain)) => {
                self.brain = Some(brain);
                self.adding = false;
                self.key_problem = None;
                self.typed = Typed::default();
                // what was wrong with the other key is not with this one
                self.explained.take_if(|said| *said == Err(Trouble::Key));
                self.talks.retain(|talk| talk.said != Some(Err(Trouble::Key)));
            }
            CheckMessage::BrainIs(Err(())) => self.key_problem = Some(NOT_SAVED),
            CheckMessage::WantKey => self.adding = true,
            CheckMessage::NotNow => {
                (self.adding, self.key_problem) = (false, None);
                self.typed = Typed::default();
            }
            CheckMessage::Key(typed) => {
                self.typed = typed;
                self.key_problem = None;
            }
            CheckMessage::SaveKey => match Key::new(Whose::Claude, self.typed.text()) {
                Some(key) => return vec![CheckOrder::SaveKey(key)],
                None => self.key_problem = Some(NOT_A_KEY),
            },
            CheckMessage::ForgetKey => return vec![CheckOrder::ForgetKey],
            CheckMessage::GetKey => return vec![CheckOrder::Browse(KEY_PAGE)],
            // late, or for the state
            _ => {}
        }
        Vec::new()
    }

    fn said(&mut self, said: Result<(String, Option<Left>), Trouble>) {
        let Some(report) = &self.report else { return };
        let answer = said.and_then(|(text, left)| {
            self.left = left;
            ai::answer(&text, report).ok_or(Trouble::Strange)
        });
        match self.talks.last_mut().filter(|talk| talk.said.is_none()) {
            Some(talk) => {
                let words = |a: Answer| if a.answer.is_empty() { a.summary } else { a.answer };
                if answer.is_err() && self.question.is_empty() {
                    self.question.clone_from(&talk.question);
                }
                talk.said = Some(answer.map(words));
            }
            None => {
                self.explaining = false;
                self.explained = Some(answer);
            }
        }
    }
}

/// What the button of a point says. `None`: it has no button, only steps.
pub fn button(fix: &Fix) -> Option<&'static str> {
    use optieleven_core::check::rules::DefenderJob;
    Some(match fix {
        Fix::Defender(DefenderJob::On) => "Encenderlo",
        Fix::Defender(DefenderJob::Update) => "Ponerlo al día",
        Fix::Defender(DefenderJob::Scan) => "Quitarla",
        Fix::Startup { .. } => "Que no lo busque más",
        Fix::File(_) => "Comprobar el archivo",
        Fix::Open(Place::Updates) => "Abrir Windows Update",
        Fix::Open(Place::Drivers) => "Buscar controladores",
        Fix::Open(Place::Security) => "Abrir Seguridad de Windows",
        Fix::Open(Place::Storage) => "Ver qué ocupa sitio",
        Fix::Open(Place::Screen) => "Abrir los ajustes de pantalla",
        Fix::Open(Place::StartupApps) => "Elegir cuáles",
        Fix::Site(_) => "Abrir la página del fabricante",
        Fix::Tweaks | Fix::Openings => "Verlos",
        Fix::Steps(_) => return None,
    })
}
