//! Asks the home router to send players on the internet to this PC (port
//! mapping with UPnP, NAT-PMP or PCP), and to stop doing so.
//!
//! Only used by "Go public" (see [`crate::public`]). Everything here talks to
//! the router on the local network, never to the internet.

use crate::natpmp::{Failure, NatPmp};
use crate::net::{self, AddrKind};
use igd_next::PortMappingProtocol::UDP;
use igd_next::{AddPortError, Gateway, RemovePortError, SearchOptions};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

/// Routers may take up to three seconds to answer a search.
const SEARCH_TIME: Duration = Duration::from_secs(4);
/// How the entry is named in the router's own list.
const DESCRIPTION: &str = "Boiii Server Maker";
/// The router forgets the port after a week, in case nobody presses Stop.
/// This is also the longest time the UPnP standard allows.
pub const LEASE_SECONDS: u32 = 7 * 24 * 3600;
/// Ports tried after the server's own when another device already uses it.
const OTHER_PORTS: u16 = 10;

/// How the router is asked. A port has to be closed the way it was opened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    #[default]
    Upnp,
    NatPmp,
    /// Keep the original MAP nonce across renewal, app handoff and removal.
    Pcp([u8; 12]),
}

enum Line {
    Upnp(Box<Gateway>),
    NatPmp(NatPmp),
    Pcp(crate::pcp::Pcp),
}

/// A router that accepts port requests.
pub struct Router {
    line: Line,
    /// This PC's address on the router's network.
    local_ip: Ipv4Addr,
}

/// A port the router now forwards to this PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenPort {
    /// The port players connect to. Usually the server's own port.
    pub external: u16,
    /// Seconds until the router drops it by itself. 0 = never.
    pub lease: u32,
}

/// An address of the public internet: not private, shared (carrier-grade
/// NAT), loopback or otherwise reserved.
pub fn is_internet_address(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    let shared = o[0] == 100 && (64..128).contains(&o[1]);
    !(shared
        || o[0] == 0
        || o[0] >= 224
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation())
}

/// Tests use a stand-in router on this PC: `BSM_UPNP_ADDRESS` and
/// `BSM_NATPMP_ADDRESS` say where. With one of them set, the real network is
/// not asked at all, and the firewall of this PC stays as it is.
fn stand_in(way: Way) -> Option<Option<SocketAddr>> {
    let address = |name: &str| std::env::var(name).ok().and_then(|a| a.parse().ok());
    let (upnp, natpmp) = (address("BSM_UPNP_ADDRESS"), address("BSM_NATPMP_ADDRESS"));
    let pcp = address("BSM_PCP_ADDRESS");
    (upnp.is_some() || natpmp.is_some() || pcp.is_some()).then_some(match way {
        Way::Upnp => upnp,
        Way::NatPmp => natpmp,
        Way::Pcp(_) => pcp,
    })
}

/// True during a trial with a stand-in router: nothing real may change then.
pub fn is_trial() -> bool {
    stand_in(Way::Upnp).is_some()
}

impl Router {
    /// Looks for a router that answers, in both ways. Takes up to
    /// [`SEARCH_TIME`] when there is none.
    pub fn find() -> Option<Router> {
        std::thread::scope(|scope| {
            let natpmp = scope.spawn(|| Router::find_by(Way::NatPmp));
            Router::find_by(Way::Upnp).or_else(|| natpmp.join().ok().flatten())
        })
    }

    pub fn find_by(way: Way) -> Option<Router> {
        match (way, stand_in(way)) {
            (_, Some(None)) => None,
            (Way::Pcp(nonce), target) => {
                let (local_ip, gateway) = match target {
                    Some(Some(addr)) => (Ipv4Addr::LOCALHOST, addr),
                    _ => (net::default_local_ip()?, (net::default_gateway()?, 5351).into()),
                };
                let line = crate::pcp::Pcp::at(local_ip, gateway, nonce)?;
                Some(Router { line: Line::Pcp(line), local_ip })
            }
            (Way::Upnp, Some(target)) => Router::find_from(Ipv4Addr::LOCALHOST, target, SEARCH_TIME),
            (Way::Upnp, None) => Router::find_upnp(),
            (Way::NatPmp, Some(Some(target))) => Router::find_natpmp_at(target),
            (Way::NatPmp, None) => {
                NatPmp::find().map(|(line, local_ip)| Router { line: Line::NatPmp(line), local_ip })
            }
        }
    }

    pub(crate) fn find_natpmp_at(target: SocketAddr) -> Option<Router> {
        let local_ip = Ipv4Addr::LOCALHOST;
        Some(Router { line: Line::NatPmp(NatPmp::at(target, local_ip)?), local_ip })
    }

    /// Looks on every home network this PC is in.
    fn find_upnp() -> Option<Router> {
        // The network that leads to the internet first, then the others.
        let mut from: Vec<Ipv4Addr> = net::default_local_ip().into_iter().collect();
        for a in net::addresses().iter().filter(|a| a.kind == AddrKind::Lan) {
            if !from.contains(&a.ip) {
                from.push(a.ip);
            }
        }
        std::thread::scope(|scope| {
            let searches: Vec<_> =
                from.iter().map(|ip| scope.spawn(|| Router::find_from(*ip, None, SEARCH_TIME))).collect();
            searches.into_iter().filter_map(|s| s.join().ok().flatten()).next()
        })
    }

    fn find_from(local_ip: Ipv4Addr, target: Option<SocketAddr>, time: Duration) -> Option<Router> {
        let mut options = SearchOptions::default();
        options.bind_addr = (local_ip, 0).into();
        options.timeout = Some(time);
        options.single_search_timeout = Some(time);
        if let Some(target) = target {
            options.broadcast_address = target;
            // A router at this PC's own address is refused unless it is named.
            options.allowed_gateway_ips = vec![target.ip()];
        }
        let gateway = igd_next::search_gateway(options).ok()?;
        Some(Router { line: Line::Upnp(Box::new(gateway)), local_ip })
    }

    pub fn local_ip(&self) -> Ipv4Addr {
        self.local_ip
    }

    pub fn way(&self) -> Way {
        match self.line {
            Line::Pcp(ref pcp) => Way::Pcp(pcp.nonce),
            Line::Upnp(_) => Way::Upnp,
            Line::NatPmp(_) => Way::NatPmp,
        }
    }

    /// The router's own address on its internet side. Behind carrier-grade NAT
    /// or a second router this is not an internet address.
    pub fn outside_address(&self) -> Option<Ipv4Addr> {
        let gateway = match &self.line {
            Line::Upnp(gateway) => gateway,
            Line::Pcp(router) => return router.outside.get(),
            Line::NatPmp(router) => return router.outside_address(),
        };
        match gateway.get_external_ip().ok()? {
            IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
            _ => None,
        }
    }

    /// Forwards a UDP port of the router to `port` on this PC: `first`, or
    /// the next one no other device has. Asking again for a port this PC
    /// already has renews it. The error is the router's reason, for people.
    pub fn open(&self, port: u16, first: u16) -> Result<OpenPort, String> {
        let gateway = match &self.line {
            Line::Upnp(gateway) => gateway,
            Line::Pcp(router) => return router.open(port, first),
            Line::NatPmp(router) => {
                let (external, lease) = router.open(port, first, LEASE_SECONDS).map_err(why)?;
                return Ok(OpenPort { external, lease });
            }
        };
        let mut last = String::new();
        for external in (first..=u16::MAX).take(1 + usize::from(OTHER_PORTS)) {
            match self.add(gateway, external, port) {
                Ok(lease) => return Ok(OpenPort { external, lease }),
                // Another PC or console in the house has it: try the next one.
                Err(AddPortError::PortInUse) => last = format!("UDP port {first} is used by another device"),
                Err(AddPortError::SamePortValuesRequired) => break,
                Err(AddPortError::ActionNotAuthorized) => return Err("it does not allow this".into()),
                Err(e) => return Err(e.to_string()),
            }
        }
        Err(last)
    }

    /// Adds one mapping; returns the lease the router agreed to.
    fn add(&self, gateway: &Gateway, external: u16, port: u16) -> Result<u32, AddPortError> {
        let to: SocketAddr = (self.local_ip, port).into();
        match gateway.add_port(UDP, external, to, LEASE_SECONDS, DESCRIPTION) {
            Ok(()) => Ok(LEASE_SECONDS),
            // Many home routers only know "until removed", and not all of them
            // use the right error for it.
            Err(AddPortError::OnlyPermanentLeasesSupported | AddPortError::RequestError(_)) => {
                gateway.add_port(UDP, external, to, 0, DESCRIPTION).map(|()| 0)
            }
            Err(e) => Err(e),
        }
    }

    /// Stops forwarding `external` to `port` on this PC. Fine if the router
    /// no longer had it.
    pub fn close(&self, external: u16, port: u16) -> Result<(), String> {
        let gateway = match &self.line {
            Line::Upnp(gateway) => gateway,
            Line::Pcp(router) => return router.close(port, external),
            Line::NatPmp(router) => return router.close(port).map_err(why),
        };
        match gateway.remove_port(UDP, external) {
            Ok(()) | Err(RemovePortError::NoSuchPortMapping) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn why(failure: Failure) -> String {
    match failure {
        Failure::Silent => "it does not answer".into(),
        Failure::Refused(why) => why,
    }
}

#[cfg(test)]
pub(crate) mod fake;

#[cfg(test)]
impl fake::FakeRouter {
    /// The router as the program sees it.
    pub fn find(&self) -> Router {
        // Longer than a busy PC takes; there is always an answer.
        let time = Duration::from_secs(30);
        Router::find_from(Ipv4Addr::LOCALHOST, Some(self.search), time).expect("the stand-in answers")
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{Behaviour, FakeRouter};
    use super::*;
    use std::net::UdpSocket;

    #[test]
    fn opens_renews_and_closes_a_port() {
        let fake = FakeRouter::start(Behaviour { outside: "51.235.8.110".into(), ..Default::default() });
        let router = fake.find();
        assert_eq!(router.local_ip(), Ipv4Addr::LOCALHOST);
        assert_eq!(router.outside_address(), Some(Ipv4Addr::new(51, 235, 8, 110)));

        let open = OpenPort { external: 27017, lease: LEASE_SECONDS };
        assert_eq!(router.open(27017, 27017), Ok(open));
        assert_eq!(router.open(27017, 27017), Ok(open), "asking again renews it");
        let to_this_pc = ("127.0.0.1".to_string(), 27017, LEASE_SECONDS);
        assert_eq!(fake.mappings.lock().unwrap().get(&27017), Some(&to_this_pc));

        assert_eq!(router.close(27017, 27017), Ok(()));
        assert!(fake.mappings.lock().unwrap().is_empty());
        assert_eq!(router.close(27017, 27017), Ok(()), "closing twice is fine");
    }

    #[test]
    fn copes_with_what_routers_answer() {
        let permanent = FakeRouter::start(Behaviour { permanent_only: true, ..Default::default() });
        assert_eq!(permanent.find().open(27017, 27017), Ok(OpenPort { external: 27017, lease: 0 }));

        // Two ports belong to another device: the next free one leads to the server.
        let busy = FakeRouter::start(Behaviour { taken: vec![27017, 27018], ..Default::default() });
        assert_eq!(busy.find().open(27017, 27017), Ok(OpenPort { external: 27019, lease: LEASE_SECONDS }));
        assert_eq!(busy.mappings.lock().unwrap().get(&27019).map(|m| m.1), Some(27017));

        let full = FakeRouter::start(Behaviour { taken: (27017..27050).collect(), ..Default::default() });
        assert!(full.find().open(27017, 27017).unwrap_err().contains("another device"));

        let strict = FakeRouter::start(Behaviour { refuse: Some(606), ..Default::default() });
        assert!(strict.find().open(27017, 27017).is_err());
        assert!(strict.mappings.lock().unwrap().is_empty());
    }

    #[test]
    fn no_router_is_no_answer() {
        // Nobody listens there.
        let silent = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let target = silent.local_addr().unwrap();
        assert!(Router::find_from(Ipv4Addr::LOCALHOST, Some(target), Duration::from_millis(300)).is_none());
    }

    #[test]
    fn internet_addresses() {
        for ip in [[51, 235, 8, 110], [8, 8, 8, 8], [100, 63, 0, 1], [172, 32, 0, 1]] {
            assert!(is_internet_address(ip.into()), "{ip:?}");
        }
        for ip in [
            [10, 0, 0, 1],
            [192, 168, 1, 1],
            [172, 16, 0, 1],
            [100, 64, 0, 1],
            [100, 127, 255, 1],
            [127, 0, 0, 1],
            [169, 254, 1, 1],
            [0, 0, 0, 0],
            [239, 1, 1, 1],
        ] {
            assert!(!is_internet_address(ip.into()), "{ip:?}");
        }
    }

    #[test]
    fn a_router_that_only_knows_natpmp() {
        use crate::natpmp::fake;
        let how = fake::Behaviour { outside: [51, 235, 8, 110], longest: 7200, ..Default::default() };
        let (at, ports) = fake::start(how);
        let router = Router::find_natpmp_at(at).unwrap();
        assert_eq!((router.way(), router.local_ip()), (Way::NatPmp, Ipv4Addr::LOCALHOST));
        assert_eq!(router.outside_address(), Some(Ipv4Addr::new(51, 235, 8, 110)));
        // Its internet side differs from the port on this PC, and closing goes by the latter.
        assert_eq!(router.open(27018, 27017), Ok(OpenPort { external: 27017, lease: 7200 }));
        assert_eq!(router.close(27017, 27018), Ok(()));
        assert!(ports.lock().unwrap().is_empty());
    }
}
