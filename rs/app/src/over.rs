//! `OptiEleven.exe --meter`: the meter over the games. A process without WinUI, that the icon opens and that leaves when the
//! preferences do not want it any more.

use std::io::BufReader;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use optieleven_bar::meter::{Corner, Meter, Reading};
use optieleven_core::folders::Folders;
use optieleven_core::fps::live::Rate;
use optieleven_core::icon::{self, Wants};
use optieleven_core::link::{Event, Request, receive, send};
use optieleven_core::live::front;
use optieleven_core::meter::Meter as Source;
use optieleven_core::ours::{self, Lock};
use optieleven_core::pipe::Writer;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, SetTimer, WM_TIMER,
};

use crate::edition::STORE;
use crate::this_pc::launch;

/// What the administrator program tells, and when.
type Rates = Arc<Mutex<Option<(Instant, Vec<Rate>)>>>;

/// The images of each second. When it is dropped, nobody measures any more.
struct Live {
    rates: Rates,
    to: Arc<Mutex<Option<Writer>>>,
    /// Nobody tells anything any more: it could not start, or it ended.
    over: Arc<AtomicBool>,
    since: Instant,
}

/// It says so also when the thread leaves in the middle.
struct Over(Arc<AtomicBool>);

impl Drop for Over {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

impl Live {
    fn start() -> Self {
        let live = Self {
            rates: Rates::default(),
            to: Arc::default(),
            over: Arc::default(),
            since: Instant::now(),
        };
        let over = Over(live.over.clone());
        let (rates, to) = (live.rates.clone(), Arc::downgrade(&live.to));
        // the task of Windows takes a moment to open it, and the meter does not wait for that
        std::thread::spawn(move || {
            let _over = over;
            let Ok(connection) = launch(&Request::Live) else { return };
            let (from, mut own) = connection.split();
            {
                // turned off meanwhile
                let Some(to) = to.upgrade() else { return };
                if send(&mut own, &Request::Live).is_err() {
                    return;
                }
                *to.lock().unwrap_or_else(PoisonError::into_inner) = Some(own);
            }
            // turned off while it was kept: then nobody asked it to stop, and closing this does
            if to.strong_count() == 0 {
                return;
            }
            let mut from = BufReader::new(from);
            while let Ok(Some(event)) = receive(&mut from) {
                match event {
                    Event::Rates { all } => {
                        let now = Some((Instant::now(), all));
                        *rates.lock().unwrap_or_else(PoisonError::into_inner) = now;
                    }
                    Event::Done { .. } | Event::CannotStart { .. } => break,
                    _ => {}
                }
            }
            *rates.lock().unwrap_or_else(PoisonError::into_inner) = None;
            // with nobody at this side, the administrator program leaves
            if let Some(to) = to.upgrade() {
                to.lock().unwrap_or_else(PoisonError::into_inner).take();
            }
        });
        live
    }

    /// Time to try again. It never asks the person anything: it is the task of Windows or nothing.
    fn is_to_repeat(&self) -> bool {
        const AGAIN: Duration = Duration::from_secs(60);
        self.over.load(Relaxed) && self.since.elapsed() >= AGAIN
    }

    /// Of the program in front. `None`: nobody measures.
    fn of_front(&self) -> Option<Option<f64>> {
        const OLD: Duration = Duration::from_secs(4);
        let rates = self.rates.lock().unwrap_or_else(PoisonError::into_inner);
        let (when, all) = rates.as_ref()?;
        let front = front();
        let one = all.iter().find(|one| Some(one.process) == front);
        (when.elapsed() < OLD).then(|| one.map(|one| one.fps))
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        if let Some(to) = self.to.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            let _ = send(to, &Request::Stop);
        }
    }
}

fn corner(corner: icon::Corner) -> Corner {
    match corner {
        icon::Corner::TopLeft => Corner::TopLeft,
        icon::Corner::TopRight => Corner::TopRight,
        icon::Corner::BottomLeft => Corner::BottomLeft,
        icon::Corner::BottomRight => Corner::BottomRight,
    }
}

/// The preferences, read again only when their file changes.
struct Kept {
    folder: Option<PathBuf>,
    when: Option<SystemTime>,
    wants: Wants,
}

impl Kept {
    fn read(&mut self) {
        let Some(folder) = &self.folder else { return };
        let when =
            std::fs::metadata(folder.join("settings.json")).and_then(|it| it.modified()).ok();
        if when != self.when {
            self.when = when;
            self.wants = Wants::load(folder);
        }
    }
}

/// Until it is closed, or the preferences do not want it.
pub fn run(demo: bool) -> windows::core::Result<()> {
    const DEMO: u32 = 60;
    let _only = if demo {
        None
    } else {
        let Some(only) = Lock::take(ours::METER) else { return Ok(()) };
        Some(only)
    };
    let mut kept = Kept {
        folder: if demo { None } else { Folders::of_this_pc().ok().map(|folders| folders.user) },
        when: None,
        wants: Wants { meter: demo, ..Wants::default() },
    };
    kept.read();
    if !kept.wants.meter {
        return Ok(());
    }
    let title = if demo { "OptiEleven Meter Demo" } else { ours::METER };
    let mut meter = Meter::open(title, corner(kept.wants.meter_corner))?;
    let mut source = Source::new();
    let mut live = None::<Live>;
    let mut seconds = 0_u32;
    // SAFETY: the messages are of this thread.
    unsafe {
        SetTimer(None, 0, 1000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if message.message != WM_TIMER || !message.hwnd.is_invalid() {
                DispatchMessageW(&message);
                continue;
            }
            seconds += 1;
            kept.read();
            // nothing of the demo can turn it off, and the clicks go through it
            if !kept.wants.meter || demo && seconds > DEMO {
                break;
            }
            meter.go(corner(kept.wants.meter_corner));
            // the demo never opens the administrator program, and the edition of the Store has none
            match (kept.wants.meter_fps && !demo && !STORE, &live) {
                (true, None) => live = Some(Live::start()),
                (false, Some(_)) => live = None,
                (true, Some(one)) if one.is_to_repeat() => live = Some(Live::start()),
                _ => {}
            }
            let now = if demo { made_up(seconds) } else { read(&mut source, live.as_ref()) };
            // the next one will be right
            let _ = meter.tell(&now);
        }
    }
    Ok(())
}

fn read(source: &mut Source, live: Option<&Live>) -> Reading {
    let pulse = source.read();
    let memory = pulse.memory;
    let used = memory.total.saturating_sub(memory.free);
    Reading {
        fps: live.and_then(Live::of_front),
        graphics: pulse.card.as_ref().and_then(|card| card.busy),
        heat: pulse.card.and_then(|card| card.heat),
        processor: pulse.processor,
        memory: (memory.total > 0).then_some(100.0 * used as f64 / memory.total as f64),
    }
}

/// A game that goes well, with a slow moment from time to time.
fn made_up(second: u32) -> Reading {
    let wave = f64::from(second) / 3.0;
    let slow = if second % 17 < 2 { 46.0 } else { 0.0 };
    Reading {
        fps: Some(Some(138.0 + 9.0 * wave.sin() + 5.0 * (wave * 2.7).cos() - slow)),
        graphics: Some(91.0 + 6.0 * (wave * 0.8).sin()),
        heat: Some(67),
        processor: Some(38.0 + 9.0 * (wave * 1.3).cos()),
        memory: Some(61.0),
    }
}
