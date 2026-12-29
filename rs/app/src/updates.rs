//! The new versions of OptiEleven, and whether Windows asks each time. The window only looks if there is one: the
//! administrator program looks again, downloads it and checks it.

use optieleven_core::link::{Event, Request};

use crate::state::Gone;

/// How this copy is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Around {
    pub version: String,
    /// In Program Files, where only an administrator writes.
    pub installed: bool,
    /// The administrator program opens without a question.
    pub silent: bool,
    /// The person wants to be asked each time.
    pub asks: bool,
    /// User Account Control is at its highest: Windows asks always, whatever is said here.
    pub windows_asks: bool,
    pub enabled: bool,
    /// It has not looked today.
    pub due: bool,
    /// One that was already downloaded.
    pub waiting: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateMessage {
    // ---------- of the threads
    Around(Around),
    Found {
        by_person: bool,
        newest: Result<Option<String>, String>,
    },
    /// How much of the installer is here.
    Percent(u8),
    Failed(String),
    // ---------- of the person
    Look,
    Bring,
    Restart,
    Enabled(bool),
    Ask(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateWork {
    LookAround,
    /// Whether there is a newer version.
    Look {
        by_person: bool,
    },
    Enabled(bool),
    /// For a copy that is not in Program Files: the installer of the new version, which opens when it is here.
    Installer,
    /// Closes this window.
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    Work(UpdateWork),
    Ask(Request),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum News {
    /// Nothing to say.
    #[default]
    Quiet,
    Looking,
    /// The person looked, and there is nothing newer.
    Newest,
    /// It waits for the person.
    There(String),
    Bringing(String, u8),
    /// It goes in when the window closes.
    Waits(String),
    /// In Spanish.
    Failed(String),
}

#[derive(Debug, Default)]
pub struct Updates {
    around: Option<Around>,
    news: News,
    /// The person pressed something, and wants to see how it goes.
    by_person: bool,
    closing: bool,
}

impl Updates {
    /// `None`: nobody has looked yet.
    pub fn around(&self) -> Option<&Around> {
        self.around.as_ref()
    }

    pub fn news(&self) -> &News {
        &self.news
    }

    /// The person is waiting for it. What happens behind is not shown.
    pub fn is_seen(&self) -> bool {
        match self.news {
            News::Quiet => false,
            News::Bringing(..) | News::Failed(_) => self.by_person,
            _ => true,
        }
    }

    pub(crate) fn update(&mut self, message: UpdateMessage) -> Vec<Do> {
        let work = |work| vec![Do::Work(work)];
        match message {
            UpdateMessage::Around(around) => {
                let looks = around.enabled && around.due;
                // who turned them off finds the one that waited, but it does not go in by itself
                let (waiting, enabled) = (around.waiting.clone(), around.enabled);
                self.around = Some(around);
                match waiting {
                    _ if self.news != News::Quiet => Vec::new(),
                    Some(version) if enabled => self.there(version),
                    Some(version) => {
                        self.news = News::There(version);
                        Vec::new()
                    }
                    None if looks => work(UpdateWork::Look { by_person: false }),
                    None => Vec::new(),
                }
            }
            UpdateMessage::Found { by_person, newest } => {
                self.by_person = by_person;
                match newest {
                    Ok(Some(version)) => return self.there(version),
                    Ok(None) => self.news = if by_person { News::Newest } else { News::Quiet },
                    Err(why) => {
                        self.news = if by_person { News::Failed(why) } else { News::Quiet };
                    }
                }
                Vec::new()
            }
            UpdateMessage::Percent(percent) => self.brought(percent),
            UpdateMessage::Failed(why) => {
                self.news = News::Failed(why);
                Vec::new()
            }
            UpdateMessage::Look => {
                self.by_person = true;
                self.news = News::Looking;
                work(UpdateWork::Look { by_person: true })
            }
            UpdateMessage::Bring => {
                let News::There(version) = &self.news else { return Vec::new() };
                self.by_person = true;
                self.bring(version.clone())
            }
            UpdateMessage::Restart if self.closing => Vec::new(),
            UpdateMessage::Restart => {
                self.closing = true;
                vec![Do::Ask(Request::Restart)]
            }
            UpdateMessage::Enabled(on) => {
                if let Some(around) = &mut self.around {
                    around.enabled = on;
                }
                let mut all = work(UpdateWork::Enabled(on));
                if on && self.news == News::Quiet {
                    all.push(Do::Work(UpdateWork::Look { by_person: false }));
                }
                all
            }
            UpdateMessage::Ask(on) => vec![Do::Ask(Request::Ask { on })],
        }
    }

    /// It comes by itself if Windows does not have to ask anything.
    fn there(&mut self, version: String) -> Vec<Do> {
        if self.around.as_ref().is_some_and(|around| around.installed && around.silent) {
            return self.bring(version);
        }
        self.news = News::There(version);
        Vec::new()
    }

    fn bring(&mut self, version: String) -> Vec<Do> {
        self.news = News::Bringing(version, 0);
        if self.around.as_ref().is_some_and(|around| around.installed) {
            vec![Do::Ask(Request::Update)]
        } else {
            vec![Do::Work(UpdateWork::Installer)]
        }
    }

    fn brought(&mut self, now: u8) -> Vec<Do> {
        if let News::Bringing(_, percent) = &mut self.news {
            *percent = now;
        }
        Vec::new()
    }

    /// What the administrator program says. `false`: it is not about this.
    pub(crate) fn is_about(event: &Event) -> bool {
        use Event::{Asks, Bringing, NoNews, NotBrought, Restarts, Waits};
        matches!(
            event,
            Asks { .. } | Bringing { .. } | NoNews | NotBrought { .. } | Restarts | Waits { .. }
        )
    }

    pub(crate) fn heard(&mut self, event: Event) -> Vec<Do> {
        match event {
            Event::Bringing { percent } => return self.brought(percent),
            Event::Waits { version } => self.news = News::Waits(version),
            Event::NoNews => {
                self.news = if self.by_person { News::Newest } else { News::Quiet };
            }
            Event::NotBrought { why } => self.news = News::Failed(why),
            Event::Restarts => return vec![Do::Work(UpdateWork::Close)],
            Event::Asks { on } => {
                if let Some(around) = &mut self.around {
                    around.asks = on;
                }
                return vec![Do::Work(UpdateWork::LookAround)];
            }
            _ => {}
        }
        Vec::new()
    }

    /// The administrator program is not there.
    pub(crate) fn gone(&mut self, why: Gone) {
        self.closing = false;
        match (&self.news, why) {
            // it can be pressed again
            (News::Bringing(version, _), Gone::Refused) => {
                self.news = News::There(version.clone());
            }
            (News::Bringing(..), _) => self.news = News::Failed(why.why().into()),
            // nobody would put it in when the window closes
            (News::Waits(version), _) => self.news = News::There(version.clone()),
            _ => {}
        }
    }
}
