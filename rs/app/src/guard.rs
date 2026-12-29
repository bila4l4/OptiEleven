//! The threads that look at a file. Each file has its own, so that a slow one does not hold the next.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::spawn;

use optieleven_core::files::answer::Defender;
use optieleven_core::files::read::{ReadError, Seen};
use optieleven_core::files::virustotal::{Known, Trouble};

use crate::files::{Asked, FileMessage, FileOrder, Part, Signed};
use crate::key::Key;
use crate::state::Message;
use crate::worker::Say;

/// What Windows and the network do, or a made-up one.
pub trait Tools: Send + Sync + 'static {
    /// The window of Windows to choose a file.
    fn choose(&self) -> Option<PathBuf>;
    /// What a shortcut of this PC opens. `None`: it is not one that can be followed.
    fn target(&self, path: &Path) -> Option<PathBuf>;
    fn read(&self, path: &Path, stop: &dyn Fn() -> bool) -> Result<Seen, ReadError>;
    fn signed(&self, path: &Path) -> Signed;
    fn scan(&self, path: &Path, stop: &dyn Fn() -> bool) -> Defender;
    /// The only thing that goes out, and only with a key.
    fn ask(&self, sha256: &str, key: &Key) -> Result<Option<Known>, Trouble>;
    fn show(&self, path: &Path);
    fn browse(&self, url: &str);
    fn load_key(&self) -> Option<Key>;
    /// `None` takes it away.
    fn save_key(&self, key: Option<&Key>) -> std::io::Result<()>;
}

/// One of the parts of a check: with what, which file, whether to stop, and whom to tell.
type Work<T> = fn(&T, &Path, &dyn Fn() -> bool, &dyn Fn(Part));

/// It ends when the window drops the sender.
pub fn start<T: Tools>(open: impl FnOnce() -> T + Send + 'static, say: Say) -> Sender<FileOrder> {
    let (orders, received) = channel();
    spawn(move || {
        let tools = Arc::new(open());
        let last = Arc::new(AtomicU64::new(0));
        let tell = |message| say(Message::Files(message));
        for order in received {
            match order {
                FileOrder::LookForKey => tell(FileMessage::KeyIs(Ok(tools.load_key().is_some()))),
                FileOrder::Choose => tell(FileMessage::Picked(tools.choose())),
                FileOrder::Check { number, path } => {
                    last.store(number, Ordering::Relaxed);
                    check(&tools, &last, number, path, &say);
                }
                FileOrder::Ask { number, sha256 } => {
                    let (tools, say) = (tools.clone(), say.clone());
                    spawn(move || tell_part(&say, number, Part::Asked(ask(&*tools, &sha256))));
                }
                FileOrder::SaveKey(key) => {
                    let saved = tools.save_key(Some(&key));
                    tell(FileMessage::KeyIs(saved.map(|()| true).map_err(drop)));
                }
                FileOrder::ForgetKey => {
                    let gone = tools.save_key(None);
                    tell(FileMessage::KeyIs(gone.map(|()| false).map_err(drop)));
                }
                FileOrder::Show(path) => tools.show(&path),
                FileOrder::Browse(url) => tools.browse(&url),
            }
        }
    });
    orders
}

fn tell_part(say: &Say, number: u64, part: Part) {
    say(Message::Files(FileMessage::Part { number, part }));
}

fn check<T: Tools>(tools: &Arc<T>, last: &Arc<AtomicU64>, number: u64, path: PathBuf, say: &Say) {
    let path = match tools.target(&path) {
        Some(target) => {
            tell_part(say, number, Part::Really(target.clone()));
            target
        }
        None => path,
    };
    let part = |work: Work<T>| {
        let (tools, last, say, path) = (tools.clone(), last.clone(), say.clone(), path.clone());
        spawn(move || {
            let stop = || last.load(Ordering::Relaxed) != number;
            work(&tools, &path, &stop, &|part| tell_part(&say, number, part));
        });
    };
    part(|tools, path, stop, tell| {
        let seen = tools.read(path, stop);
        let sha256 = seen.as_ref().ok().map(|seen| seen.sha256.clone());
        tell(Part::Seen(seen));
        if let Some(sha256) = sha256.filter(|_| !stop()) {
            tell(Part::Asked(ask(tools, &sha256)));
        }
    });
    part(|tools, path, _, tell| tell(Part::Signed(tools.signed(path))));
    part(|tools, path, stop, tell| tell(Part::Scanned(tools.scan(path, stop))));
}

fn ask(tools: &impl Tools, sha256: &str) -> Asked {
    let Some(key) = tools.load_key() else { return Asked::NoKey };
    match tools.ask(sha256, &key) {
        Ok(Some(known)) => Asked::Known(known),
        Ok(None) => Asked::Unknown,
        Err(trouble) => Asked::Trouble(trouble),
    }
}
