//! The images of each second while the person plays, with the same PresentMon as the measure. It only listens to Windows: it
//! touches no game.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::record::{could_not, hold, run, until};
use crate::system::Result;

/// What the order of the window is called in the answers.
pub const LIVE: &str = "fps|live";
/// Not the one of the measure: one does not end the other.
const NAME: &str = "OptiEleven Live";
/// How many programs are told.
const MOST: usize = 8;

/// The images of a program in the last second.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rate {
    pub process: u32,
    pub fps: f64,
}

/// The lines of PresentMon as they come.
#[derive(Default)]
pub struct Flow {
    /// Where the process, the chain of images and the time are, and how many columns there are.
    columns: Option<([usize; 3], usize)>,
    chains: BTreeMap<(u32, String), Chain>,
}

#[derive(Default)]
struct Chain {
    /// The milliseconds of the images of the last second.
    times: VecDeque<f64>,
    is_new: bool,
}

impl Flow {
    pub fn take(&mut self, line: &str) {
        let parts: Vec<&str> = line.trim_end().trim_start_matches('\u{feff}').split(',').collect();
        let Some(([process, chain, time], count)) = self.columns else {
            let find = |name: &str| parts.iter().position(|part| part.eq_ignore_ascii_case(name));
            let all = [find("ProcessID"), find("SwapChainAddress"), find("msBetweenPresents")];
            if let [Some(process), Some(chain), Some(time)] = all {
                self.columns = Some(([process, chain, time], parts.len()));
            }
            return;
        };
        let is_of_windows =
            ["dwm.exe", "explorer.exe"].iter().any(|name| parts[0].eq_ignore_ascii_case(name));
        if parts.len() != count || is_of_windows {
            return;
        }
        let (Ok(id), Ok(time)) = (parts[process].parse::<u32>(), parts[time].parse::<f64>()) else {
            return;
        };
        if !time.is_finite() || time <= 0.0 {
            return;
        }
        let chain = self.chains.entry((id, parts[chain].into())).or_default();
        chain.is_new = true;
        chain.times.push_back(time);
        let mut all: f64 = chain.times.iter().sum();
        while chain.times.len() > 1 && all > 1000.0 {
            all -= chain.times.pop_front().unwrap_or(0.0);
        }
    }

    /// The ones that drew since the last time, the fastest first.
    pub fn now(&mut self) -> Vec<Rate> {
        self.chains.retain(|_, chain| std::mem::take(&mut chain.is_new));
        let mut all = BTreeMap::<u32, f64>::new();
        for ((process, _), chain) in &self.chains {
            let fps = 1000.0 * chain.times.len() as f64 / chain.times.iter().sum::<f64>();
            let best = all.entry(*process).or_default();
            *best = best.max(fps);
        }
        let mut all: Vec<_> = all.into_iter().map(|(process, fps)| Rate { process, fps }).collect();
        all.sort_by(|a, b| b.fps.total_cmp(&a.fps));
        all.truncate(MOST);
        all
    }
}

/// Until it is stopped. `say`: each second, also when nothing draws.
pub fn live(program: &Path, stop: &AtomicBool, say: &mut dyn FnMut(Vec<Rate>)) -> Result<()> {
    let _held = hold(program)?;
    let arguments = [
        "--output_stdout",
        "--v1_metrics",
        "--no_track_input",
        "--no_console_stats",
        "--session_name",
        NAME,
        "--stop_existing_session",
    ];
    let mut child = run(program, &arguments, Stdio::piped()).map_err(|_| could_not())?;
    let flow = Arc::new(Mutex::new(Flow::default()));
    if let Some(out) = child.stdout.take() {
        let flow = flow.clone();
        // it ends with the program
        std::thread::spawn(move || {
            let (mut out, mut line) = (BufReader::new(out), Vec::new());
            // the name of a program can have letters that are not UTF-8
            while out.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
                let text = String::from_utf8_lossy(&line);
                flow.lock().unwrap_or_else(PoisonError::into_inner).take(text.trim_end());
                line.clear();
            }
        });
    }
    let mut said = Instant::now();
    let ended = loop {
        if stop.load(Relaxed) {
            break false;
        }
        if !matches!(child.try_wait(), Ok(None)) {
            break true;
        }
        if said.elapsed() >= Duration::from_secs(1) {
            said = Instant::now();
            let now = flow.lock().unwrap_or_else(PoisonError::into_inner).now();
            say(now);
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if ended {
        return Err(could_not());
    }
    // killed, it would leave its session open in Windows: it is asked to close it
    let close = ["--session_name", NAME, "--terminate_existing_session"];
    if let Ok(mut other) = run(program, &close, Stdio::null()) {
        until(&mut other, Duration::from_secs(10));
    }
    until(&mut child, Duration::from_secs(5));
    Ok(())
}
