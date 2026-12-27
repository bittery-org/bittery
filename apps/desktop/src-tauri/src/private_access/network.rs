//! A grant is for a live link, not for an IP range found on many unrelated Wi-Fi networks.
//! Ask the OS again before binding, before TLS, on HTTP requests and while the connection is idle.
use socket2::{Domain, Socket, Type};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Mutex,
    time::{Duration, SystemTime},
};
use tokio::net::TcpListener;

pub(super) const PORT: u16 = 48220;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Network {
    pub name: String,
    index: u32,
    pub ip: Ipv4Addr,
    prefix: u8,
    connection: String,
}

fn private(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])
}

pub(super) fn choices() -> Vec<Network> {
    let mut networks = interfaces();
    networks.retain(|n| private(n.ip) && n.index > 0 && (1..=32).contains(&n.prefix));
    networks.sort_by_key(|n| n.ip);
    networks
}

impl Network {
    pub fn id(&self) -> String {
        // A selection token only. The page need not see the system's network identifier.
        let mut token = DefaultHasher::new();
        self.hash(&mut token);
        token.finish().to_string()
    }

    fn accepts(&self, peer: IpAddr) -> bool {
        let IpAddr::V4(peer) = peer else { return false };
        // A tunnel often assigns one /32 and routes the other peers separately.
        private(peer)
            && (self.prefix == 32
                || (u32::from(peer) ^ u32::from(self.ip)).leading_zeros() >= u32::from(self.prefix))
    }

    pub fn listen(&self) -> io::Result<TcpListener> {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, None)?;
        #[cfg(target_os = "linux")]
        socket.bind_device(Some(self.name.as_bytes()))?;
        #[cfg(target_os = "macos")]
        socket.bind_device_by_index_v4(std::num::NonZeroU32::new(self.index))?;
        #[cfg(unix)]
        socket.set_reuse_address(true)?;
        socket.set_nonblocking(true)?;
        socket.bind(&SocketAddr::from((self.ip, PORT)).into())?;
        socket.listen(64)?;
        TcpListener::from_std(socket.into())
    }

    pub fn guard(self) -> impl Fn(SocketAddr) -> bool {
        let last = Mutex::new(Some(SystemTime::now()));
        move |peer| {
            last.lock().is_ok_and(|mut checked| {
                self.current(&mut checked, SystemTime::now(), &choices()) && self.accepts(peer.ip())
            })
        }
    }

    /// Missing even one check window ends this choice for good. A request cannot
    /// reactivate a grant after a network change between two timer ticks.
    fn current(
        &self,
        checked: &mut Option<SystemTime>,
        now: SystemTime,
        networks: &[Network],
    ) -> bool {
        let recent = checked.is_some_and(|then| {
            now.duration_since(then)
                .is_ok_and(|gap| gap < Duration::from_secs(5))
        });
        *checked = (recent && networks.contains(self)).then_some(now);
        checked.is_some()
    }
}

#[cfg(unix)]
fn interfaces() -> Vec<Network> {
    use std::{ffi::CStr, ptr};
    let mut result = Vec::new();
    let mut first = ptr::null_mut();
    // SAFETY: the OS owns this list until freeifaddrs. Only IPv4 records have their
    // addresses interpreted as sockaddr_in. No pointer leaves this block.
    unsafe {
        if libc::getifaddrs(&mut first) != 0 {
            return result;
        }
        let mut next = first;
        while let Some(row) = next.as_ref() {
            next = row.ifa_next;
            let up = (libc::IFF_UP | libc::IFF_RUNNING) as u32;
            if row.ifa_flags & up != up
                || row.ifa_addr.is_null()
                || row.ifa_netmask.is_null()
                || i32::from((*row.ifa_addr).sa_family) != libc::AF_INET
            {
                continue;
            }
            let name = CStr::from_ptr(row.ifa_name).to_string_lossy().into_owned();
            let index = libc::if_nametoindex(row.ifa_name);
            let ip = Ipv4Addr::from(
                (*row.ifa_addr.cast::<libc::sockaddr_in>())
                    .sin_addr
                    .s_addr
                    .to_ne_bytes(),
            );
            let mask = u32::from_be(
                (*row.ifa_netmask.cast::<libc::sockaddr_in>())
                    .sin_addr
                    .s_addr,
            );
            if mask.leading_ones() != mask.count_ones() {
                continue;
            }
            #[cfg(target_os = "linux")]
            let Some(connection) =
                std::fs::read_to_string(format!("/sys/class/net/{name}/carrier_changes"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(|n| n.to_string())
            else {
                continue;
            };
            #[cfg(target_os = "macos")]
            let Some(connection) = last_change(first, row.ifa_name) else {
                continue;
            };
            result.push(Network {
                name,
                index,
                ip,
                prefix: mask.leading_ones() as u8,
                connection,
            });
        }
        libc::freeifaddrs(first);
    }
    result
}

#[cfg(target_os = "macos")]
unsafe fn last_change(mut next: *const libc::ifaddrs, name: *const libc::c_char) -> Option<String> {
    // SAFETY: getifaddrs supplies if_data for AF_LINK. The caller still holds the list.
    unsafe {
        while let Some(row) = next.as_ref() {
            next = row.ifa_next;
            if !row.ifa_addr.is_null()
                && i32::from((*row.ifa_addr).sa_family) == libc::AF_LINK
                && libc::strcmp(row.ifa_name, name) == 0
                && !row.ifa_data.is_null()
            {
                let at = row
                    .ifa_data
                    .cast::<libc::if_data>()
                    .read_unaligned()
                    .ifi_lastchange;
                return (at.tv_sec > 0).then(|| format!("{}-{}", at.tv_sec, at.tv_usec));
            }
        }
    }
    None
}

#[cfg(windows)]
fn interfaces() -> Vec<Network> {
    use windows_sys::Win32::{
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
        Networking::WinSock::AF_INET,
    };
    let mut result = Vec::new();
    let mut table = std::ptr::null_mut();
    // SAFETY: GetUnicastIpAddressTable allocates NumEntries IPv4 rows. FreeMibTable
    // releases the table after we have copied the addresses and interface identifiers.
    unsafe {
        if GetUnicastIpAddressTable(AF_INET, &mut table) != 0 {
            return result;
        }
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        for row in rows {
            let mut link = MIB_IF_ROW2 {
                InterfaceLuid: row.InterfaceLuid,
                ..Default::default()
            };
            if GetIfEntry2(&mut link) != 0
                || link.OperStatus != IfOperStatusUp
                || row.CreationTimeStamp == 0
            {
                continue;
            }
            let Some(end) = link.Alias.iter().position(|ch| *ch == 0) else {
                continue;
            };
            let network = link.NetworkGuid;
            let connection = format!(
                "{}-{}-{}-{}-{:?}-{}",
                network.data1,
                network.data2,
                network.data3,
                row.InterfaceLuid.Value,
                network.data4,
                row.CreationTimeStamp
            );
            result.push(Network {
                name: String::from_utf16_lossy(&link.Alias[..end]),
                index: row.InterfaceIndex,
                ip: Ipv4Addr::from(row.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes()),
                prefix: row.OnLinkPrefixLength,
                connection,
            });
        }
        FreeMibTable(table.cast());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reusing_an_address_on_a_different_link_needs_a_new_choice() {
        let home = Network {
            name: "wifi".into(),
            index: 4,
            ip: Ipv4Addr::new(192, 168, 0, 20),
            prefix: 24,
            connection: "1".into(),
        };
        let cafe = Network {
            connection: "2".into(),
            ..home.clone()
        };
        assert_ne!(home.id(), cafe.id());
        let now = SystemTime::now();
        let here = std::slice::from_ref(&home);
        for changed in [
            vec![cafe],
            Vec::new(),
            vec![Network {
                ip: Ipv4Addr::new(192, 168, 0, 21),
                ..home.clone()
            }],
        ] {
            let mut last = Some(now);
            assert!(home.current(&mut last, now, here));
            assert!(!home.current(&mut last, now, &changed));
            assert!(!home.current(&mut last, now, here));
        }
        let mut slept = Some(now);
        assert!(!home.current(&mut slept, now + Duration::from_secs(6), here));
        assert!(!home.current(&mut slept, now, here));
        assert!(home.accepts("192.168.0.4".parse().unwrap()));
        assert!(!home.accepts("192.168.1.4".parse().unwrap()));
        for ip in [
            "127.0.0.1",
            "0.0.0.0",
            "224.1.2.3",
            "100.128.0.1",
            "169.254.0.1",
            "203.0.113.1",
        ] {
            assert!(!private(ip.parse().unwrap()));
        }
    }
}
