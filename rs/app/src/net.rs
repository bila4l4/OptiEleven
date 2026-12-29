//! One question to the network: without cookies, without following to other places, and with a limit of size and time. It
//! only goes to the addresses that `steam` and `covers` accept, to VirusTotal with the fingerprint of a file, to the AI
//! with the text that the person has seen, and to Cloudflare for the speed test, when the person starts it.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use optieleven_core::check::ai::{self, Left, Model, claude_reply, our_reply};
use optieleven_core::files::links::api_url;
use optieleven_core::games::{covers, steam};
pub use optieleven_core::web::NetError;
use optieleven_core::web::{Handle, LONG, Question, answered, ask, from_windows};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::key::{Key, Whose};

/// Ours, for who has no key of their own. `None` takes the free AI out of the app.
pub const SERVER: Option<&str> = Some("https://api.optieleven.app/check");

/// The whole answer of Steam, or of the list of covers, if it is not longer than `most`.
pub fn get(url: &str, most: usize) -> Result<Vec<u8>, NetError> {
    if !steam::is_allowed(url) && !covers::is_allowed(url) {
        return Err(NetError::NotAllowed);
    }
    match ask(url, &Question { most, ..Question::default() })? {
        (200, body) => Ok(body),
        (404 | 410, _) => Err(NetError::Missing),
        (407, _) => Err(NetError::Proxy),
        (429, _) => Err(NetError::Busy),
        (500.., _) => Err(NetError::Down),
        _ => Err(NetError::Strange),
    }
}

/// What VirusTotal says of a file: the number and the text of its answer. The key goes nowhere else.
pub fn virustotal(sha256: &str, key: &Key) -> Result<(u32, String), NetError> {
    // with the names that each antivirus gives to a threat
    const MOST: usize = 4 << 20;
    let url = api_url(sha256).ok_or(NetError::NotAllowed)?;
    let key = key.text(Whose::VirusTotal).ok_or(NetError::NotAllowed)?;
    let headers = format!("x-apikey: {key}");
    let (status, body) = ask(&url, &Question { headers, most: MOST, ..Question::default() })?;
    Ok((status, String::from_utf8_lossy(&body).into_owned()))
}

/// The text of the answer of Claude to `sent`. The account of the key pays it.
pub fn claude(key: &Key, model: Model, sent: &str) -> Result<String, ai::Trouble> {
    let key = key.text(Whose::Claude).ok_or(ai::Trouble::Key)?;
    let mut headers = format!("x-api-key: {key}\r\nanthropic-version: 2026-10-21\r\n{JSON}");
    if model == Model::Opus {
        headers += "\r\nanthropic-beta: server-side-fallback-2026-07-01";
    }
    let body = ai::claude_body(model, sent);
    let (status, text) = tell("https://api.anthropic.com/v1/messages", headers, &body)?;
    claude_reply(status, &text)
}

/// The same, to our server. `installation` is a random number: with it the server counts the questions of the week.
pub fn ours(server: &str, installation: &str, sent: &str) -> Result<(String, Left), ai::Trouble> {
    let headers = format!("X-Installation: {installation}\r\n{JSON}");
    let (status, text) = tell(server, headers, sent)?;
    our_reply(status, &text)
}

const JSON: &str = "content-type: application/json";

fn tell(url: &str, headers: String, body: &str) -> Result<(u32, String), NetError> {
    const MOST: usize = 1 << 20;
    let question =
        Question { headers, body: Some(body.as_bytes()), most: MOST, all: LONG, follow: false };
    let (status, answer) = ask(url, &question)?;
    Ok((status, String::from_utf8_lossy(&answer).into_owned()))
}

/// A connection for the speed test: it reads or writes many bytes and keeps none. Nothing of the person goes in it.
pub struct Pipe {
    server: Handle,
    // it closes after the one above
    _session: Handle,
    part: Vec<u8>,
}

impl Pipe {
    pub fn to(host: &str) -> Result<Self, NetError> {
        const EACH: i32 = 5_000;
        // SAFETY: every text lives through its call.
        unsafe {
            let session = Handle::new(WinHttpOpen(
                w!("OptiEleven"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(session.0, EACH, EACH, EACH, EACH).map_err(from_windows)?;
            let host = HSTRING::from(host);
            let server =
                Handle::new(WinHttpConnect(session.0, &host, INTERNET_DEFAULT_HTTPS_PORT, 0))?;
            // they are not zeros, which something in the middle could make smaller
            let mut seed = 0x9E37_79B9_u32;
            let part = std::iter::repeat_with(|| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            });
            Ok(Self { server, _session: session, part: part.take(64 * 1024).collect() })
        }
    }

    fn open(&self, verb: PCWSTR, path: &str) -> Result<Handle, NetError> {
        let path = HSTRING::from(path);
        // SAFETY: every text lives through its call.
        let request = unsafe {
            let (server, none) = (self.server.0, PCWSTR::null());
            let types = std::ptr::null();
            WinHttpOpenRequest(server, verb, &path, none, none, types, WINHTTP_FLAG_SECURE)
        };
        let request = Handle::new(request)?;
        request.set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER)?;
        request.set(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
        )?;
        Ok(request)
    }

    /// Until the end of the page, or until `stop`. `got` gets the bytes of each piece.
    pub fn read(
        &mut self,
        path: &str,
        stop: &AtomicBool,
        got: &mut dyn FnMut(usize),
    ) -> Result<(), NetError> {
        let request = self.open(w!("GET"), path)?;
        // SAFETY: the request is open, and has no body.
        unsafe {
            WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(from_windows)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(from_windows)?;
        }
        answered(&request)?;
        while !stop.load(Relaxed) {
            let mut read = 0;
            let part = &mut self.part;
            // SAFETY: `part` has the size that is said, and both live through the call.
            unsafe {
                WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut read)
            }
            .map_err(from_windows)?;
            if read == 0 {
                break;
            }
            got(read as usize);
        }
        Ok(())
    }

    /// Sends that many bytes of nothing.
    pub fn write(
        &mut self,
        path: &str,
        size: u32,
        stop: &AtomicBool,
        gone: &mut dyn FnMut(usize),
    ) -> Result<(), NetError> {
        let request = self.open(w!("POST"), path)?;
        let headers: Vec<u16> = "content-type: application/octet-stream".encode_utf16().collect();
        // SAFETY: the headers live through the call.
        unsafe { WinHttpSendRequest(request.0, Some(&headers), None, 0, size, 0) }
            .map_err(from_windows)?;
        let mut left = size as usize;
        while left > 0 {
            // the request closes in the middle: the other side only sees that it ended
            if stop.load(Relaxed) {
                return Ok(());
            }
            let part = &self.part[..left.min(self.part.len())];
            let mut wrote = 0;
            // SAFETY: `part` has the size that is said, and both live through the call.
            unsafe {
                let data = Some(part.as_ptr().cast());
                WinHttpWriteData(request.0, data, part.len() as u32, &mut wrote)
            }
            .map_err(from_windows)?;
            left -= wrote as usize;
            gone(wrote as usize);
        }
        // SAFETY: the request is open.
        unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }.map_err(from_windows)?;
        answered(&request)
    }
}
