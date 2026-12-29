//! The speed test, with speed.cloudflare.com as the engine: the same questions that its page makes.

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use optieleven_core::network::{middle, ping};

use crate::net::{NetError, Pipe};

const HOST: &str = "speed.cloudflare.com";
/// While the connections fill up, the numbers do not count.
const WARM: f64 = 1.5;
const TICK: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Start,
    Ping,
    Down,
    Up,
}

/// What is known until now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Speed {
    pub phase: Phase,
    /// From 0 to 1.
    pub done: f64,
    /// Megabits in a second.
    pub down: Option<f64>,
    pub up: Option<f64>,
    /// Milliseconds.
    pub ping: Option<f64>,
    /// How different one answer is from the next.
    pub jitter: Option<f64>,
    /// The time of an answer while the connection is full: the worst of the two ways.
    pub busy: Option<f64>,
}

impl Speed {
    /// How much slower the answers are when the connection is full.
    pub fn more(&self) -> Option<f64> {
        Some((self.busy? - self.ping?).max(0.0))
    }
}

/// `Ok(None)`: the person stopped it.
pub fn test(stop: &AtomicBool, say: &dyn Fn(Speed)) -> Result<Option<Speed>, NetError> {
    let mut speed = Speed::default();
    say(speed.clone());
    // before anything else: is there somebody there?
    let mut pipe = Pipe::to(HOST)?;
    pipe.read("/__down?bytes=0", stop, &mut |_| {})?;
    let server = address();

    speed.phase = Phase::Ping;
    let mut times = Vec::new();
    for i in 0..12 {
        if stop.load(Relaxed) {
            return Ok(None);
        }
        times.extend(server.and_then(ping));
        speed.done = f64::from(i + 1) / 12.0 * 0.1;
        speed.ping = middle(&mut times.clone());
        say(speed.clone());
        std::thread::sleep(Duration::from_millis(60));
    }
    let answers = times.len() >= 4;
    if !answers {
        // the network does not let signals through: the time of an empty page
        times.clear();
        for _ in 0..8 {
            let start = Instant::now();
            pipe.read("/__down?bytes=0", stop, &mut |_| {})?;
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    speed.jitter = jitter(&times);
    speed.ping = middle(&mut times);
    let server = server.filter(|_| answers);

    let mut busy = Vec::new();
    for (phase, connections, seconds, from, to) in
        [(Phase::Down, 6, 10.0, 0.1, 0.56), (Phase::Up, 4, 9.0, 0.56, 1.0)]
    {
        speed.phase = phase;
        let mut told = |megabits: f64, part: f64| {
            speed.done = from + (to - from) * part;
            put(&mut speed, phase, megabits);
            say(speed.clone());
        };
        let Some((megabits, mut slow)) =
            fill(phase, connections, seconds, server, stop, &mut told)?
        else {
            return Ok(None);
        };
        put(&mut speed, phase, megabits);
        // with a few answers there is nothing to say
        busy.extend(middle(&mut slow).filter(|_| slow.len() >= 5));
    }
    speed.done = 1.0;
    speed.busy = busy.into_iter().reduce(f64::max);
    Ok(Some(speed))
}

fn put(speed: &mut Speed, phase: Phase, megabits: f64) {
    match phase {
        Phase::Down => speed.down = Some(megabits),
        Phase::Up => speed.up = Some(megabits),
        Phase::Start | Phase::Ping => {}
    }
}

/// The middle of the steps between one answer and the next.
pub fn jitter(times: &[f64]) -> Option<f64> {
    let steps: Vec<f64> = times.windows(2).map(|two| (two[1] - two[0]).abs()).collect();
    (!steps.is_empty()).then(|| steps.iter().sum::<f64>() / steps.len() as f64)
}

fn address() -> Option<Ipv4Addr> {
    let all = (HOST, 443).to_socket_addrs().ok()?;
    all.filter_map(|one| if let IpAddr::V4(ip) = one.ip() { Some(ip) } else { None }).next()
}

/// Several connections at the same time, as full as they can. Says the speed of each moment. Returns the one of the whole,
/// without the start, and the times of the answers meanwhile.
fn fill(
    phase: Phase,
    connections: usize,
    seconds: f64,
    server: Option<Ipv4Addr>,
    stop: &AtomicBool,
    told: &mut dyn FnMut(f64, f64),
) -> Result<Option<(f64, Vec<f64>)>, NetError> {
    let bytes = AtomicU64::new(0);
    let end = AtomicBool::new(false);
    let failed = AtomicU64::new(0);
    let work = || {
        let mut pipe = None;
        let mut errors = 0;
        while !end.load(Relaxed) && errors < 3 {
            let mut count = |n: usize| {
                bytes.fetch_add(n as u64, Relaxed);
            };
            let went = match &mut pipe {
                None => Pipe::to(HOST).map(|new| pipe = Some(new)),
                Some(pipe) if phase == Phase::Up => pipe.write("/__up", 8 << 20, &end, &mut count),
                Some(pipe) => pipe.read("/__down?bytes=50000000", &end, &mut count),
            };
            if went.is_err() {
                errors += 1;
                std::thread::sleep(TICK);
            }
        }
        if errors == 3 {
            failed.fetch_add(1, Relaxed);
        }
    };
    let result = std::thread::scope(|scope| {
        for _ in 0..connections {
            scope.spawn(work);
        }
        let mut slow = Vec::new();
        let start = Instant::now();
        let mut warm: Option<(f64, u64)> = None;
        let mut last = (0.0, 0);
        let mut live = 0.0;
        loop {
            let begin = Instant::now();
            let answer = server.and_then(ping);
            std::thread::sleep(TICK.saturating_sub(begin.elapsed()));
            let (time, all) = (start.elapsed().as_secs_f64(), bytes.load(Relaxed));
            let now = megabits(all - last.1, time - last.0);
            live = if live == 0.0 { now } else { live * 0.7 + now * 0.3 };
            last = (time, all);
            if time > WARM {
                slow.extend(answer);
                warm.get_or_insert((time, all));
            }
            if stop.load(Relaxed) || time >= seconds || failed.load(Relaxed) == connections as u64 {
                break;
            }
            told(live, time / seconds);
        }
        end.store(true, Relaxed);
        let (time, all) = last;
        let (from, before) = warm.unwrap_or_default();
        (megabits(all - before, time - from), slow)
    });
    if stop.load(Relaxed) {
        return Ok(None);
    }
    if failed.load(Relaxed) == connections as u64 {
        return Err(NetError::Offline);
    }
    Ok(Some(result))
}

pub fn megabits(bytes: u64, seconds: f64) -> f64 {
    bytes as f64 * 8.0 / 1e6 / seconds.max(0.01)
}
