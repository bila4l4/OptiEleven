//! One question to the network: GET, without cookies, without following to other places, and with a limit of size and time.
//! It only goes to the addresses that `steam::is_allowed` accepts, and to VirusTotal with the fingerprint of a file.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use optieleven_core::files::links::api_url;
use optieleven_core::files::virustotal::Trouble;
use optieleven_core::games::steam::is_allowed;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::key::Key;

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

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, NetError> {
        if raw.is_null() { Err(last_error()) } else { Ok(Self(raw)) }
    }

    fn set(&self, option: u32, value: u32) -> Result<(), NetError> {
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

fn from_windows(error: windows::core::Error) -> NetError {
    const FROM_WIN32: i32 = 0x8007_0000_u32.cast_signed();
    match error.code().0.wrapping_sub(FROM_WIN32).cast_unsigned() {
        ERROR_WINHTTP_TIMEOUT => NetError::Slow,
        ERROR_WINHTTP_NAME_NOT_RESOLVED
        | ERROR_WINHTTP_CANNOT_CONNECT
        | ERROR_WINHTTP_CONNECTION_ERROR => NetError::Offline,
        _ => NetError::Strange,
    }
}

/// The whole answer of Steam, if it is not longer than `most`.
pub fn get(url: &str, most: usize) -> Result<Vec<u8>, NetError> {
    if !is_allowed(url) {
        return Err(NetError::NotAllowed);
    }
    match ask(url, most, "")? {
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
    let (status, body) = ask(&url, MOST, &format!("x-apikey: {}", key.text()))?;
    Ok((status, String::from_utf8_lossy(&body).into_owned()))
}

/// `header` is one whole line, or nothing. Every caller says first where it goes.
fn ask(url: &str, most: usize, header: &str) -> Result<(u32, Vec<u8>), NetError> {
    const EACH: i32 = 10_000;
    const ALL: Duration = Duration::from_secs(20);
    let start = Instant::now();
    let rest = url.strip_prefix("https://").ok_or(NetError::NotAllowed)?;
    let slash = rest.find('/').ok_or(NetError::NotAllowed)?;
    let (host, path) = (HSTRING::from(&rest[..slash]), HSTRING::from(&rest[slash..]));

    // SAFETY: every text lives through its call, and the handles close in the opposite order.
    let request = unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("OptiEleven"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, EACH, EACH, EACH, EACH).map_err(from_windows)?;
        let server = Handle::new(WinHttpConnect(session.0, &host, INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        request.set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER)?;
        request.set(
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
        )?;
        let header: Vec<u16> = header.encode_utf16().collect();
        let header = (!header.is_empty()).then_some(&header[..]);
        WinHttpSendRequest(request.0, header, None, 0, 0, 0).map_err(from_windows)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(from_windows)?;
        // the other two have to stay open while this one is read
        (request, server, session)
    };
    let status = status(&request.0)?;
    let mut body = Vec::new();
    let mut part = vec![0_u8; 64 * 1024];
    loop {
        let mut read = 0;
        // SAFETY: `part` has the size that is said, and both live through the call.
        unsafe {
            WinHttpReadData(request.0.0, part.as_mut_ptr().cast(), part.len() as u32, &mut read)
        }
        .map_err(from_windows)?;
        if read == 0 {
            return Ok((status, body));
        }
        body.extend_from_slice(&part[..read as usize]);
        if body.len() > most {
            return Err(NetError::Strange);
        }
        if start.elapsed() > ALL {
            return Err(NetError::Slow);
        }
    }
}

fn status(request: &Handle) -> Result<u32, NetError> {
    let mut status = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the number is of the size that is said, and both live through the call.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .map_err(from_windows)?;
    Ok(status)
}
