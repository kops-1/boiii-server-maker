//! A game-only UDP tunnel over QUIC. No network driver or OS route changes.
//! Each gateway serves a single paired host on a dedicated public game port.
use quinn::{Connection, Endpoint};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, SocketAddrV4},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{net::UdpSocket, task::JoinSet, time::timeout};

type Result<T> = io::Result<T>;
const DOMAIN: &str = "gateway.bsm.invalid";
const IDLE: Duration = Duration::from_secs(60);
const MAX_PEERS: usize = 256;
const MAX_PACKET: usize = 16384;
const DEADLINE: Duration = Duration::from_secs(4);
const HEARTBEAT: &[u8] = b"\xff\xff\xff\xffheartbeat T7";

/// Private pairing material. Never include in logs or diagnostic exports.
#[derive(Clone, Deserialize, Serialize)]
pub struct Route {
    pub endpoint: SocketAddrV4,
    pub game_port: u16,
    certificate: Vec<u8>,
    token: [u8; 32],
}

/// Safe to embed in a release. No server key or private pairing token.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommunityNode {
    endpoint: SocketAddrV4,
    game_port: u16,
    certificate: Vec<u8>,
}

impl CommunityNode {
    pub fn route(self) -> Result<Route> {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(self.certificate.clone().into()).map_err(io::Error::other)?;
        Ok(Route {
            endpoint: self.endpoint,
            game_port: self.game_port,
            certificate: self.certificate,
            token: [0; 32],
        })
    }
}

impl Route {
    pub fn public(&self) -> SocketAddrV4 {
        SocketAddrV4::new(*self.endpoint.ip(), self.game_port)
    }

    /// Fails for a certificate that cannot act as the trust root for this gateway,
    /// so a corrupt or tampered pairing file is rejected on import, not at first use.
    pub fn verify(&self) -> Result<()> {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(self.certificate.clone().into()).map_err(io::Error::other)
    }
}

#[derive(Deserialize, Serialize)]
pub struct Gateway {
    pub route: Route,
    key: Vec<u8>,
}

impl Gateway {
    pub fn generate(endpoint: SocketAddrV4, game_port: u16) -> Result<Self> {
        use ring::rand::{SecureRandom, SystemRandom};
        let cert = rcgen::generate_simple_self_signed(vec![DOMAIN.into()]).map_err(io::Error::other)?;
        let mut token = [0u8; 32];
        SystemRandom::new().fill(&mut token).map_err(|_| io::Error::other("Random source unavailable"))?;
        Ok(Self {
            route: Route { endpoint, game_port, certificate: cert.cert.der().to_vec(), token },
            key: cert.key_pair.serialize_der(),
        })
    }

    /// Separate initialization so a private gateway cannot be published by accident.
    pub fn community(endpoint: SocketAddrV4, game_port: u16) -> Result<(Self, CommunityNode)> {
        let mut server = Self::generate(endpoint, game_port)?;
        server.route.token = [0; 32];
        let node = CommunityNode { endpoint, game_port, certificate: server.route.certificate.clone() };
        Ok((server, node))
    }

    fn listen(&self, ip: Ipv4Addr) -> Result<Endpoint> {
        let mut cfg = quinn::ServerConfig::with_single_cert(
            vec![CertificateDer::from(self.route.certificate.clone())],
            PrivatePkcs8KeyDer::from(self.key.clone()).into(),
        )
        .map_err(io::Error::other)?;
        cfg.transport_config(transport());
        Endpoint::server(cfg, (ip, self.route.endpoint.port()).into())
    }
}

fn transport() -> Arc<quinn::TransportConfig> {
    let mut t = quinn::TransportConfig::default();
    t.keep_alive_interval(Some(Duration::from_secs(3)))
        .max_idle_timeout(Some(Duration::from_secs(12).try_into().unwrap()))
        .max_concurrent_bidi_streams(1u32.into())
        .max_concurrent_uni_streams(32u32.into())
        .datagram_send_buffer_size(128 * 1024)
        .datagram_receive_buffer_size(Some(256 * 1024));
    Arc::new(t)
}

pub struct Link {
    _ep: Endpoint,
    connection: Connection,
    pub route: Route,
    pub latency: Duration,
    control: quinn::SendStream,
    reply: quinn::RecvStream,
}

async fn dial(route: Route) -> Result<Link> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add(route.certificate.clone().into()).map_err(io::Error::other)?;
    let mut cfg = quinn::ClientConfig::with_root_certificates(Arc::new(roots)).map_err(io::Error::other)?;
    cfg.transport_config(transport());
    let ep = Endpoint::client((Ipv4Addr::UNSPECIFIED, 0).into())?;
    let c = ep.connect_with(cfg, route.endpoint.into(), DOMAIN).map_err(io::Error::other)?.await?;
    let (mut control, mut reply) = c.open_bi().await?;
    control.write_all(&route.token).await.map_err(io::Error::other)?;
    // Three authenticated round trips. A probe never opens a game port or advertises.
    let mut samples = [Duration::ZERO; 3];
    for time in &mut samples {
        let start = Instant::now();
        control.write_all(&[0]).await.map_err(io::Error::other)?;
        let mut ack = [0; 2];
        reply.read_exact(&mut ack).await.map_err(io::Error::other)?;
        if u16::from_be_bytes(ack) != route.game_port {
            return Err(io::Error::other("Unexpected game port"));
        }
        *time = start.elapsed();
    }
    samples.sort();
    Ok(Link { _ep: ep, connection: c, latency: samples[1], route, control, reply })
}

pub async fn fastest(routes: Vec<Route>) -> Result<Link> {
    ranked(routes).await?.into_iter().next().ok_or_else(|| {
        io::Error::other("No paired gateway answered. Check the gateway and UDP connectivity.")
    })
}

/// Only activate one route. A nearby gateway may already be serving another session.
pub async fn activate_best(links: Vec<Link>, listed: bool) -> Result<Link> {
    let mut last = io::Error::other("No paired gateway answered. Check the gateway and UDP connectivity.");
    for mut link in links {
        match link.activate(listed).await {
            Ok(()) => return Ok(link),
            Err(e) => last = e,
        }
    }
    Err(last)
}

pub async fn ranked(routes: Vec<Route>) -> Result<Vec<Link>> {
    let mut pending = JoinSet::new();
    for route in routes.into_iter().take(8) {
        pending.spawn(async move { timeout(DEADLINE, dial(route)).await.ok()?.ok() });
    }
    let mut links = Vec::new();
    while let Some(result) = pending.join_next().await {
        if let Ok(Some(link)) = result {
            links.push(link);
        }
    }
    links.sort_by_key(|link| link.latency);
    Ok(links)
}

impl Link {
    pub async fn activate(&mut self, listed: bool) -> Result<()> {
        self.control.write_all(&[if listed { 2 } else { 1 }]).await.map_err(io::Error::other)?;
        let mut ack = [0];
        timeout(DEADLINE, self.reply.read_exact(&mut ack))
            .await
            .map_err(io::Error::other)?
            .map_err(io::Error::other)?;
        if ack != [1] {
            return Err(io::Error::other("Gateway port busy"));
        }
        Ok(())
    }

    pub async fn forward(&self, port: u16) -> Result<()> {
        // Per player: the socket, last traffic, and the loopback address the game sees.
        let mut sockets: HashMap<SocketAddrV4, (Arc<UdpSocket>, Instant, Ipv4Addr)> = HashMap::new();
        let mut tasks = JoinSet::new();
        let c = &self.connection;
        loop {
            let data = receive(c).await?;
            let Some((peer, payload)) = unpack(&data) else { continue };
            if !game_packet(payload) {
                continue;
            }
            while tasks.try_join_next().is_some() {}
            sockets.retain(|_, (_, seen, _)| seen.elapsed() < IDLE);
            if !sockets.contains_key(&peer) {
                if sockets.len() >= MAX_PEERS {
                    continue;
                }
                // The game sees each remote IP as its own loopback source, so per-IP
                // rules and limits cannot mix up two players. One bad player must not
                // end the whole session, so a failed bind or connect drops only that packet.
                let Some(ip) = loopback_source(*peer.ip(), |ip| {
                    sockets.iter().any(|(other, (_, _, local))| *local == ip && other.ip() != peer.ip())
                }) else {
                    continue;
                };
                let Ok(socket) = UdpSocket::bind((ip, 0)).await else { continue };
                if socket.connect((Ipv4Addr::LOCALHOST, port)).await.is_err() {
                    continue;
                }
                let socket = Arc::new(socket);
                sockets.insert(peer, (socket.clone(), Instant::now(), ip));
                let conn = c.clone();
                let weak = Arc::downgrade(&socket);
                tasks.spawn(async move {
                    let mut buf = vec![0; MAX_PACKET + 1];
                    while let Some(sock) = weak.upgrade() {
                        if Arc::strong_count(&sock) == 1 {
                            break;
                        }
                        match timeout(Duration::from_secs(1), sock.recv(&mut buf)).await {
                            Ok(Ok(n)) if n <= MAX_PACKET => {
                                if send(&conn, peer, &buf[..n]).await.is_err() {
                                    break;
                                }
                            }
                            Ok(Err(_)) => break,
                            _ => {}
                        }
                    }
                });
            }
            if let Some((socket, seen, _)) = sockets.get_mut(&peer) {
                *seen = Instant::now();
                if socket.send(payload).await.is_err() {
                    sockets.remove(&peer);
                }
            }
        }
    }
}

/// Loopback address the local game server sees for one remote player IP. It is
/// derived from every octet, so a returning player looks the same, and it steps
/// to the next free address when `taken` says another live player holds it.
fn loopback_source(remote: Ipv4Addr, taken: impl Fn(Ipv4Addr) -> bool) -> Option<Ipv4Addr> {
    const SPACE: u32 = 254 * 254;
    let start = u32::from(remote).wrapping_mul(2_654_435_761) % SPACE;
    (0..SPACE)
        .map(|step| (start + step) % SPACE)
        .map(|n| Ipv4Addr::new(127, 1, 1 + (n / 254) as u8, 1 + (n % 254) as u8))
        .find(|ip| !taken(*ip))
}

fn game_packet(p: &[u8]) -> bool {
    if p.is_empty() || p.len() > MAX_PACKET {
        return false;
    }
    let Some(cmd) = p.strip_prefix(&[255; 4]) else { return true };
    let word = cmd.split(|b| *b <= 32).find(|s| !s.is_empty()).unwrap_or_default();
    !word.eq_ignore_ascii_case(b"rcon") && !word.eq_ignore_ascii_case(b"rconSafe")
}

fn unpack(buf: &[u8]) -> Option<(SocketAddrV4, &[u8])> {
    if !(7..=MAX_PACKET + 6).contains(&buf.len()) {
        return None;
    }
    Some((
        SocketAddrV4::new(
            Ipv4Addr::new(buf[0], buf[1], buf[2], buf[3]),
            u16::from_be_bytes([buf[4], buf[5]]),
        ),
        &buf[6..],
    ))
}

// Game packets normally use unreliable QUIC datagrams. Larger ones get independent
// streams, avoiding IP fragmentation or stalling unrelated traffic on one stream.
async fn send(c: &Connection, peer: SocketAddrV4, payload: &[u8]) -> Result<()> {
    let mut packet = Vec::with_capacity(6 + payload.len());
    packet.extend(peer.ip().octets());
    packet.extend(peer.port().to_be_bytes());
    packet.extend(payload);
    if c.max_datagram_size().is_some_and(|n| packet.len() <= n) {
        c.send_datagram(packet.into()).map_err(io::Error::other)?;
    } else {
        let _ = timeout(Duration::from_millis(250), async {
            let mut out = c.open_uni().await.map_err(io::Error::other)?;
            out.write_all(&packet).await.map_err(io::Error::other)?;
            out.finish().map_err(io::Error::other)
        })
        .await;
    }
    Ok(())
}

async fn receive(c: &Connection) -> Result<Vec<u8>> {
    tokio::select! {
        data=c.read_datagram()=>Ok(data?.to_vec()),
        stream=c.accept_uni()=>stream?.read_to_end(MAX_PACKET+6).await.map_err(io::Error::other)
    }
}

fn public_peer(addr: SocketAddrV4) -> bool {
    let ip = addr.ip();
    let [a, b, ..] = ip.octets();
    addr.port() >= 1024
        && a != 0
        && a < 224
        && !ip.is_loopback()
        && !ip.is_private()
        && !ip.is_link_local()
        && !ip.is_documentation()
        && !(a == 100 && (64..128).contains(&b))
        && !(a == 198 && (b == 18 || b == 19))
}

pub async fn serve(gateway: Gateway) -> Result<()> {
    let ep = gateway.listen(Ipv4Addr::UNSPECIFIED)?;
    let mut masters = Vec::new();
    for name in ["master.ezz.lol", "m.ezz.lol"] {
        if let Ok(addresses) = tokio::net::lookup_host((name, 20810)).await {
            for addr in addresses {
                if let std::net::SocketAddr::V4(ip) = addr {
                    if public_peer(ip) && !masters.contains(&ip) {
                        masters.push(ip);
                    }
                }
            }
        }
    }
    if masters.is_empty() {
        return Err(io::Error::other("BOIII master DNS unavailable"));
    }
    listen(ep, gateway.route, masters, Ipv4Addr::UNSPECIFIED).await
}

async fn listen(ep: Endpoint, route: Route, masters: Vec<SocketAddrV4>, bind: Ipv4Addr) -> Result<()> {
    let mut sessions = JoinSet::new();
    while let Some(incoming) = ep.accept().await {
        while sessions.try_join_next().is_some() {}
        if sessions.len() >= 16 {
            incoming.refuse();
            continue;
        }
        if !incoming.remote_address_validated() {
            let _ = incoming.retry();
            continue;
        }
        let masters = masters.clone();
        let route = route.clone();
        sessions.spawn(async move {
            let Ok(Ok((conn, mut reply, _control, listed))) =
                timeout(Duration::from_secs(10), authenticate(incoming, &route)).await
            else {
                return;
            };
            let Ok(udp) = UdpSocket::bind((bind, route.game_port)).await else {
                let _ = reply.write_all(&[0]).await;
                return;
            };
            if reply.write_all(&[1]).await.is_err() {
                return;
            }
            let _ = relay(&conn, udp, listed, &masters, bind.is_loopback()).await;
        });
    }
    Ok(())
}

/// Compares without stopping at the first differing byte, so response time says
/// nothing about how much of a guessed pairing token was right.
fn same_token(a: &[u8; 32], b: &[u8; 32]) -> bool {
    std::hint::black_box(a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y))) == 0
}

async fn authenticate(
    incoming: quinn::Incoming,
    route: &Route,
) -> Result<(Connection, quinn::SendStream, quinn::RecvStream, bool)> {
    let conn = incoming.await?;
    let (mut reply, mut control) = conn.accept_bi().await?;
    let mut token = [0; 32];
    control.read_exact(&mut token).await.map_err(io::Error::other)?;
    if !same_token(&token, &route.token) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    for _ in 0..3 {
        let mut query = [0];
        control.read_exact(&mut query).await.map_err(io::Error::other)?;
        if query != [0] {
            return Err(io::ErrorKind::InvalidData.into());
        }
        reply.write_all(&route.game_port.to_be_bytes()).await.map_err(io::Error::other)?;
    }
    let mut start = [0];
    control.read_exact(&mut start).await.map_err(io::Error::other)?;
    if !matches!(start, [1] | [2]) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((conn, reply, control, start == [2]))
}

/// Limit reflection from one unsolicited query. Active players replenish credit
/// with each inbound packet. Charge headers too, including for tiny responses.
#[derive(Default)]
struct ReplyBudget {
    last: Option<Instant>,
    remaining: usize,
}

impl ReplyBudget {
    fn active(&self) -> bool {
        self.last.is_some_and(|t| t.elapsed() < IDLE)
    }
    fn received(&mut self, bytes: usize) {
        if !self.active() {
            self.remaining = 0;
        }
        self.remaining = (self.remaining + (bytes * 16).max(4096)).min(65536);
        self.last = Some(Instant::now());
    }
    fn permit(&mut self, bytes: usize) -> bool {
        if !self.active() || bytes + 28 > self.remaining {
            return false;
        }
        self.remaining -= bytes + 28;
        true
    }
}

async fn relay(
    c: &Connection,
    udp: UdpSocket,
    listed: bool,
    masters: &[SocketAddrV4],
    local_test: bool,
) -> Result<()> {
    let mut heartbeat = tokio::time::interval(Duration::from_secs(60));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut peers = HashMap::<SocketAddrV4, ReplyBudget>::new();
    let mut buf = vec![0; MAX_PACKET + 1];
    // A host may only reply to recent inbound game peers, never select an
    // arbitrary destination. Master addresses and announcement bytes are fixed.
    loop {
        let packet = receive(c);
        tokio::pin!(packet);
        loop {
            tokio::select! {
                _=c.closed()=>return Ok(()),
                _=heartbeat.tick(), if listed=>{
                    for master in masters {let _=udp.send_to(HEARTBEAT,master).await;}
                }
                data=&mut packet=>{
                    if let Some((peer,body))=unpack(&data?) {
                        if peers.get_mut(&peer).is_some_and(|budget| budget.permit(body.len())) {
                            let _=udp.send_to(body,peer).await;
                        }
                    }
                    break;
                }
                incoming=udp.recv_from(&mut buf)=>{
                    let Ok((n,std::net::SocketAddr::V4(peer)))=incoming else{continue};
                    if !(public_peer(peer) || local_test && peer.ip().is_loopback()) || !game_packet(&buf[..n]) {continue;}
                    if peers.len()>=MAX_PEERS && !peers.contains_key(&peer){
                        peers.retain(|_,budget|budget.active());
                        if peers.len()>=MAX_PEERS {continue}
                    }
                    peers.entry(peer).or_default().received(n);
                    send(c,peer,&buf[..n]).await?;
                }
            }
        }
    }
}

/// One background worker keeps the QUIC connections serviced (keep-alives, ACKs)
/// even while the caller is between `block_on` calls, for example waiting on a lock.
/// A current-thread runtime stalls them, and the 12 s idle timeout could end a probe.
pub fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()
}

/// Run only while this exact public session and game process remain active.
/// Reconnect to the same endpoint after mobile handover so the invite stays valid.
pub async fn maintain(mut link: Link, port: u16, listed: bool, mut authorized: impl FnMut() -> bool) {
    let mut clock = tokio::time::interval(Duration::from_millis(500));
    while authorized() {
        {
            let forward = link.forward(port);
            tokio::pin!(forward);
            loop {
                tokio::select! {
                    _=&mut forward=>break,
                    _=clock.tick()=>if !authorized(){link.connection.close(0u32.into(),b"stopped");return},
                }
            }
        }
        let route = link.route.clone();
        let retry = async {
            for _ in 0..4 {
                tokio::time::sleep(Duration::from_secs(2)).await;
                if let Ok(mut fresh) = fastest(vec![route.clone()]).await {
                    if fresh.activate(listed).await.is_ok() {
                        return Some(fresh);
                    }
                }
            }
            None
        };
        tokio::pin!(retry);
        loop {
            tokio::select! {
                next=&mut retry=>{let Some(next)=next else{return};link=next;break},
                _=clock.tick()=>if !authorized(){return},
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;
    fn local(s: &UdpSocket) -> SocketAddrV4 {
        SocketAddrV4::new(LOCAL, s.local_addr().unwrap().port())
    }
    async fn recv(s: &UdpSocket) -> (Vec<u8>, std::net::SocketAddr) {
        let mut buf = vec![0; MAX_PACKET + 1];
        let (n, peer) =
            timeout(Duration::from_secs(3), s.recv_from(&mut buf)).await.expect("UDP timed out").unwrap();
        buf.truncate(n);
        (buf, peer)
    }

    #[test]
    fn replies_require_recent_traffic_and_have_a_limit() {
        let mut budget = ReplyBudget::default();
        assert!(!budget.permit(1));
        budget.received(20);
        assert!(budget.permit(1460));
        assert!(!budget.permit(3000));
        budget.received(20);
        assert!(budget.permit(3000));
        budget.last = Some(Instant::now() - IDLE);
        assert!(!budget.permit(1));
    }

    #[test]
    fn tokens_match_only_when_every_byte_matches() {
        let token = [7u8; 32];
        assert!(same_token(&token, &token));
        for i in 0..32 {
            let mut other = token;
            other[i] ^= 0x80;
            assert!(!same_token(&token, &other), "byte {i}");
        }
    }

    #[test]
    fn each_remote_ip_gets_its_own_loopback_source() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let (a, b) = (ip("1.2.3.4"), ip("2.1.3.4"));
        let (first, second) =
            (loopback_source(a, |_| false).unwrap(), loopback_source(b, |_| false).unwrap());
        // The old (a ^ b) mapping gave these two players the same address.
        assert_ne!(first, second);
        assert_eq!(loopback_source(a, |_| false), Some(first), "a returning player looks the same");
        for source in [first, second] {
            assert!(source.is_loopback() && source != Ipv4Addr::LOCALHOST);
            assert!(!matches!(source.octets(), [_, _, _, 0 | 255] | [_, _, 0 | 255, _]));
        }
        let moved = loopback_source(a, |taken| taken == first).unwrap();
        assert!(moved != first && moved.is_loopback(), "a busy address is skipped");
        assert_eq!(loopback_source(a, |_| true), None, "no address left, so no source");
    }

    #[test]
    fn community_without_pairing_can_probe_and_host_exclusively() {
        runtime().unwrap().block_on(async {
            let game = local(&UdpSocket::bind((LOCAL, 0)).await.unwrap());
            let (gateway, mut node) = Gateway::community(SocketAddrV4::new(LOCAL, 0), game.port()).unwrap();
            let ep = gateway.listen(LOCAL).unwrap();
            node.endpoint.set_port(ep.local_addr().unwrap().port());
            let raw = serde_json::to_string(&node).unwrap();
            assert!(!raw.contains("key") && !raw.contains("token"));
            let route = serde_json::from_str::<CommunityNode>(&raw).unwrap().route().unwrap();
            let master = UdpSocket::bind((LOCAL, 0)).await.unwrap();
            let worker = tokio::spawn(listen(ep, gateway.route, vec![local(&master)], LOCAL));
            let links = ranked(vec![route.clone()]).await.unwrap();
            assert_eq!(links.len(), 1);
            println!(
                "Loopback only, median of three QUIC probes: {} microseconds",
                links[0].latency.as_micros()
            );
            assert!(UdpSocket::bind(game).await.is_ok());
            let active = activate_best(links, true).await.unwrap();
            let (data, source) = recv(&master).await;
            assert_eq!(source, game.into());
            assert_eq!(data, HEARTBEAT);
            assert!(activate_best(ranked(vec![route]).await.unwrap(), true).await.is_err());
            assert_eq!(active.route.public(), game);
            worker.abort();
        });
    }

    #[test]
    fn fastest_available_when_first_game_port_is_busy() {
        runtime().unwrap().block_on(async {
            let occupied = UdpSocket::bind((LOCAL, 0)).await.unwrap();
            let free = local(&UdpSocket::bind((LOCAL, 0)).await.unwrap());
            let mut links = Vec::new();
            for game in [local(&occupied), free] {
                let mut gateway = Gateway::generate(SocketAddrV4::new(LOCAL, 0), game.port()).unwrap();
                let ep = gateway.listen(LOCAL).unwrap();
                gateway.route.endpoint.set_port(ep.local_addr().unwrap().port());
                let route = gateway.route;
                tokio::spawn(listen(ep, route.clone(), vec![], LOCAL));
                links.push(fastest(vec![route]).await.unwrap());
            }
            let link = activate_best(links, false).await.unwrap();
            assert_eq!(link.route.public(), free);
        });
    }

    /// Exercise an already-running local BOIII server. Never binds a public
    /// interface for gameplay, talks to a master or starts any game process.
    #[test]
    #[ignore = "needs BSM_TEST_GAME_PORT on loopback"]
    fn live_local_game_through_community_gateway() {
        runtime().unwrap().block_on(async {
            let setting = |key: &str| std::env::var(key).ok().and_then(|v| v.parse::<u16>().ok());
            let port = setting("BSM_TEST_GAME_PORT").expect("set BSM_TEST_GAME_PORT");
            let proxy = setting("BSM_TEST_PROXY_PORT").unwrap_or(49764);
            assert!(port >= 1024 && proxy >= 1024 && port != proxy);
            let (gateway, mut node) = Gateway::community(SocketAddrV4::new(LOCAL, 0), proxy).unwrap();
            let ep = gateway.listen(LOCAL).unwrap();
            node.endpoint.set_port(ep.local_addr().unwrap().port());
            let worker = tokio::spawn(listen(ep, gateway.route, vec![], LOCAL));
            let active =
                activate_best(ranked(vec![node.route().unwrap()]).await.unwrap(), false).await.unwrap();
            let session = tokio::spawn(async move { active.forward(port).await });
            let mut identity = None;
            for (n, dest) in [port, proxy, proxy].into_iter().enumerate() {
                let client = UdpSocket::bind((LOCAL, 0)).await.unwrap();
                let stamp =
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
                let nonce = format!("bsm{stamp:x}{n}");
                let mut request = vec![255; 4];
                request.extend_from_slice(format!("getInfo {nonce}").as_bytes());
                let start = Instant::now();
                client.send_to(&request, (LOCAL, dest)).await.unwrap();
                let (data, source) = recv(&client).await;
                assert_eq!(source, SocketAddrV4::new(LOCAL, dest).into());
                assert!(data.starts_with(b"\xff\xff\xff\xffinfoResponse"));
                let text = String::from_utf8_lossy(&data);
                let mut fields = text.split('\\').skip(1);
                let mut info = HashMap::new();
                while let (Some(k), Some(v)) = (fields.next(), fields.next()) {
                    info.insert(k, v.trim());
                }
                assert_eq!(info.get("challenge"), Some(&nonce.as_str()));
                let id = (info["xuid"].to_owned(), info["mapname"].to_owned(), info["hostname"].to_owned());
                assert!(u64::from_str_radix(&id.0, 16).is_ok_and(|x| x != 0));
                assert!(identity.get_or_insert_with(|| id.clone()) == &id, "wrong server returned");
                println!(
                    "{} query {n}: challenge and server identity verified in {} us",
                    if n == 0 { "Direct" } else { "Loopback QUIC" },
                    start.elapsed().as_micros()
                );
            }
            let seconds = setting("BSM_TEST_HOLD_SECONDS").unwrap_or(0).min(600);
            if seconds > 0 {
                println!("Local test ready on 127.0.0.1:{proxy} for {seconds}s");
                tokio::time::sleep(Duration::from_secs(seconds.into())).await;
                assert!(!session.is_finished());
            }
            session.abort();
            worker.abort();
        });
    }

    #[test]
    fn local_master_two_players_and_private_shutdown() {
        runtime().unwrap().block_on(async {
            let master = UdpSocket::bind((LOCAL, 0)).await.unwrap();
            let server = UdpSocket::bind((LOCAL, 0)).await.unwrap();
            let game = local(&UdpSocket::bind((LOCAL, 0)).await.unwrap());
            let mut gateway = Gateway::generate(SocketAddrV4::new(LOCAL, 0), game.port()).unwrap();
            let ep = gateway.listen(LOCAL).unwrap();
            gateway.route.endpoint.set_port(ep.local_addr().unwrap().port());
            let route = gateway.route;
            let worker = tokio::spawn(listen(ep, route.clone(), vec![local(&master)], LOCAL));
            let mut wrong = route.clone();
            wrong.token[0] ^= 1;
            assert!(fastest(vec![wrong]).await.is_err());
            let mut link = fastest(vec![route.clone()]).await.unwrap();
            assert!(UdpSocket::bind(game).await.is_ok(), "a probe must not publish");
            link.activate(true).await.unwrap();
            let (packet, source) = recv(&master).await;
            assert_eq!(packet, HEARTBEAT);
            assert_eq!(source, game.into());
            let port = local(&server).port();
            let session = tokio::spawn(async move { link.forward(port).await });
            let mut addresses = vec![];
            let mut players = vec![];
            for n in [32, 1460] {
                let player = UdpSocket::bind((LOCAL, 0)).await.unwrap();
                player.send_to(b"\xff\xff\xff\xffrcon test", game).await.unwrap();
                let query = b"\xff\xff\xff\xffgetInfo sample";
                player.send_to(query, game).await.unwrap();
                let (request, peer) = recv(&server).await;
                assert_eq!(request, query);
                assert!(!addresses.contains(&peer));
                addresses.push(peer);
                let response = vec![42; n];
                server.send_to(&response, peer).await.unwrap();
                assert_eq!(recv(&player).await, (response.clone(), source));
                player.send_to(&response, game).await.unwrap();
                assert_eq!(recv(&server).await, (response, peer));
                players.push(player);
            }
            session.abort();
            let _ = session.await;
            timeout(Duration::from_secs(3), async {
                while UdpSocket::bind(game).await.is_err() {
                    tokio::time::sleep(Duration::from_millis(30)).await;
                }
            })
            .await
            .expect("game socket released");
            let private = activate_best(ranked(vec![route]).await.unwrap(), false).await.unwrap();
            assert_eq!(private.route.public(), game);
            assert!(timeout(Duration::from_millis(150), master.recv(&mut [0; 100])).await.is_err());
            worker.abort();
        });
    }
}
