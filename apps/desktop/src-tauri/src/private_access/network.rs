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
    access_point: Option<[u8; 6]>,
}

fn private(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])
}

// Only an identified association, or a point-to-point tunnel for a single live
// connection, is eligible. A Wi-Fi adapter with a redacted BSSID is not a tunnel.
fn access_point(bytes: [u8; 6]) -> Option<[u8; 6]> {
    (bytes != [0; 6] && bytes[0] & 1 == 0 && bytes != [2, 0, 0, 0, 0, 0]).then_some(bytes)
}

pub(super) async fn scan() -> Vec<Network> {
    tokio::task::spawn_blocking(choices)
        .await
        .unwrap_or_default()
}

fn choices() -> Vec<Network> {
    usable(interfaces())
}

fn duplicates(owners: impl Iterator<Item = Ipv4Addr>) -> std::collections::HashSet<Ipv4Addr> {
    let mut seen = std::collections::HashSet::new();
    owners.filter(|ip| !seen.insert(*ip)).collect()
}

fn usable(mut networks: Vec<Network>) -> Vec<Network> {
    let duplicates = duplicates(networks.iter().map(|n| n.ip));
    networks.retain(|n| {
        !duplicates.contains(&n.ip)
            && private(n.ip)
            && n.index > 0
            && (1..=32).contains(&n.prefix)
            && (n.prefix != 32 || n.access_point.is_none())
    });
    networks.sort_by_key(|n| n.ip);
    networks
}

impl Network {
    pub fn id(&self, revision: u64) -> String {
        // An opaque selection, never an address supplied by the page.
        let mut token = DefaultHasher::new();
        self.hash(&mut token);
        format!("{revision}-{}", token.finish())
    }

    pub fn wifi(&self) -> bool {
        self.access_point.is_some()
    }

    pub fn recognizes(&self, now: &Self) -> bool {
        self == now
            || (self.wifi()
                && self.name == now.name
                && self.index == now.index
                && self.access_point == now.access_point)
    }

    pub fn origin(&self) -> String {
        format!("https://{}:{PORT}", self.ip)
    }

    pub fn bind_interface(&self, socket: &Socket) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        socket.bind_device(Some(self.name.as_bytes()))?;
        #[cfg(target_os = "macos")]
        socket.bind_device_by_index_v4(std::num::NonZeroU32::new(self.index))?;
        #[cfg(windows)]
        let _ = socket; // IPv4 strong-host mode and a distinct unicast address are required below.
        Ok(())
    }

    #[cfg(windows)]
    pub fn only_this_adapter(&self, socket: &Socket) -> io::Result<()> {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{
            setsockopt, IPPROTO_IP, IP_ADD_IFLIST, IP_IFLIST,
        };
        for (option, value) in [(IP_IFLIST, 1u32), (IP_ADD_IFLIST, self.index)] {
            // SAFETY: IP_IFLIST and IP_ADD_IFLIST both take a DWORD in host order.
            if unsafe {
                setsockopt(
                    socket.as_raw_socket() as usize,
                    IPPROTO_IP,
                    option,
                    value.to_ne_bytes().as_ptr(),
                    4,
                )
            } != 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    fn accepts(&self, peer: IpAddr) -> bool {
        let IpAddr::V4(peer) = peer else { return false };
        // A tunnel often assigns one /32 and routes the other peers separately.
        private(peer)
            && (self.prefix == 32 && !self.wifi()
                || (u32::from(peer) ^ u32::from(self.ip)).leading_zeros() >= u32::from(self.prefix))
    }

    pub fn listen(&self) -> io::Result<TcpListener> {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, None)?;
        self.bind_interface(&socket)?;
        #[cfg(unix)]
        socket.set_reuse_address(true)?;
        socket.set_nonblocking(true)?;
        socket.bind(&SocketAddr::from((self.ip, PORT)).into())?;
        socket.listen(64)?;
        TcpListener::from_std(socket.into())
    }

    pub fn guard(self) -> impl Fn(SocketAddr) -> bool + Clone {
        let last = std::sync::Arc::new(Mutex::new(Some(SystemTime::now())));
        move |peer| {
            last.lock().is_ok_and(|mut checked| {
                let current = choices();
                self.current(&mut checked, SystemTime::now(), &current) && self.accepts(peer.ip())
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
            // utun traffic itself changes ifi_lastchange. A tunnel grant instead
            // follows only this live interface index, address and uninterrupted checks.
            #[cfg(target_os = "macos")]
            let connection = index.to_string();
            let access_point = if row.ifa_flags & libc::IFF_POINTOPOINT as u32 != 0 {
                None
            } else {
                let Some(bssid) = wifi_bssid(&name) else {
                    continue;
                };
                Some(bssid)
            };
            result.push(Network {
                access_point,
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
        // In strong-host mode Windows accepts unicast only on the owning interface.
        // One weak ingress anywhere defeats an address-only bind.
        let mut interfaces = std::ptr::null_mut();
        if GetIpInterfaceTable(AF_INET, &mut interfaces) != 0 {
            FreeMibTable(table.cast());
            return result;
        }
        let weak = std::slice::from_raw_parts(
            (*interfaces).Table.as_ptr(),
            (*interfaces).NumEntries as usize,
        )
        .iter()
        .any(|entry| entry.WeakHostReceive);
        FreeMibTable(interfaces.cast());
        if weak {
            FreeMibTable(table.cast());
            return result;
        }
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        // The socket binds to the address. Even a disconnected adapter, an
        // unidentified access point or an unsupported adapter can also own it.
        let address = |row: &MIB_UNICASTIPADDRESS_ROW| {
            Ipv4Addr::from(row.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes())
        };
        let shared = duplicates(rows.iter().map(address));
        for row in rows {
            let ip = address(row);
            if shared.contains(&ip) {
                continue;
            }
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
            if network.data1 == 0
                && network.data2 == 0
                && network.data3 == 0
                && network.data4 == [0; 8]
            {
                continue;
            }
            let access_point = match link.Type {
                IF_TYPE_IEEE80211 => {
                    let Some(bssid) = wifi_bssid(&link.InterfaceGuid) else {
                        continue;
                    };
                    Some(bssid)
                }
                IF_TYPE_PPP | IF_TYPE_TUNNEL | IF_TYPE_PROP_VIRTUAL => None,
                _ => continue,
            };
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
                access_point,
                name: String::from_utf16_lossy(&link.Alias[..end]),
                index: row.InterfaceIndex,
                ip,
                prefix: row.OnLinkPrefixLength,
                connection,
            });
        }
        FreeMibTable(table.cast());
    }
    result
}

#[cfg(target_os = "linux")]
fn wifi_bssid(name: &str) -> Option<[u8; 6]> {
    // Linux wireless extensions SIOCGIWAP returns the associated access point
    // in the sockaddr of iwreq. Drivers without this operation are unavailable.
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, None).ok()?;
    let mut request = [0u8; 32];
    if name.len() >= libc::IFNAMSIZ {
        return None;
    }
    request[..name.len()].copy_from_slice(name.as_bytes());
    // SAFETY: Linux iwreq is an IFNAMSIZ name and a 16-byte union. The kernel
    // copies those bytes in and out synchronously. The socket remains open.
    if unsafe {
        libc::ioctl(
            std::os::fd::AsRawFd::as_raw_fd(&socket),
            0x8B15,
            request.as_mut_ptr(),
        )
    } != 0
    {
        return None;
    }
    access_point(request[18..24].try_into().ok()?)
}

#[cfg(target_os = "macos")]
fn wifi_bssid(name: &str) -> Option<[u8; 6]> {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use objc2_foundation::NSString;
    #[link(name = "CoreWLAN", kind = "framework")]
    extern "C" {}
    objc2::rc::autoreleasepool(|_| {
        let name = NSString::from_str(name);
        // SAFETY: CoreWLAN's sharedWiFiClient returns a CWWiFiClient. Its interface
        // and that interface's BSSID are both nullable when permission is missing.
        let bssid: Option<Retained<NSString>> = unsafe {
            let client: Retained<AnyObject> = msg_send![class!(CWWiFiClient), sharedWiFiClient];
            let interface: Option<Retained<AnyObject>> =
                msg_send![&*client,interfaceWithName:&*name];
            msg_send![&*interface?, bssid]
        };
        let bytes = bssid?
            .to_string()
            .split(':')
            .map(|s| u8::from_str_radix(s, 16))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        access_point(bytes.try_into().ok()?)
    })
}

#[cfg(windows)]
fn wifi_bssid(interface: &windows_sys::core::GUID) -> Option<[u8; 6]> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::NetworkManagement::WiFi::*;
    // SAFETY: the connected association record is owned by WLAN until WlanFreeMemory.
    unsafe {
        let mut handle = null_mut();
        let mut data = null_mut();
        let mut size = 0;
        if WlanOpenHandle(2, null(), &mut 0, &mut handle) != 0 {
            return None;
        }
        let result = WlanQueryInterface(
            handle,
            interface,
            wlan_intf_opcode_current_connection,
            null(),
            &mut size,
            &mut data,
            null_mut(),
        );
        WlanCloseHandle(handle, null());
        if result != 0 {
            return None;
        }
        let mut bssid = None;
        if size as usize >= std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>() && !data.is_null() {
            let connection = &*data.cast::<WLAN_CONNECTION_ATTRIBUTES>();
            if connection.isState == wlan_interface_state_connected {
                bssid = access_point(connection.wlanAssociationAttributes.dot11Bssid);
            }
        }
        WlanFreeMemory(data);
        bssid
    }
}

#[cfg(target_os = "macos")]
pub(super) fn request_permission() {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    #[link(name = "CoreLocation", kind = "framework")]
    extern "C" {}
    // Tauri runs this synchronous command on the UI thread. Keep the manager
    // alive for the permission dialog. We never request a location fix.
    thread_local! {
        static MANAGER:Retained<AnyObject>=unsafe{msg_send![class!(CLLocationManager),new]};
    }
    MANAGER.with(|manager| unsafe {
        let _: () = msg_send![&**manager, requestWhenInUseAuthorization];
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_an_ineligible_adapter_can_own_the_selected_address() {
        let home = Ipv4Addr::new(192, 168, 0, 9);
        let tunnel = Ipv4Addr::new(10, 0, 0, 8);
        let rows = [(home, true), (tunnel, true), (home, false)];
        let shared = duplicates(rows.iter().map(|(ip, _)| *ip));
        let offered: Vec<_> = rows
            .into_iter()
            .filter(|(ip, eligible)| *eligible && !shared.contains(ip))
            .collect();
        assert_eq!(offered, [(tunnel, true)]);
    }

    #[test]
    fn off_invalidates_a_choice_still_waiting_to_register() {
        use super::super::{revision, Grants};
        let home = Network {
            name: "fixture".into(),
            index: 5,
            ip: Ipv4Addr::new(192, 168, 0, 20),
            prefix: 24,
            connection: "one".into(),
            access_point: access_point([4, 1, 2, 3, 4, 5]),
        };
        let mut grants = Grants {
            monitors: vec![],
            revision: revision(),
        };
        let selection = home.id(grants.revision);
        assert!(grants.selected(vec![home.clone()], &selection).is_ok());
        let pending = home.clone();
        let enable = move |grants: &Grants| grants.selected(vec![pending], &selection);
        drop(grants.clear());
        assert!(enable(&grants).is_err());
        let new_selection = home.id(grants.revision);
        assert!(grants.selected(vec![home], &new_selection).is_ok());
    }

    #[test]
    fn reusing_an_address_on_a_different_link_needs_a_new_choice() {
        let home = Network {
            name: "wifi".into(),
            index: 4,
            ip: Ipv4Addr::new(192, 168, 0, 20),
            prefix: 24,
            connection: "1".into(),
            access_point: access_point([4, 1, 2, 3, 4, 5]),
        };
        let cafe = Network {
            access_point: access_point([4, 6, 7, 8, 9, 10]),
            ..home.clone()
        };
        assert_ne!(home.id(0), cafe.id(0));
        assert!(!home.recognizes(&cafe));
        assert!(usable(vec![home.clone(), cafe.clone()]).is_empty());
        assert_ne!(home.id(1), home.id(0));
        let changed = Network {
            ip: Ipv4Addr::new(192, 168, 0, 21),
            connection: "2".into(),
            ..home.clone()
        };
        assert!(home.recognizes(&changed));
        assert!(access_point([0; 6]).is_none() && access_point([255; 6]).is_none());
        let host = Network {
            prefix: 32,
            ..home.clone()
        };
        assert!(usable(vec![host.clone()]).is_empty());
        let tunnel = Network {
            access_point: None,
            ..host
        };
        assert!(tunnel.accepts("10.55.1.2".parse().unwrap()));
        assert!(!tunnel.accepts("203.0.113.1".parse().unwrap()));
        assert!(!tunnel.recognizes(&changed));
        let simultaneous = usable(vec![
            home.clone(),
            Network {
                ip: Ipv4Addr::new(10, 55, 1, 5),
                ..tunnel.clone()
            },
        ]);
        assert_eq!(simultaneous.len(), 2);
        let mut active = Some(SystemTime::now());
        for _ in 0..25 {
            assert!(tunnel.current(
                &mut active,
                SystemTime::now(),
                std::slice::from_ref(&tunnel)
            ));
        }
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
