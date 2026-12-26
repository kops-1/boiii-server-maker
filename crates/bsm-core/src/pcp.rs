//! PCP MAP (RFC 6887). Only the default gateway can be asked. A mobile
//! gateway may proxy the request to the carrier's NAT. No game traffic
//! goes through a third party.
use crate::router::{is_internet_address, OpenPort};
use std::cell::Cell;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub struct Pcp {
    socket: UdpSocket,
    local: Ipv4Addr,
    pub nonce: [u8; 12],
    pub outside: Cell<Option<Ipv4Addr>>,
}

impl Pcp {
    pub fn at(local: Ipv4Addr, gateway: SocketAddr, nonce: [u8; 12]) -> Option<Self> {
        let socket = UdpSocket::bind((local, 0)).ok()?;
        socket.connect(gateway).ok()?;
        Some(Self { socket, local, nonce, outside: Cell::new(None) })
    }

    pub fn open(&self, port: u16, wanted: u16) -> Result<OpenPort, String> {
        let (ip, mapping) = self.map(port, wanted, 3600)?;
        if !is_internet_address(ip) {
            self.close(port, mapping.external)?;
            return Err("PCP only reached a private network".into());
        }
        self.outside.set(Some(ip));
        Ok(mapping)
    }

    pub fn close(&self, port: u16, external: u16) -> Result<(), String> {
        self.map(port, external, 0).map(drop)
    }

    fn map(&self, port: u16, wanted: u16, lifetime: u32) -> Result<(Ipv4Addr, OpenPort), String> {
        if port == 0 {
            return Err("A specific UDP port is required".into());
        }
        let mut request = [0; 60];
        request[..2].copy_from_slice(&[2, 1]);
        request[4..8].copy_from_slice(&lifetime.to_be_bytes());
        request[8..24].copy_from_slice(&self.local.to_ipv6_mapped().octets());
        request[24..36].copy_from_slice(&self.nonce);
        request[36] = 17;
        request[40..42].copy_from_slice(&port.to_be_bytes());
        request[42..44].copy_from_slice(&wanted.to_be_bytes());
        request[44..].copy_from_slice(&Ipv4Addr::UNSPECIFIED.to_ipv6_mapped().octets());
        for seconds in [1, 2] {
            self.socket.send(&request).map_err(|e| e.to_string())?;
            let until = Instant::now() + Duration::from_secs(seconds);
            while let Some(left) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
                self.socket.set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
                let mut buf = [0; 1101];
                let Ok(n) = self.socket.recv(&mut buf) else { break };
                if let Some(answer) = decode(&request, &buf[..n]) {
                    return answer;
                }
            }
        }
        Err("No PCP response from the gateway".into())
    }
}

fn decode(request: &[u8; 60], packet: &[u8]) -> Option<Result<(Ipv4Addr, OpenPort), String>> {
    if !(60..=1100).contains(&packet.len())
        || !packet.len().is_multiple_of(4)
        || packet[..2] != [2, 129]
        || packet[24..37] != request[24..37]
        || packet[40..42] != request[40..42]
    {
        return None;
    }
    if packet[3] != 0 {
        return Some(Err(format!("Gateway declined PCP (code {})", packet[3])));
    }
    let lease = u32::from_be_bytes(packet[4..8].try_into().ok()?);
    let external = u16::from_be_bytes([packet[42], packet[43]]);
    let deleting = request[4..8] == [0; 4];
    if deleting != (lease == 0) || (!deleting && external == 0) {
        return None;
    }
    let address = std::net::Ipv6Addr::from(<[u8; 16]>::try_from(&packet[44..60]).ok()?);
    let ip = if deleting { Ipv4Addr::UNSPECIFIED } else { address.to_ipv4_mapped()? };
    Some(Ok((ip, OpenPort { external, lease })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gateway_maps_renews_and_releases_only_our_udp_port() {
        let local = Ipv4Addr::LOCALHOST;
        let gateway = UdpSocket::bind((local, 0)).unwrap();
        gateway.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
        let pcp = Pcp::at(local, gateway.local_addr().unwrap(), [7; 12]).unwrap();
        let ip = Ipv4Addr::new(51, 42, 18, 12);
        let task = std::thread::spawn(move || {
            for (wanted, lifetime) in [(27017u16, 3600u32), (31000, 3600), (31000, 0)] {
                let mut msg = [0; 60];
                let (n, peer) = gateway.recv_from(&mut msg).unwrap();
                assert_eq!(n, 60);
                assert_eq!(msg[..4], [2, 1, 0, 0]);
                assert_eq!(msg[4..8], lifetime.to_be_bytes());
                assert_eq!(msg[8..24], local.to_ipv6_mapped().octets());
                assert_eq!(msg[24..36], [7; 12]);
                assert_eq!(msg[36], 17);
                assert_eq!(msg[40..42], 27017u16.to_be_bytes());
                assert_eq!(msg[42..44], wanted.to_be_bytes());
                msg[1] = 129;
                msg[8..24].fill(0);
                msg[42..44].copy_from_slice(&31000u16.to_be_bytes());
                msg[44..].copy_from_slice(&ip.to_ipv6_mapped().octets());
                let mut stale = msg;
                stale[24] += 1;
                stale[3] = 2;
                gateway.send_to(&stale, peer).unwrap();
                gateway.send_to(&msg, peer).unwrap();
            }
        });
        assert_eq!(pcp.open(27017, 27017).unwrap().external, 31000);
        assert_eq!(pcp.outside.get(), Some(ip));
        assert_eq!(pcp.open(27017, 31000).unwrap().lease, 3600);
        pcp.close(27017, 31000).unwrap();
        task.join().unwrap();
    }

    #[test]
    fn rejects_unrelated_or_malformed_replies() {
        let mut request = [0; 60];
        request[7] = 1;
        let mut response = request;
        response[..2].copy_from_slice(&[2, 129]);
        for end in 0..60 {
            assert!(decode(&request, &response[..end]).is_none());
        }
        assert!(decode(&request, &response).is_none());
        response[3] = 2;
        assert!(decode(&request, &response).unwrap().is_err());
        for i in [0, 1, 24, 36, 40] {
            let mut other = response;
            other[i] ^= 1;
            assert!(decode(&request, &other).is_none());
        }
    }
}
