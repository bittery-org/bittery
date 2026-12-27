//! Answer just the paired laptop's local IPv4 name on the selected Wi-Fi adapter.
//! No address fragment, keys or Account values are in this packet. A reply is
//! never evidence of identity. The client must still verify the IP and key in TLS.
use super::network::Network;
use bittery_client_core::{DirectRoutes, ServerAddress};
use socket2::{Domain, Socket, Type};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};
use tokio::net::UdpSocket;

const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const PORT: u16 = 5353;

pub(super) async fn answer(network: &Network, address: &str) {
    if network.wifi() {
        if let Some(key) = ServerAddress::parse(address, false)
            .ok()
            .and_then(|it| it.tls_pin())
        {
            let name = DirectRoutes::local_name(key);
            let _ = serve(network, &name).await;
        }
    }
    // A firewall or a system DNS responder with exclusive use of 5353 can
    // prevent local discovery. The explicit pairing link remains usable.
    std::future::pending::<()>().await;
}

async fn serve(network: &Network, name: &str) -> io::Result<()> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, None)?;
    network.bind_interface(&socket)?;
    #[cfg(windows)]
    network.only_this_adapter(&socket)?;
    socket.set_reuse_address(true)?;
    #[cfg(target_os = "macos")]
    socket.set_reuse_port(true)?;
    #[cfg(target_os = "linux")]
    socket.set_multicast_all_v4(false)?;
    socket.set_multicast_if_v4(&network.ip)?;
    socket.set_multicast_ttl_v4(255)?;
    socket.set_ttl_v4(255)?;
    socket.set_nonblocking(true)?;
    socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT)).into())?;
    socket.join_multicast_v4(&GROUP, &network.ip)?;
    let socket = UdpSocket::from_std(socket.into())?;
    let allowed = network.clone().guard();
    let mut check = tokio::time::interval(Duration::from_secs(1));
    let mut bytes = [0; 1500];
    loop {
        let (size, peer) = tokio::select! {
            biased;
            _=check.tick()=>{
                if !allowed(SocketAddr::from((network.ip,PORT))) {return Ok(());}
                continue;
            },
            next=socket.recv_from(&mut bytes)=>next?,
        };
        let Some((reply, unicast)) = response(&bytes[..size], name, network.ip, peer.port()) else {
            continue;
        };
        if !allowed(peer) {
            continue;
        }
        let to = if unicast {
            peer
        } else {
            SocketAddr::from((GROUP, PORT))
        };
        socket.send_to(&reply, to).await?;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

// mDNS A/ANY questions and legacy unicast questions (RFC 6762 §§5, 6, 18).
// Match a complete uncompressed question. Never reflect arbitrary packet bytes.
fn response(query: &[u8], name: &str, ip: Ipv4Addr, port: u16) -> Option<(Vec<u8>, bool)> {
    if query.len() < 12 || query[2] & 0xf8 != 0 || query[4..6] == [0, 0] {
        return None;
    }
    let mut record = vec![];
    for label in name.split('.') {
        record.push(label.len() as u8);
        record.extend_from_slice(label.as_bytes());
    }
    record.push(0);
    let at = 12 + record.len();
    if !query.get(12..at)?.eq_ignore_ascii_case(&record) {
        return None;
    }
    let fields = query.get(at..at + 4)?;
    if fields[0] != 0 || !matches!(fields[1], 1 | 255) || fields[2] & 0x7f != 0 || fields[3] != 1 {
        return None;
    }
    let legacy = port != PORT;
    let mut reply = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
    if legacy {
        reply[..2].copy_from_slice(&query[..2]);
        reply[5] = 1;
        reply.extend_from_slice(&record);
        reply.extend_from_slice(fields);
    }
    reply.extend_from_slice(&record);
    reply.extend_from_slice(&[0, 1, if legacy { 0 } else { 0x80 }, 1, 0, 0, 0, 10, 0, 4]);
    reply.extend_from_slice(&ip.octets());
    Some((reply, legacy || fields[2] & 0x80 != 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_query_for_the_public_name_gets_the_current_ipv4_address() {
        let name = DirectRoutes::local_name([0xab; 32]);
        let mut query = vec![1, 2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        let first = name.split('.').next().unwrap();
        query.push(first.len() as u8);
        query.extend_from_slice(first.as_bytes());
        query.extend_from_slice(b"\x05local\0\0\x01\0\x01");
        let ip = Ipv4Addr::new(192, 168, 0, 9);
        let (answer, direct) = response(&query, &name, ip, PORT).unwrap();
        assert!(!direct);
        assert!(answer.ends_with(&ip.octets()));
        assert!(response(&answer, &name, ip, PORT).is_none());
        assert!(response(&query, &DirectRoutes::local_name([0x12; 32]), ip, PORT).is_none());
        for len in 0..query.len() {
            assert!(response(&query[..len], &name, ip, PORT).is_none())
        }
        let changed = Ipv4Addr::new(192, 168, 0, 22);
        let (answer, direct) = response(&query, &name, changed, 57220).unwrap();
        assert!(direct && answer[..2] == [1, 2] && answer.ends_with(&changed.octets()));
    }
}
