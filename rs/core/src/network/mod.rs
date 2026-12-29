//! How this PC goes out to the Internet. Everything here only reads, but for the change of DNS.

use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST,
    GetAdaptersAddresses, ICMP_ECHO_REPLY, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211,
    IP_ADAPTER_ADDRESSES_LH, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS,
};

use crate::real::RealSystem;
use crate::system::{System, as_text};

pub mod dns;
pub mod lag;

/// A way out, by cable or by Wi-Fi.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    /// `{…}`, as Windows calls it.
    pub guid: String,
    /// `Ethernet`.
    pub name: String,
    /// `Intel(R) Wi-Fi 6 AX201`.
    pub about: String,
    pub wifi: bool,
    /// Bits in a second.
    pub speed: u64,
    /// The router.
    pub gateway: Option<IpAddr>,
    /// The ones in use.
    pub dns: Vec<IpAddr>,
    /// The ones that somebody wrote. Without them, the router says which.
    pub own: Vec<IpAddr>,
}

/// The ones that are connected and go to a router. Not the ones that programs make, like the ones of a VPN.
pub fn adapters() -> Vec<Adapter> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut size = 32 * 1024_u32;
    let mut found = Vec::new();
    // it can grow between two calls
    for _ in 0..3 {
        // aligned for the structure
        let mut buffer = vec![0_u64; (size as usize).div_ceil(8)];
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: the buffer has the size that is said and lives while the list is read. Windows writes the list and its
        // texts inside it, and ends each list with a null.
        unsafe {
            let answer =
                GetAdaptersAddresses(AF_UNSPEC.0.into(), flags, None, Some(first), &mut size);
            if answer != 0 {
                continue;
            }
            let mut next = first;
            while let Some(one) = next.as_ref() {
                found.extend(adapter(one));
                next = one.Next;
            }
        }
        break;
    }
    found
}

/// # Safety
/// The structure and what it points to come from `GetAdaptersAddresses`.
unsafe fn adapter(one: &IP_ADAPTER_ADDRESSES_LH) -> Option<Adapter> {
    let wifi = one.IfType == IF_TYPE_IEEE80211;
    if one.OperStatus != IfOperStatusUp || !(wifi || one.IfType == IF_TYPE_ETHERNET_CSMACD) {
        return None;
    }
    // SAFETY: said above.
    unsafe {
        let (mut gateways, mut dns) = (Vec::new(), Vec::new());
        let mut next = one.FirstGatewayAddress;
        while let Some(gateway) = next.as_ref() {
            gateways.extend(address(&gateway.Address));
            next = gateway.Next;
        }
        let mut next = one.FirstDnsServerAddress;
        while let Some(server) = next.as_ref() {
            dns.extend(address(&server.Address));
            next = server.Next;
        }
        gateways.sort_by_key(IpAddr::is_ipv6);
        let guid = one.AdapterName.to_string().ok()?;
        Some(Adapter {
            name: one.FriendlyName.to_string().ok()?,
            about: one.Description.to_string().unwrap_or_default(),
            wifi,
            speed: one.TransmitLinkSpeed,
            gateway: Some(gateways.into_iter().next()?),
            dns,
            own: written(&guid),
            guid,
        })
    }
}

/// # Safety
/// The address comes from Windows, and is as long as its family says.
unsafe fn address(place: &SOCKET_ADDRESS) -> Option<IpAddr> {
    // SAFETY: said above.
    unsafe {
        match place.lpSockaddr.as_ref()?.sa_family {
            AF_INET => {
                let four = &*place.lpSockaddr.cast::<SOCKADDR_IN>();
                Some(Ipv4Addr::from(four.sin_addr.S_un.S_addr.to_ne_bytes()).into())
            }
            AF_INET6 => {
                let six = &*place.lpSockaddr.cast::<SOCKADDR_IN6>();
                Some(Ipv6Addr::from(six.sin6_addr.u.Byte).into())
            }
            _ => None,
        }
    }
}

/// The servers of names that somebody wrote for that adapter.
fn written(guid: &str) -> Vec<IpAddr> {
    let sys = RealSystem::new(Box::new(|_, _| {}));
    let mut all = Vec::new();
    for family in ["Tcpip", "Tcpip6"] {
        let key = format!(
            r"HKLM:\SYSTEM\CurrentControlSet\Services\{family}\Parameters\Interfaces\{guid}"
        );
        let state = sys.reg(&key, "NameServer").ok();
        let text = state.and_then(|state| as_text(&state.value)).unwrap_or_default();
        all.extend(text.split([',', ' ']).filter_map(|one| one.parse::<IpAddr>().ok()));
    }
    all
}

/// How long a signal takes to go and come back, in milliseconds. `None`: no answer in a second.
pub fn ping(to: Ipv4Addr) -> Option<f64> {
    const WAIT_MS: u32 = 1_000;
    const DATA: [u8; 32] = *b"abcdefghijklmnopqrstuvwabcdefghi";
    // room for the answer, its data and 8 bytes more, as Windows asks
    const ROOM: usize = size_of::<ICMP_ECHO_REPLY>() + DATA.len() + 8;
    let mut room = [0_u64; ROOM.div_ceil(8)];
    // SAFETY: the data and the room live through the call, with the sizes that are said, and the handle is closed once.
    unsafe {
        let handle = IcmpCreateFile().ok()?;
        let count = IcmpSendEcho(
            handle,
            u32::from_ne_bytes(to.octets()),
            DATA.as_ptr().cast::<c_void>(),
            DATA.len() as u16,
            None,
            room.as_mut_ptr().cast(),
            size_of_val(&room) as u32,
            WAIT_MS,
        );
        let _ = IcmpCloseHandle(handle);
        let reply = &*room.as_ptr().cast::<ICMP_ECHO_REPLY>();
        (count > 0 && reply.Status == 0).then(|| f64::from(reply.RoundTripTime))
    }
}

/// Of a list in any order.
pub fn middle(times: &mut [f64]) -> Option<f64> {
    times.sort_by(f64::total_cmp);
    times.get(times.len().saturating_sub(1) / 2).copied()
}
