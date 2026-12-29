//! The window that installs OptiEleven, and the one that takes it out: what each one is doing.

use optieleven_core::install::Ended;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Install,
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Begins, or tries again.
    Go,
    /// Without an administrator, in a folder of the person.
    ForMe,
    /// The changes of Windows can be undone before.
    Open,
    Close,
}

/// What the window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Install {
        for_me: bool,
    },
    Remove,
    /// Opens OptiEleven, and this window closes.
    Open,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The person has to say yes.
    Asks,
    Working,
    Stopped(Ended),
}

#[derive(Clone, Debug)]
pub struct Setup {
    pub job: Job,
    pub step: Step,
    /// There is no copy in Program Files, so one in a folder of the person is not a second one.
    pub can_be_mine: bool,
}

impl Setup {
    /// Who opens the installer wants to install. Taking it out is asked first.
    pub fn new(job: Job, can_be_mine: bool) -> (Self, Option<Act>) {
        let (step, act) = match job {
            Job::Install => (Step::Working, Some(Act::Install { for_me: false })),
            Job::Remove => (Step::Asks, None),
        };
        (Self { job, step, can_be_mine }, act)
    }

    pub fn press(&mut self, press: Press) -> Option<Act> {
        if self.step == Step::Working {
            return None;
        }
        let act = match (press, self.job) {
            (Press::Go, Job::Install) => Act::Install { for_me: false },
            (Press::ForMe, Job::Install) if self.can_be_mine => Act::Install { for_me: true },
            (Press::Go, Job::Remove) => Act::Remove,
            (Press::Open, _) => Act::Open,
            (Press::Close, _) => Act::Close,
            _ => return None,
        };
        if matches!(act, Act::Install { .. } | Act::Remove) {
            self.step = Step::Working;
        }
        Some(act)
    }

    pub fn ended(&mut self, ended: Ended) -> Option<Act> {
        match (ended, self.job) {
            (Ended::Done, Job::Install) => Some(Act::Open),
            (Ended::Done, Job::Remove) => Some(Act::Close),
            _ => {
                self.step = Step::Stopped(ended);
                None
            }
        }
    }

    pub fn offers_mine(&self) -> bool {
        self.can_be_mine && self.job == Job::Install && self.step == Step::Stopped(Ended::Refused)
    }
}
