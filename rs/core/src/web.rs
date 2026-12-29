//! Questions to the network: without cookies, with a limit of size and time, and with the proxy of Windows. Who asks says
//! first where it goes.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::check::ai;
use crate::files::virustotal::Trouble;

/// The time of Steam and VirusTotal, and the one of an AI, which thinks before it says the first word.
pub const SHORT: Duration = Duration::from_secs(20);
pub const LONG: Duration = Duration::from_secs(180);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetError {
    NotAllowed,
    Offline,
    Slow,
    /// Too many questions in a short time.
    Busy,
    /// The network asks for a password, like the one of some companies.
    Proxy,
    Down,
    Missing,
    Strange,
}

impl NetError {
    /// In Spanish, like all the texts in the code.
    pub fn why(self) -> &'static str {
        match self {
            Self::Offline => "No hay conexión con Steam. Comprueba tu Internet y prueba otra vez.",
            Self::Slow => "Steam tarda demasiado en responder. Prueba otra vez.",
            Self::Busy => "Steam ha recibido demasiadas preguntas seguidas. Espera unos minutos.",
            Self::Proxy => {
                "Tu red pide una contraseña para salir a Internet, y OptiEleven no la usa."
            }
            Self::Down => "La tienda de Steam no funciona ahora mismo. Prueba más tarde.",
            Self::Missing => "Steam no tiene esa página.",
            Self::NotAllowed | Self::Strange => {
                "Steam ha respondido algo que OptiEleven no entiende."
            }
        }
    }
}

/// For the page of files. The rest of the answers of VirusTotal are read in `reply`.
impl From<NetError> for Trouble {
    fn from(error: NetError) -> Self {
        match error {
            NetError::Offline => Self::Offline,
            NetError::Slow => Self::Slow,
            NetError::Busy => Self::Limit,
            NetError::Proxy => Self::Proxy,
            NetError::Down => Self::Down,
            NetError::Missing | NetError::NotAllowed | NetError::Strange => Self::Strange,
        }
    }
}

impl From<NetError> for ai::Trouble {
    fn from(error: NetError) -> Self {
        match error {
            NetError::Offline => Self::Offline,
            NetError::Slow => Self::Slow,
            NetError::Busy => Self::Busy,
            NetError::Proxy => Self::Proxy,
            NetError::Down => Self::Down,
            NetError::Missing | NetError::NotAllowed | NetError::Strange => Self::Strange,
        }
    }
}

pub struct Handle(pub *mut c_void);

impl Handle {
    pub fn new(raw: *mut c_void) -> Result<Self, NetError> {
        if raw.is_null() { Err(last_error()) } else { Ok(Self(raw)) }
    }

    pub fn set(&self, option: u32, value: u32) -> Result<(), NetError> {
        // SAFETY: the handle is open.
        unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }
            .map_err(from_windows)
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by this type and closed only here.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last_error() -> NetError {
    from_windows(windows::core::Error::from_thread())
}

pub fn from_windows(error: windows::core::Error) -> NetError {
    const FROM_WIN32: i32 = 0x8007_0000_u32.cast_signed();
    match error.code().0.wrapping_sub(FROM_WIN32).cast_unsigned() {
        ERROR_WINHTTP_TIMEOUT => NetError::Slow,
        ERROR_WINHTTP_NAME_NOT_RESOLVED
        | ERROR_WINHTTP_CANNOT_CONNECT
        | ERROR_WINHTTP_CONNECTION_ERROR => NetError::Offline,
        _ => NetError::Strange,
    }
}

pub struct Question<'a> {
    /// Whole lines, or nothing.
    pub headers: String,
    /// With one it is a POST.
    pub body: Option<&'a [u8]>,
    /// The longest answer that is read.
    pub most: usize,
    pub all: Duration,
    /// To other places too, if they are as safe as this one.
    pub follow: bool,
}

impl Default for Question<'_> {
    fn default() -> Self {
        Self { headers: String::new(), body: None, most: 0, all: SHORT, follow: false }
    }
}

/// Every caller says first where it goes.
pub fn ask(url: &str, question: &Question) -> Result<(u32, Vec<u8>), NetError> {
    let mut body = Vec::new();
    let status = read(url, question, &mut |_, part| {
        body.extend_from_slice(part);
        true
    })?;
    Ok((status, body))
}

/// Where that address sends to, without going there.
pub fn redirect(url: &str) -> Result<String, NetError> {
    let open = open(url, &Question { most: 0, ..Question::default() })?;
    let mut text = [0_u16; 2048];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: the text has the size that is said, and both live through the call.
    unsafe {
        WinHttpQueryHeaders(
            open.request.0,
            WINHTTP_QUERY_LOCATION,
            PCWSTR::null(),
            Some(text.as_mut_ptr().cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .map_err(|_| NetError::Strange)?;
    Ok(String::from_utf16_lossy(&text[..size as usize / 2]))
}

/// Each piece goes to `got`, with how many bytes there are in all if the other side says it. `got` says whether to go on.
pub fn read(
    url: &str,
    question: &Question,
    got: &mut dyn FnMut(Option<u64>, &[u8]) -> bool,
) -> Result<u32, NetError> {
    let start = Instant::now();
    let open = open(url, question)?;
    let status = status(&open.request)?;
    let long = number(&open.request, WINHTTP_QUERY_CONTENT_LENGTH).ok().map(u64::from);
    let (mut part, mut all) = (vec![0_u8; 64 * 1024], 0);
    loop {
        let mut read = 0;
        // SAFETY: `part` has the size that is said, and both live through the call.
        unsafe {
            let size = part.len() as u32;
            WinHttpReadData(open.request.0, part.as_mut_ptr().cast(), size, &mut read)
        }
        .map_err(from_windows)?;
        if read == 0 {
            return Ok(status);
        }
        all += read as usize;
        if all > question.most || !got(long, &part[..read as usize]) {
            return Err(NetError::Strange);
        }
        if start.elapsed() > question.all {
            return Err(NetError::Slow);
        }
    }
}

/// It closes in this order.
struct Open {
    request: Handle,
    _server: Handle,
    _session: Handle,
}

fn open(url: &str, question: &Question) -> Result<Open, NetError> {
    const EACH: i32 = 10_000;
    let first_word = if question.body.is_some() { question.all.as_millis() as i32 } else { EACH };
    let rest = url.strip_prefix("https://").ok_or(NetError::NotAllowed)?;
    let slash = rest.find('/').ok_or(NetError::NotAllowed)?;
    let (host, path) = (HSTRING::from(&rest[..slash]), HSTRING::from(&rest[slash..]));

    // SAFETY: every text lives through its call, and the handles close in the opposite order.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("OptiEleven"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, EACH, EACH, EACH, first_word).map_err(from_windows)?;
        let server = Handle::new(WinHttpConnect(session.0, &host, INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            if question.body.is_some() { w!("POST") } else { w!("GET") },
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = if question.follow {
            WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP
        } else {
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER
        };
        request.set(WINHTTP_OPTION_REDIRECT_POLICY, policy)?;
        request.set(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
        )?;
        let headers: Vec<u16> = question.headers.encode_utf16().collect();
        let headers = (!headers.is_empty()).then_some(&headers[..]);
        let body = question.body.unwrap_or_default();
        let long = body.len() as u32;
        let start = question.body.map(|body| body.as_ptr().cast());
        WinHttpSendRequest(request.0, headers, start, long, long, 0).map_err(from_windows)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(from_windows)?;
        // the other two have to stay open while this one is read
        Ok(Open { request, _server: server, _session: session })
    }
}

pub fn answered(request: &Handle) -> Result<(), NetError> {
    match status(request)? {
        200 => Ok(()),
        407 => Err(NetError::Proxy),
        429 => Err(NetError::Busy),
        500.. => Err(NetError::Down),
        _ => Err(NetError::Strange),
    }
}

fn status(request: &Handle) -> Result<u32, NetError> {
    number(request, WINHTTP_QUERY_STATUS_CODE)
}

fn number(request: &Handle, what: u32) -> Result<u32, NetError> {
    let mut number = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the number is of the size that is said, and both live through the call.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            what | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut number).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .map_err(from_windows)?;
    Ok(number)
}
