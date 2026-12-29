//! The test of lag: signals to the router and to the Internet at the same time, to know in which of the two stretches the
//! trouble is.

/// What the signals of a stretch said.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stretch {
    pub sent: usize,
    pub answers: usize,
    /// In %.
    pub lost: f64,
    /// In milliseconds.
    pub usual: Option<f64>,
    /// The bad moments: 5 of each 100 are worse. A single odd signal does not decide it.
    pub high: Option<f64>,
}

impl Stretch {
    pub fn is_bad(&self) -> bool {
        const LOST: f64 = 2.0; // one of a hundred is chance
        const JUMP: f64 = 30.0;
        let jump = self.high.unwrap_or(0.0) - self.usual.unwrap_or(0.0);
        self.answers > 0 && (self.lost >= LOST || jump >= JUMP)
    }
}

/// `None` is one that was lost.
pub fn stretch(times: &[Option<f64>]) -> Stretch {
    let mut came: Vec<f64> = times.iter().flatten().copied().collect();
    came.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let last = came.len().checked_sub(1)?;
        came.get((last as f64 * share) as usize).copied()
    };
    let lost = (times.len() - came.len()) as f64 * 100.0 / times.len().max(1) as f64;
    Stretch {
        sent: times.len(),
        answers: came.len(),
        lost: (lost * 10.0).round() / 10.0,
        usual: at(0.5),
        high: at(0.95),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Fine,
    /// The router answers, and nobody else.
    NoInternet,
    Nobody,
    /// There are cuts, and the router does not answer to signals.
    Unknown,
    /// At home it goes well.
    Outside,
    /// At home, and the PC is on the Wi-Fi.
    Wifi,
    Cable,
}

pub fn verdict(router: &Stretch, internet: &Stretch, wifi: bool) -> Verdict {
    if internet.answers == 0 {
        return if router.answers > 0 { Verdict::NoInternet } else { Verdict::Nobody };
    }
    // a router can answer late and pass everything well, so it only counts when the Internet fails too
    if !internet.is_bad() {
        Verdict::Fine
    } else if router.answers == 0 {
        Verdict::Unknown
    } else if !router.is_bad() {
        Verdict::Outside
    } else if wifi {
        Verdict::Wifi
    } else {
        Verdict::Cable
    }
}
