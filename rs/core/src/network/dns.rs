//! The servers that turn names into addresses.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::NetworkManagement::IpHelper::{
    DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1, DNS_SETTING_IPV6,
    DNS_SETTING_NAMESERVER, SetInterfaceDnsSettings,
};
use windows::core::{GUID, HSTRING, PWSTR};

use crate::system::{Error, Result, why};

const PREFIX: &str = "dns|";

/// A closed list: the window cannot say an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Dns {
    /// The ones that the router says.
    Auto,
    Cloudflare,
    Google,
    Quad9,
    /// The ones that somebody had written before OptiEleven changed them. The administrator program keeps them.
    Own,
}

impl Dns {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Cloudflare, Self::Google, Self::Quad9];

    fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cloudflare => "cloudflare",
            Self::Google => "google",
            Self::Quad9 => "quad9",
            Self::Own => "own",
        }
    }

    pub fn id(self) -> String {
        format!("{PREFIX}{}", self.name())
    }

    pub fn of(id: &str) -> Option<Self> {
        let name = id.strip_prefix(PREFIX)?;
        Self::ALL.into_iter().chain([Self::Own]).find(|dns| dns.name() == name)
    }

    /// As the history has it.
    pub fn text(self) -> &'static str {
        match self {
            Self::Auto => "DNS automáticos",
            Self::Cloudflare => "DNS de Cloudflare",
            Self::Google => "DNS de Google",
            Self::Quad9 => "DNS de Quad9",
            Self::Own => "Los DNS que tenías",
        }
    }

    /// In the order in which they are asked.
    pub fn servers(self) -> Vec<IpAddr> {
        let all: &[&str] = match self {
            Self::Auto | Self::Own => &[],
            Self::Cloudflare => {
                &["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111", "2606:4700:4700::1001"]
            }
            Self::Google => &["8.8.8.8", "8.8.4.4", "2001:4860:4860::8888", "2001:4860:4860::8844"],
            Self::Quad9 => &["9.9.9.9", "149.112.112.112", "2620:fe::fe", "2620:fe::9"],
        };
        all.iter().map(|one| one.parse().expect("a constant")).collect()
    }

    /// Whose they are, if all are of the same one.
    pub fn known(servers: &[IpAddr]) -> Option<Self> {
        if servers.is_empty() {
            return Some(Self::Auto);
        }
        Self::ALL.into_iter().find(|dns| {
            let own = dns.servers();
            servers.iter().all(|server| own.contains(server))
        })
    }
}

/// A question for the address of a name, as it goes through the network.
pub fn question(number: u16, name: &str) -> Vec<u8> {
    let mut text = number.to_be_bytes().to_vec();
    // one question, and that the server asks others if it does not know
    text.extend([1, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
    for part in name.split('.') {
        text.push(part.len() as u8);
        text.extend(part.as_bytes());
    }
    text.extend([0, 0, 1, 0, 1]);
    text
}

/// How long that server takes to answer, in milliseconds.
pub fn answer_time(server: SocketAddr, name: &str) -> Option<f64> {
    const WAIT: Duration = Duration::from_secs(1);
    let any = if server.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let socket = UdpSocket::bind(any).ok()?;
    socket.connect(server).ok()?;
    let start = Instant::now();
    let number = std::process::id() as u16 ^ socket.local_addr().ok()?.port();
    socket.send(&question(number, name)).ok()?;
    let mut answer = [0; 512];
    loop {
        let left = WAIT.checked_sub(start.elapsed()).filter(|left| !left.is_zero())?;
        socket.set_read_timeout(Some(left)).ok()?;
        let length = socket.recv(&mut answer).ok()?;
        // the same number, and it is an answer
        if length > 2 && answer[..2] == number.to_be_bytes() && answer[2] & 0x80 != 0 {
            return Some(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

/// As an administrator. Without servers, the router says which. Windows 11 uses them at once.
pub fn set(guid: &str, servers: &[IpAddr]) -> Result<()> {
    let number = u128::from_str_radix(&guid.replace(['{', '}', '-'], ""), 16);
    let adapter = GUID::from_u128(number.map_err(|_| Error::new("Ese adaptador no existe."))?);
    for six in [false, true] {
        let all: Vec<String> = servers
            .iter()
            .filter(|server| server.is_ipv6() == six)
            .map(ToString::to_string)
            .collect();
        let text = HSTRING::from(all.join(","));
        let settings = DNS_INTERFACE_SETTINGS {
            Version: DNS_INTERFACE_SETTINGS_VERSION1,
            Flags: (DNS_SETTING_NAMESERVER | if six { DNS_SETTING_IPV6 } else { 0 }).into(),
            NameServer: PWSTR(text.as_ptr().cast_mut()),
            ..Default::default()
        };
        // SAFETY: the structure says its version, and Windows only reads the text, which lives through the call.
        let set = unsafe { SetInterfaceDnsSettings(adapter, &settings) }.ok();
        // it can be without the sixth version
        if let (Err(e), false) = (set, six) {
            return Err(Error { message: why(&e), code: Some(e.code().0) });
        }
    }
    let _ = forget_names();
    Ok(())
}

/// The ones that somebody had written, by the name of each adapter.
pub type Kept = BTreeMap<String, Vec<IpAddr>>;

pub fn kept(file: &Path) -> Kept {
    let text = std::fs::read(file).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

pub fn keep(file: &Path, all: &Kept) -> std::io::Result<()> {
    // whole or nothing: a power cut must not leave half a file
    let new = file.with_extension("new");
    std::fs::write(&new, serde_json::to_vec(all)?)?;
    std::fs::rename(new, file)
}

/// Empties the cache of names of Windows.
pub fn forget_names() -> Result<()> {
    #[link(name = "dnsapi", kind = "raw-dylib")]
    unsafe extern "system" {
        fn DnsFlushResolverCache() -> i32;
    }
    // SAFETY: no arguments. It is what `ipconfig /flushdns` calls.
    if unsafe { DnsFlushResolverCache() } == 0 {
        return Err(Error::new("Windows no pudo vaciar la caché de DNS."));
    }
    Ok(())
}
