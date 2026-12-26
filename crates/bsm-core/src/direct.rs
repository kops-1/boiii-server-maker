//! The direct line: a way in for friends where no port can be opened, as on
//! 4G/5G, where the provider shares one internet address between customers.
//!
//! Such a network lets a packet in only from an address that this PC has just
//! sent one to. So both sides have to send at the same time, and each has to
//! know the address of the other. BOIII has a meeting point for that, its
//! master server: a player who opens the party to friends signs in there with
//! a friend code, and it introduces whoever wants to join. A dedicated server
//! does not sign in (`nat.cpp` of BOIII), so this program does it for the
//! server, with a friend code of the server's own. Friends need nothing but
//! BOIII, and the game's data goes straight from their PC to this one: no
//! detour through somebody else's computer, so the ping is as low as it gets.
//!
//! The part that receives the players ([`Line`]) runs in the helper that stays
//! with the server (see [`crate::server`]), so it goes on with this program
//! closed. Two files in the data folder connect it with the rest: [`Order`]
//! says what to do, [`Now`] how it goes.

use crate::router;
use crate::server::{self, Env};
use crate::settings::Settings;
use crate::{fsutil, net, netcheck, rcon, trial};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How often a server signs in; the same as a player's BOIII. It also keeps
/// the provider from giving the port to somebody else.
const SIGN_IN: Duration = Duration::from_secs(5);
/// Without an answer for this long, the meeting point is out of reach.
const SILENCE: Duration = Duration::from_secs(30);
/// How often, and for how long, a friend who wants to join is sent a packet.
const KNOCK: Duration = Duration::from_millis(250);
const KNOCKING: Duration = Duration::from_secs(12);
/// Friends' addresses to try at the same time. Each has one or two.
const MOST_KNOCKS: usize = 16;
/// Players and those who ask about the server, at the same time.
const MOST_PLAYERS: usize = 64;
/// How often, and for how long, the way of a friend who was let in is kept open
/// while nothing else goes through it: a download can lie between the first
/// try and the game.
const REMIND: Duration = Duration::from_secs(15);
const REMINDING: Duration = Duration::from_secs(60 * 60);
/// After that long without a word from either side, somebody is gone.
const GONE: Duration = Duration::from_secs(60);
/// How often the order is read again, and who is gone is forgotten.
const LOOK: Duration = Duration::from_secs(1);
/// How long to wait for the answer whether the port is the same for everybody.
const COMPARING: Duration = Duration::from_secs(3);
/// How often the state is written again, and when it is too old to be true:
/// the helper that wrote it may have been ended.
const WRITE_AGAIN: Duration = Duration::from_secs(10);
const TOO_OLD: u64 = 40;
/// How long [`open`] waits for all of that.
const OPENING: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 15 });
/// An invitation that nobody could send in this time is not sent any more.
const FRESH: u64 = 60;
const MOST_INVITED: usize = 50;

/// They say from which address and port a packet reached them.
const MIRRORS: [&str; 2] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302"];
const STUN_MARK: [u8; 4] = [0x21, 0x12, 0xA4, 0x42];

/// Tests use a stand-in for the meeting point: `BSM_MASTER_ADDRESS`.
fn stand_in() -> Option<SocketAddrV4> {
    std::env::var("BSM_MASTER_ADDRESS").ok()?.parse().ok()
}

// ----------------------------------------------------------------------------
// What the other programs see of it.

/// `direct.json`: what the helper is to do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Order {
    /// The server's friend code. It stays the same, so friends add it once.
    code: u64,
    open: bool,
    /// The server's name, for the invitation.
    name: String,
    /// Friend codes of players to invite, and when that was asked for.
    invite: Vec<u64>,
    invited_at: u64,
}

/// `direct-state.json`: how it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Now {
    /// This PC as the meeting point sees it. None: it does not answer (yet).
    address: Option<String>,
    /// Observers reported different mappings. A reachable peer can still
    /// answer the packet from the host at its actual source port.
    varies: bool,
    /// When this was written, in seconds since 1970.
    at: u64,
}

fn order_file(data_dir: &Path) -> PathBuf {
    data_dir.join("direct.json")
}

fn state_file(data_dir: &Path) -> PathBuf {
    data_dir.join("direct-state.json")
}

fn load_order(data_dir: &Path) -> Order {
    fsutil::load_json(&order_file(data_dir))
}

/// None: the file cannot be read right now. That is no order to stop, which
/// would throw everybody out of the game.
fn look_at_order(data_dir: &Path) -> Option<Order> {
    match fsutil::read(&order_file(data_dir)) {
        Ok(text) => serde_json::from_slice(&text).ok(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Some(Order::default()),
        Err(_) => None,
    }
}

fn store<T: Serialize>(path: &Path, what: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(what).map_err(|e| e.to_string())?;
    fsutil::write_whole(path, &text).map_err(|e| e.to_string())
}

fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Twelve digits: short enough to read out, and nobody finds it by trying.
/// BOIII's own codes are much longer, so it is not the one of a player.
fn new_code() -> Result<u64, String> {
    const FIRST: u64 = 100_000_000_000;
    let random = u128::from_le_bytes(rcon::random().map_err(|e| e.to_string())?);
    Ok(FIRST + (random % u128::from(9 * FIRST)) as u64)
}

/// The friend code in the "address" of a server that is open this way.
pub fn code_in(address: &str) -> Option<&str> {
    (address.len() == 12 && address.bytes().all(|b| b.is_ascii_digit())).then_some(address)
}

/// Opens the line for the running server and returns its friend code. An error
/// says why friends cannot get in this way either; then nothing stays open.
pub fn open(env: &Env, log: &dyn Fn(&str)) -> Result<String, String> {
    let code = request(env, log)?;
    wait_until_known(env, code).map_err(|problem| {
        close(&env.data_dir);
        problem.into()
    })
}

/// Waits until friends can use the code. An error says why they cannot; the
/// helper goes on trying as long as the line is not closed.
pub(crate) fn wait_until_known(env: &Env, code: u64) -> Result<String, &'static str> {
    let deadline = Instant::now() + trial::time(OPENING);
    let state = loop {
        let state = state(&env.data_dir);
        if state.as_ref().is_some_and(|now| now.address.is_some()) || Instant::now() >= deadline {
            break state;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    registration(state, code)
}

/// Start the friend registration independently of BOIII's native heartbeat.
pub(crate) fn request(env: &Env, log: &dyn Fn(&str)) -> Result<u64, String> {
    if router::is_trial() && stand_in().is_none() {
        return Err("This is a trial, so BOIII's meeting point was not asked.".into());
    }
    log("No port can be opened from here. Asking BOIII's master server to bring friends and the server together...");
    let mut order: Order = fsutil::load_to_change(&order_file(&env.data_dir)).map_err(|e| e.to_string())?;
    if order.code == 0 {
        order.code = new_code()?;
    }
    order.open = true;
    order.name = env.settings.server_name.clone();
    if load_order(&env.data_dir).open && is_known(&env.data_dir) {
        // It is open already, and friends may be playing.
        store(&order_file(&env.data_dir), &order)?;
        return Ok(order.code);
    }
    let _ = std::fs::remove_file(state_file(&env.data_dir));
    store(&order_file(&env.data_dir), &order)?;

    Ok(order.code)
}

/// BOIII 3.1 receive_punch replies to the sender of the authenticated
/// introduction. Its source can differ from the address seen by the master.
fn registration(state: Option<Now>, code: u64) -> Result<String, &'static str> {
    let problem = match state {
        Some(Now { address: Some(_), .. }) => return Ok(code.to_string()),
        Some(_) => {
            "A direct line to friends was not possible either: BOIII's master server, where they meet, did not \
             answer. Try again later."
        }
        None => {
            "For a direct line to friends, the server has to be started again: stop it, then press Go public. It \
             was started by an older version of this program."
        }
    };
    Err(problem)
}

pub(crate) fn mapping_varies(data_dir: &Path) -> bool {
    fresh(data_dir).is_some_and(|now| now.varies)
}

fn state(data_dir: &Path) -> Option<Now> {
    serde_json::from_slice(&fsutil::read(&state_file(data_dir)).ok()?).ok()
}

/// The same, unless it is from a helper that does not run any more.
fn fresh(data_dir: &Path) -> Option<Now> {
    state(data_dir).filter(|now| seconds().abs_diff(now.at) <= TOO_OLD)
}

/// The server's friend code, also while the line is closed.
pub(crate) fn code(data_dir: &Path) -> Option<String> {
    Some(load_order(data_dir).code).filter(|code| *code != 0).map(|code| code.to_string())
}

/// The master sees the carrier's UDP address. The game has a separate socket,
/// so the port observed here is never used for the Internet list.
pub(crate) fn public_ip(data_dir: &Path) -> Option<Ipv4Addr> {
    let address: SocketAddrV4 = fresh(data_dir)?.address?.parse().ok()?;
    router::is_internet_address(*address.ip()).then_some(*address.ip())
}

/// Whether BOIII's master server answers, so that friends find the server.
pub fn is_known(data_dir: &Path) -> bool {
    fresh(data_dir).is_some_and(|now| now.address.is_some())
}

/// Friends cannot join this way any more. The code stays for the next time.
pub fn close(data_dir: &Path) {
    let order = load_order(data_dir);
    if order.open {
        let _ = store(&order_file(data_dir), &Order { open: false, invite: Vec::new(), ..order });
    }
}

/// The server's name as friends see it in their list.
pub fn name_for_friends(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(32).collect();
    if name.trim().is_empty() {
        "Server".into()
    } else {
        name.trim().into()
    }
}

/// The invite: what a friend does with the code.
pub fn how_to_join(code: &str, password: &str) -> String {
    let mut text = format!(
        "Friend code {code}: add it in BOIII's launcher (Friends > Add Friend), then join in the game under \
         Social > Friends."
    );
    if !password.is_empty() {
        text.push_str(&format!(
            " Before that, paste this into the game console (the key below Esc, ~): password {password}"
        ));
    }
    text
}

/// The friends in BOIII on this PC, by their codes.
fn friends(env: &Env) -> Vec<u64> {
    #[derive(Deserialize)]
    struct Friend {
        steam_id: serde_json::Value,
    }
    let Some(game) = &env.game_dir else { return Vec::new() };
    let file = game.join("boiii_players").join("user").join("friends.json");
    let friends: Vec<Friend> =
        fsutil::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
    let code = |friend: &Friend| match &friend.steam_id {
        serde_json::Value::String(code) => code.parse().ok(),
        code => code.as_u64(),
    };
    friends.iter().filter_map(code).filter(|code| *code != 0).take(MOST_INVITED).collect()
}

/// Invites the user's friends in BOIII: whoever is in the game sees a message,
/// and gets the server into the own list of friends. Returns how many.
pub fn invite_friends(env: &Env) -> Result<usize, String> {
    let mut order: Order = fsutil::load_to_change(&order_file(&env.data_dir)).map_err(|e| e.to_string())?;
    if !order.open {
        return Err("The server has no friend code at the moment. Press Go public first.".into());
    }
    order.invite = friends(env);
    order.invited_at = seconds();
    let count = order.invite.len();
    if count > 0 {
        store(&order_file(&env.data_dir), &order)?;
    }
    Ok(count)
}

// ----------------------------------------------------------------------------
// The helper's part.

/// Follows the order in the data folder for as long as the helper runs.
pub(crate) fn follow(data_dir: &Path) {
    loop {
        if load_order(data_dir).open {
            let _ = store(&state_file(data_dir), &Now::default());
            if let Ok(line) = Line::open(data_dir) {
                line.serve();
            }
        }
        std::thread::sleep(LOOK);
    }
}

/// Where the server is on this PC. The game may have taken its usual port.
fn server_port(data_dir: &Path) -> Option<u16> {
    // The settings do not matter for this.
    let env = Env::new(Settings::default(), data_dir.to_path_buf(), Vec::new());
    server::load_run(&env).map(|run| run.port)
}

/// Lets friends in at one port and passes their packets on to the server.
///
/// One thread, the [`Door`], does nothing but that. Files and names on the
/// internet can take their time, so another one looks after them: nobody in
/// the game shall wait for a slow disk.
struct Line {
    data_dir: PathBuf,
    outside: Arc<UdpSocket>,
    /// With a stand-in, everybody is on this PC.
    trial: Option<SocketAddrV4>,
    /// Who comes with it knows the code. A new one each time.
    token: String,
    /// Marks the question to the [`MIRRORS`], and so the answer.
    question: [u8; 12],
    known: Mutex<Known>,
    wake: Condvar,
    open: AtomicBool,
}

/// What both threads need.
#[derive(Default)]
struct Known {
    /// The server's port on this PC.
    server: u16,
    meeting: Vec<SocketAddrV4>,
    /// When the meeting point last answered.
    heard: Option<Instant>,
    /// This PC as the meeting point sees it, and as somebody else does.
    seen: Option<SocketAddrV4>,
    mirrored: Option<SocketAddrV4>,
    /// Friends on their way in, and until when they are sent a packet.
    knocks: Vec<Knock>,
    lobby_replies: Vec<LobbyReply>,
}

/// BOIII sends one lobbyJoin and waits four seconds. Resend only to a
/// token-verified requester, until its first game query or the retry limit.
struct LobbyReply {
    peer: SocketAddrV4,
    started: Instant,
    remaining: u8,
}

impl LobbyReply {
    fn next(&self) -> Instant {
        self.started + Duration::from_millis(if self.remaining == 2 { 250 } else { 750 })
    }
}

struct Knock {
    peer: SocketAddrV4,
    next: Instant,
    until: Instant,
}

impl Known {
    fn lobby_requested(&mut self, peer: SocketAddrV4, now: Instant) {
        self.knocks.retain(|p| p.peer != peer);
        if self.lobby_replies.len() < MOST_PLAYERS && !self.lobby_replies.iter().any(|r| r.peer == peer) {
            self.lobby_replies.push(LobbyReply { peer, started: now, remaining: 2 });
        }
    }

    fn lobby_due(&mut self, now: Instant) -> Vec<SocketAddrV4> {
        let mut due = Vec::new();
        self.lobby_replies.retain_mut(|reply| {
            let age = now.saturating_duration_since(reply.started);
            if age >= Duration::from_secs(3) {
                return false;
            }
            if now >= reply.next() {
                due.push(reply.peer);
                // Do not send a burst after a late wake-up.
                if age >= Duration::from_millis(750) {
                    return false;
                }
                reply.remaining -= 1;
            }
            reply.remaining > 0
        });
        due
    }

    fn introduce(&mut self, peer: SocketAddrV4, now: Instant) {
        if let Some(probe) = self.knocks.iter_mut().find(|p| p.peer == peer) {
            probe.until = now + KNOCKING;
        } else if self.knocks.len() < MOST_KNOCKS {
            // On a shared public IP a packet arriving before the other side
            // starts punching can lose the entire hairpin exchange. Give
            // the joiner a short head start without delaying LAN or WAN peers.
            let shared =
                self.seen.is_some_and(|a| a.ip() == peer.ip()) && router::is_internet_address(*peer.ip());
            let delay = if shared { Duration::from_millis(12) } else { Duration::ZERO };
            self.knocks.push(Knock { peer, next: now + delay, until: now + KNOCKING });
        }
    }

    fn due(&mut self, now: Instant) -> Vec<SocketAddrV4> {
        self.knocks.retain(|p| now < p.until);
        self.knocks
            .iter_mut()
            .filter(|p| p.next <= now)
            .map(|p| {
                p.next = now + KNOCK;
                p.peer
            })
            .collect()
    }
}

impl Line {
    fn open(data_dir: &Path) -> io::Result<Line> {
        let outside = UdpSocket::bind((crate::net::everywhere(), 0))?;
        // A packet ends the wait at once. Only the end of the line waits for it.
        outside.set_read_timeout(Some(Duration::from_millis(500)))?;
        let random = || rcon::random().map_err(io::Error::other);
        let mut question = [0; 12];
        question.copy_from_slice(&random()?[..12]);
        Ok(Line {
            data_dir: data_dir.to_path_buf(),
            outside: Arc::new(outside),
            trial: stand_in(),
            token: random()?[..8].iter().map(|b| format!("{b:02x}")).collect(),
            question,
            wake: Condvar::new(),
            known: Mutex::new(Known { server: server_port(data_dir).unwrap_or(0), ..Known::default() }),
            open: AtomicBool::new(true),
        })
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Until the order is taken back.
    fn serve(&self) {
        std::thread::scope(|scope| {
            scope.spawn(|| Door { line: self, welcome: HashMap::new(), players: HashMap::new() }.keep());
            self.look_after();
            self.open.store(false, Ordering::Relaxed);
        });
    }

    fn say(&self, to: SocketAddrV4, command: &str, words: &str) {
        let _ = self.outside.send_to(&message(command, words), to);
    }

    /// All that goes out by itself.
    fn look_after(&self) {
        let opened = Instant::now();
        let mut order = look_at_order(&self.data_dir).unwrap_or_else(|| load_order(&self.data_dir));
        let mut told = Now::default();
        let (mut looked, mut signed_in) = (opened, None::<Instant>);
        let (mut written, mut asked) = (None::<Instant>, None::<Instant>);
        while order.open {
            let now = Instant::now();
            if signed_in.is_none_or(|last| now - last >= SIGN_IN) {
                self.sign_in(order.code);
                signed_in = Some(now);
            }
            // A question can get lost on its way.
            if opened.elapsed() < COMPARING
                && asked.is_none_or(|last| now - last >= LOOK)
                && self.known().mirrored.is_none()
            {
                self.compare();
                asked = Some(now);
            }
            self.knock();
            let state = self.state(opened, &told);
            let look = now - looked >= LOOK;
            let old = written.is_none_or(|last| now - last >= WRITE_AGAIN);
            let news = state != told || old || (look && !state_file(&self.data_dir).exists());
            if news && store(&state_file(&self.data_dir), &Now { at: seconds(), ..state.clone() }).is_ok() {
                (told, written) = (state, Some(now));
            }
            if look {
                looked = now;
                let port = server_port(&self.data_dir);
                let mut known = self.known();
                known.server = port.unwrap_or(known.server);
                drop(known);
                if let Some(next) = look_at_order(&self.data_dir) {
                    if next.invited_at != order.invited_at {
                        self.invite(&next);
                    }
                    order = next;
                }
            }
            // Only the maintenance thread waits. Keep answering game packets
            // on the receiver while waiting for the first scheduled probe.
            let known = self.known();
            let next = known
                .knocks
                .iter()
                .map(|p| p.next)
                .chain(known.lobby_replies.iter().map(LobbyReply::next))
                .min();
            let wait = next.map_or(KNOCK, |at| at.saturating_duration_since(Instant::now()).min(KNOCK));
            drop(self.wake.wait_timeout(known, wait).unwrap_or_else(PoisonError::into_inner));
        }
    }

    fn sign_in(&self, code: u64) {
        let silent = self.known().heard.is_none_or(|heard| heard.elapsed() > SILENCE);
        if silent {
            // This can take seconds.
            let meeting = meeting_point(self.trial);
            if !meeting.is_empty() {
                self.known().meeting = meeting;
            }
        }
        // A friend in the same home network gets in there.
        let port = self.outside.local_addr().map_or(0, |a| a.port());
        let here = net::default_local_ip().map(|ip| format!(" {ip}:{port}")).unwrap_or_default();
        let (meeting, token) = (self.known().meeting.clone(), &self.token);
        for to in meeting {
            self.say(to, "privRegister", &format!("{token}{here}"));
            self.say(to, "friendPublish", &format!("1 {code} {token}{here}"));
        }
    }

    fn knock(&self) {
        let (friends, retries) = {
            let mut known = self.known();
            let now = Instant::now();
            (known.due(now), known.lobby_due(now))
        };
        for peer in retries {
            self.say(peer, "lobbyGame", &self.token);
        }
        for friend in friends {
            self.say(friend, "punch", &self.token);
        }
    }

    fn invite(&self, order: &Order) {
        if seconds().saturating_sub(order.invited_at) >= FRESH {
            return;
        }
        let meeting = self.known().meeting.clone();
        for friend in &order.invite {
            let words = format!("1 {friend} {} {}", order.code, name_for_friends(&order.name));
            for to in &meeting {
                self.say(*to, "friendInvite", &words);
            }
        }
    }

    /// Asks somebody else as well from where this PC is seen.
    fn compare(&self) {
        if self.trial.is_some() {
            return;
        }
        let mut question = vec![0, 1, 0, 0];
        question.extend(STUN_MARK);
        question.extend(self.question);
        for mirror in MIRRORS.iter().filter_map(|mirror| resolve(mirror)) {
            let _ = self.outside.send_to(&question, mirror);
        }
    }

    fn state(&self, opened: Instant, told: &Now) -> Now {
        let known = self.known();
        let heard = known.heard.is_some_and(|heard| heard.elapsed() < SILENCE);
        let compared = known.mirrored.is_some() || self.trial.is_some() || opened.elapsed() > COMPARING;
        let seen = known.seen.filter(|_| heard && compared);
        let varies = match (seen, known.mirrored) {
            // The provider may move this PC to another address later on.
            (Some(_), _) if told.address.is_some() => told.varies,
            (Some(seen), Some(mirrored)) => seen != mirrored,
            _ => false,
        };
        Now { address: seen.map(|address| address.to_string()), varies, at: 0 }
    }
}

/// A friend's way to the server: a socket of its own, so that the server can
/// tell the players apart.
struct Player {
    inside: Arc<UdpSocket>,
    /// When either side last said something.
    heard: Arc<Mutex<Instant>>,
}

impl Player {
    fn silent_for(&self) -> Duration {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner).elapsed()
    }
}

fn heard_now(heard: &Mutex<Instant>) {
    *heard.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
}

/// When a friend last showed the token, and was last sent a packet.
struct Welcome {
    since: Instant,
    reminded: Instant,
}

/// Takes in what comes from outside.
struct Door<'a> {
    line: &'a Line,
    /// They came with the token. Nobody else gets through to the server.
    welcome: HashMap<SocketAddrV4, Welcome>,
    players: HashMap<SocketAddrV4, Player>,
}

impl Door<'_> {
    fn keep(mut self) {
        let mut packet = vec![0u8; 65536];
        let mut looked = Instant::now();
        while self.line.open.load(Ordering::Relaxed) {
            match self.line.outside.recv_from(&mut packet) {
                Ok((n, SocketAddr::V4(from))) => self.take(from, &packet[..n]),
                Ok(_) => {}
                Err(e) if is_wait(&e) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
            if looked.elapsed() >= LOOK {
                looked = Instant::now();
                self.players.retain(|_, player| player.silent_for() < GONE);
                self.remind();
            }
        }
    }

    /// Networks forget a way that nobody uses, often after half a minute. A
    /// friend who downloads the map meanwhile comes back without a new
    /// introduction. BOIII ignores the packet, or acknowledges it.
    fn remind(&mut self) {
        for (friend, welcome) in &mut self.welcome {
            if welcome.since.elapsed() < REMINDING && welcome.reminded.elapsed() >= REMIND {
                welcome.reminded = Instant::now();
                self.line.say(*friend, "punch", &self.line.token);
            }
        }
    }

    fn take(&mut self, from: SocketAddrV4, packet: &[u8]) {
        if self.line.known().meeting.contains(&from) {
            if let Some((command, words)) = read_message(packet) {
                self.take_from_the_meeting(&command, &words);
            }
            return;
        }
        if let Some(seen) = mirrored(packet, &self.line.question) {
            self.line.known().mirrored = Some(seen);
            return;
        }
        if let Some((command, words)) = read_message(packet) {
            let token = &self.line.token;
            let knows_the_token = words.first() == Some(token);
            let answer = match command.as_str() {
                "punch" if knows_the_token => Some("punchAck"),
                "punchack" if knows_the_token => None,
                // "Connect to where this comes from."
                "lobbyjoin" if knows_the_token => {
                    self.line.known().lobby_requested(from, Instant::now());
                    self.line.wake.notify_one();
                    Some("lobbyGame")
                }
                "getinfo" if self.welcome.contains_key(&from) => {
                    self.line.known().lobby_replies.retain(|r| r.peer != from);
                    return self.pass_on(from, packet);
                }
                "punch" | "punchack" => return,
                _ => return self.pass_on(from, packet),
            };
            if let Some(answer) = answer {
                self.line.say(from, answer, token);
            }
            return self.welcome(from);
        }
        self.pass_on(from, packet);
    }

    fn take_from_the_meeting(&mut self, command: &str, words: &[String]) {
        let line = self.line;
        let mut known = line.known();
        known.heard = Some(Instant::now());
        match command {
            "privregisterack" => {
                known.seen = words.first().and_then(|address| address.parse().ok()).or(known.seen);
            }
            "privpeer" if words.first() == Some(&line.token) => {
                let now = Instant::now();
                for friend in words[1..].iter().filter_map(|address| address.parse().ok()) {
                    if can_be_a_friend(friend, line.trial.is_some()) {
                        known.introduce(friend, now);
                    }
                }
                drop(known);
                line.knock();
                line.wake.notify_one();
            }
            _ => {}
        }
    }

    fn welcome(&mut self, friend: SocketAddrV4) {
        if self.welcome.len() >= 4 * MOST_PLAYERS {
            let players = &self.players;
            self.welcome.retain(|friend, _| players.contains_key(friend));
        }
        let now = Instant::now();
        // An acknowledged reminder does not make the hour longer.
        self.welcome.entry(friend).or_insert(Welcome { since: now, reminded: now });
    }

    fn pass_on(&mut self, from: SocketAddrV4, packet: &[u8]) {
        if !self.welcome.contains_key(&from) {
            return;
        }
        if !self.players.contains_key(&from) {
            if self.players.len() >= MOST_PLAYERS {
                return;
            }
            let heard = Arc::new(Mutex::new(Instant::now()));
            let Ok(inside) = self.way_in(from, Arc::clone(&heard)) else { return };
            self.players.insert(from, Player { inside, heard });
        }
        if let Some(player) = self.players.get(&from) {
            heard_now(&player.heard);
            if let Some(welcome) = self.welcome.get_mut(&from) {
                welcome.since = Instant::now();
            }
            let server = self.line.known().server;
            let _ = player.inside.send_to(packet, (Ipv4Addr::LOCALHOST, server));
        }
    }

    /// Makes the way for a friend, and sends back what the server answers.
    fn way_in(&self, friend: SocketAddrV4, heard: Arc<Mutex<Instant>>) -> io::Result<Arc<UdpSocket>> {
        let inside = Arc::new(UdpSocket::bind((address_inside(*friend.ip()), 0))?);
        inside.set_read_timeout(Some(Duration::from_secs(1)))?;
        let (from, outside) = (Arc::clone(&inside), Arc::clone(&self.line.outside));
        std::thread::Builder::new().name("direct line".into()).spawn(move || {
            let mut packet = vec![0u8; 65536];
            // The other one is gone when the player is.
            while Arc::strong_count(&from) > 1 {
                match from.recv_from(&mut packet) {
                    Ok((n, sender)) if sender.ip().is_loopback() => {
                        heard_now(&heard);
                        let _ = outside.send_to(&packet[..n], friend);
                    }
                    Ok(_) => {}
                    Err(e) if is_wait(&e) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        })?;
        Ok(inside)
    }
}

/// An address that a player's BOIII may have.
fn can_be_a_friend(address: SocketAddrV4, trial: bool) -> bool {
    let first = address.ip().octets()[0];
    address.port() >= 1024 && first != 0 && first < 224 && (!address.ip().is_loopback() || trial)
}

/// Nothing came in time, or Windows says that somebody is not there any more.
fn is_wait(e: &io::Error) -> bool {
    use io::ErrorKind::{ConnectionReset, TimedOut, WouldBlock};
    matches!(e.kind(), WouldBlock | TimedOut | ConnectionReset)
}

fn resolve(host: &str) -> Option<SocketAddrV4> {
    host.to_socket_addrs().ok()?.find_map(|address| match address {
        SocketAddr::V4(address) => Some(address),
        SocketAddr::V6(_) => None,
    })
}

/// Its names can lead to the same machine, which is asked once then.
fn meeting_point(trial: Option<SocketAddrV4>) -> Vec<SocketAddrV4> {
    if let Some(trial) = trial {
        return vec![trial];
    }
    let hosts = netcheck::MASTER_HOSTS.iter();
    let mut all: Vec<_> =
        hosts.filter_map(|host| resolve(&format!("{host}:{}", netcheck::MASTER_PORT))).collect();
    all.sort();
    all.dedup();
    all
}

/// The address that the server sees for a friend: one on this PC, but the same
/// for the same friend and another for each. BOIII stops listening to an
/// address after five tries in ten seconds, which must not hit all of them.
fn address_inside(friend: Ipv4Addr) -> Ipv4Addr {
    let [a, b, c, d] = friend.octets();
    Ipv4Addr::new(127, 1 + (a ^ b) % 254, c, 1 + d % 254)
}

/// Messages that belong to no game: four full bytes, a word, and the rest.
fn message(command: &str, words: &str) -> Vec<u8> {
    let mut packet = vec![0xFF; 4];
    packet.extend(format!("{command} {words}").as_bytes());
    packet
}

/// The word in small letters, and what follows it.
fn read_message(packet: &[u8]) -> Option<(String, Vec<String>)> {
    let text = packet.strip_prefix(&[0xFF; 4])?;
    // A message for this program is short; the rest is for the server.
    let text = String::from_utf8_lossy(&text[..text.len().min(1024)]);
    let mut words = text.split(|c: char| c.is_whitespace() || c == '\0').filter(|w| !w.is_empty());
    let command = words.next()?.to_ascii_lowercase();
    Some((command, words.map(str::to_string).collect()))
}

/// The address in the answer to a question of [`Line::compare`] (STUN, RFC 8489).
fn mirrored(packet: &[u8], question: &[u8; 12]) -> Option<SocketAddrV4> {
    const ANSWER: [u8; 2] = [1, 1];
    const XOR_ADDRESS: [u8; 2] = [0, 0x20];
    const IPV4: u8 = 1;
    if packet.get(..2)? != ANSWER || packet.get(4..8)? != STUN_MARK || packet.get(8..20)? != question {
        return None;
    }
    let mut rest = packet.get(20..)?;
    loop {
        let length = usize::from(u16::from_be_bytes([*rest.get(2)?, *rest.get(3)?]));
        let value = rest.get(4..4 + length)?;
        if rest[..2] == XOR_ADDRESS && length >= 8 && value[1] == IPV4 {
            let port = u16::from_be_bytes([value[2] ^ STUN_MARK[0], value[3] ^ STUN_MARK[1]]);
            let ip: [u8; 4] = std::array::from_fn(|i| value[4 + i] ^ STUN_MARK[i]);
            return Some(SocketAddrV4::new(ip.into(), port));
        }
        rest = rest.get(4 + length.next_multiple_of(4)..)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Far longer than an answer takes on a busy PC.
    const PATIENCE: Duration = Duration::from_secs(60);

    fn socket() -> UdpSocket {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        socket
    }

    fn address(socket: &UdpSocket) -> SocketAddrV4 {
        match socket.local_addr().unwrap() {
            SocketAddr::V4(address) => address,
            SocketAddr::V6(_) => unreachable!(),
        }
    }

    /// The next message that starts with this word, and who sent it.
    fn wait_for(socket: &UdpSocket, command: &str) -> (Vec<String>, SocketAddr) {
        let mut packet = [0u8; 2048];
        loop {
            let (n, from) = socket.recv_from(&mut packet).unwrap_or_else(|e| panic!("no {command}: {e}"));
            match read_message(&packet[..n]) {
                Some((what, words)) if what == command => return (words, from),
                _ => {}
            }
        }
    }

    fn hears_nothing(socket: &UdpSocket) -> bool {
        socket.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
        let silent = socket.recv_from(&mut [0u8; 2048]).is_err();
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        silent
    }

    /// A line to `server`, with a stand-in for the meeting point.
    fn line(data_dir: &Path, server: &UdpSocket, meeting: &UdpSocket) -> Line {
        let order = Order { code: 123_456_789_012, open: true, name: "hunters".into(), ..Order::default() };
        store(&order_file(data_dir), &order).unwrap();
        let mut line = Line::open(data_dir).unwrap();
        line.trial = Some(address(meeting));
        line.known().server = address(server).port();
        line
    }

    #[test]
    fn only_shared_ip_waits_and_duplicate_introductions_do_not_reset_timing() {
        let now = Instant::now();
        let mut known = Known { seen: Some("51.235.8.110:4000".parse().unwrap()), ..Default::default() };
        let shared = "51.235.8.110:5000".parse().unwrap();
        let remote = "51.235.8.111:5000".parse().unwrap();
        let lan = "192.168.1.2:5000".parse().unwrap();
        for address in [shared, remote, lan] {
            known.introduce(address, now);
        }
        assert_eq!(known.due(now), [remote, lan]);
        known.introduce(shared, now + Duration::from_millis(6));
        assert!(known.due(now + Duration::from_millis(11)).is_empty());
        assert_eq!(known.due(now + Duration::from_millis(12)), [shared]);
        assert!(known.due(now + Duration::from_millis(13)).is_empty());
        assert_eq!(known.due(now + KNOCK), [remote, lan]);
        assert!(known.due(now + KNOCKING + KNOCK).is_empty());
        assert!(known.knocks.is_empty());
    }

    #[test]
    fn lobby_retries_are_bounded_and_do_not_restart_on_duplicate_requests() {
        let mut known = Known::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let peer = "192.168.1.2:45678".parse().unwrap();
        known.introduce(peer, start);
        known.lobby_requested(peer, start);
        assert!(known.knocks.is_empty());
        assert!(known.lobby_due(at(249)).is_empty());
        assert_eq!(known.lobby_due(at(250)), [peer]);
        known.lobby_requested(peer, at(300));
        assert!(known.lobby_due(at(749)).is_empty());
        assert_eq!(known.lobby_due(at(750)), [peer]);
        assert!(known.lobby_due(at(1200)).is_empty());
        known.lobby_requested(peer, at(1500));
        assert!(known.lobby_due(at(5500)).is_empty());
        assert!(known.lobby_replies.is_empty());
    }

    #[test]
    fn different_ports_do_not_cancel_a_registered_session() {
        let code = 123_456_789_012;
        let mapped = Now { address: Some("192.0.2.1:31000".into()), varies: true, at: 0 };
        assert_eq!(registration(Some(mapped), code).unwrap(), code.to_string());
        assert!(registration(Some(Now { address: None, varies: true, at: 0 }), code).is_err());
        assert!(registration(None, code).is_err());
    }

    /// Protocol experiment only. The test directory supplies the session
    /// token on selection. The shipping Internet browser lacks this step.
    /// Model a carrier assigning a separate UDP port to each destination
    /// by binding the master-facing and player-facing sockets separately.
    #[test]
    fn public_selection_with_an_introduction_and_a_reachable_player() {
        let tmp = tempfile::tempdir().unwrap();
        let (master, server, player, registration_port) = (socket(), socket(), socket(), socket());
        let mut host = Line::open(tmp.path()).unwrap();
        host.trial = Some(address(&master));
        host.known().meeting.push(address(&master));
        host.known().server = address(&server).port();
        host.outside = Arc::new(socket());
        let game_port = address(&host.outside);
        let listed = address(&registration_port);
        assert_ne!(listed.port(), game_port.port());

        // No friend list or friend code. The directory holds metadata
        // supplied by an opted-in test host, without probing it first.
        registration_port.send_to(&message("privRegister", &host.token), address(&master)).unwrap();
        let (row, registered_from) = wait_for(&master, "privregister");
        assert_eq!(registered_from, SocketAddr::V4(listed));
        let mut door = Door { line: &host, welcome: HashMap::new(), players: HashMap::new() };
        let mut buf = [0; 2048];

        // Ordinary browser query hits the mapping for the master. A
        // port-restricted filter drops it before Server Maker sees it.
        player.send_to(&message("getInfo", "first"), listed).unwrap();
        let (_, src) = registration_port.recv_from(&mut buf).unwrap();
        assert_ne!(src, master.local_addr().unwrap());
        assert!(hears_nothing(&player));

        // Proposed browser action on Join. The master introduces the
        // requesting player and is absent from the gameplay path.
        player.send_to(&message("privJoin", &row[0]), address(&master)).unwrap();
        let (join, peer) = wait_for(&master, "privjoin");
        assert_eq!(join, row);
        master.send_to(&message("privPeer", &format!("{} {peer}", join[0])), registered_from).unwrap();
        let (n, src) = registration_port.recv_from(&mut buf).unwrap();
        assert_eq!(src, master.local_addr().unwrap());
        door.take(address(&master), &buf[..n]);
        drop(master);

        // The player replies to the observed source of the host's packet.
        let (words, from) = wait_for(&player, "punch");
        assert_eq!(words, row);
        assert_eq!(from, SocketAddr::V4(game_port));
        let mut deliver = |command: &str, text: &str| {
            player.send_to(&message(command, text), from).unwrap();
            let (n, src) = host.outside.recv_from(&mut buf).unwrap();
            assert_eq!(src, peer);
            door.take(address(&player), &buf[..n]);
        };
        deliver("punchAck", &row[0]);
        deliver("lobbyJoin", &format!("{} 00ff", row[0]));
        assert_eq!(wait_for(&player, "lobbygame").1, from);
        deliver("getInfo", "second");
        let (words, inside) = wait_for(&server, "getinfo");
        assert_eq!(words, ["second"]);
        server.send_to(&message("infoResponse", "zm_zod"), inside).unwrap();
        assert_eq!(wait_for(&player, "inforesponse"), (vec!["zm_zod".into()], from));
    }

    /// The same steps as in BOIII's `nat.cpp`, from the friend's list of
    /// friends to the first word with the server.
    #[test]
    fn a_friend_with_the_code_gets_in_and_a_stranger_does_not() {
        let tmp = tempfile::tempdir().unwrap();
        let (server, meeting, friend, stranger) = (socket(), socket(), socket(), socket());
        let line = line(tmp.path(), &server, &meeting);
        let door = SocketAddrV4::new(Ipv4Addr::LOCALHOST, address(&line.outside).port());
        let serving = std::thread::spawn(move || line.serve());

        // It signs in, with the code.
        let (words, _) = wait_for(&meeting, "privregister");
        let token = words[0].clone();
        let (words, from) = wait_for(&meeting, "friendpublish");
        assert_eq!(words[..3], ["1", "123456789012", &token]);
        meeting.send_to(&message("privRegisterAck", "51.39.1.2:10273"), from).unwrap();

        // A stranger is not let through, whatever is tried.
        for words in ["getInfo x", "punch wrong-token", "lobbyJoin match 00", "privPeer x 127.0.0.1:2000"] {
            let (command, rest) = words.split_once(' ').unwrap();
            stranger.send_to(&message(command, rest), door).unwrap();
        }
        assert!(hears_nothing(&stranger) && hears_nothing(&server));

        // A friend asks for the code, and both are introduced.
        let words = format!("{token} {}", address(&friend));
        meeting.send_to(&message("privPeer", &words), from).unwrap();
        let (words, punched_from) = wait_for(&friend, "punch");
        assert_eq!((&words[0], punched_from), (&token, SocketAddr::V4(door)));
        friend.send_to(&message("punchAck", &token), door).unwrap();
        friend.send_to(&message("lobbyJoin", &format!("{token} 00ff")), door).unwrap();
        let (words, _) = wait_for(&friend, "lobbygame");
        assert_eq!(words, [token.as_str()], "without an address: connect to where this comes from");

        // Lose the first reply. The second must arrive without a second lobbyJoin.
        let (again, sender) = wait_for(&friend, "lobbygame");
        assert_eq!(sender, SocketAddr::V4(door));
        assert_eq!(again, [token.as_str()]);

        // From here on the friend talks to the server, both ways and unchanged.
        friend.send_to(&message("getInfo", "challenge"), door).unwrap();
        let (words, inside) = wait_for(&server, "getinfo");
        assert_eq!(words, ["challenge"]);
        assert!(inside.ip().is_loopback() && inside.ip() != Ipv4Addr::LOCALHOST, "{inside}");
        server.send_to(&message("infoResponse", "\\mapname\\zm_zod"), inside).unwrap();
        let (words, from) = wait_for(&friend, "inforesponse");
        assert_eq!((words[0].as_str(), from), ("\\mapname\\zm_zod", SocketAddr::V4(door)));
        let game: Vec<u8> = (0..1300u32).map(|i| (i % 251) as u8).collect();
        friend.send_to(&game, door).unwrap();
        let mut packet = [0u8; 2048];
        let (n, again) = server.recv_from(&mut packet).unwrap();
        assert_eq!((&packet[..n], again), (&game[..], inside), "the same player as before");

        // Other programs can read how it goes, and take the order back.
        let deadline = Instant::now() + PATIENCE;
        while state(tmp.path()).and_then(|now| now.address).is_none() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(state(tmp.path()).unwrap().address.as_deref(), Some("51.39.1.2:10273"));
        close(tmp.path());
        serving.join().unwrap();
        assert_eq!(load_order(tmp.path()).code, 123_456_789_012, "friends do not have to add another one");
    }

    #[test]
    fn friends_in_boiii_are_invited_once() {
        let tmp = tempfile::tempdir().unwrap();
        let (server, meeting) = (socket(), socket());
        let game = tmp.path().join("game");
        let user = game.join("boiii_players").join("user");
        std::fs::create_dir_all(&user).unwrap();
        let mut env = Env::new(Settings::default(), tmp.path().to_path_buf(), Vec::new());
        env.game_dir = Some(game);
        assert!(invite_friends(&env).unwrap_err().contains("Go public"));

        let line = line(tmp.path(), &server, &meeting);
        let serving = std::thread::spawn(move || line.serve());
        // An invitation from before the line was open counts as an old one.
        wait_for(&meeting, "privregister");
        assert_eq!(invite_friends(&env), Ok(0), "no friends yet");
        let list = r#"[{"steam_id":"13835058055282163712","name":"a"},{"steam_id":0,"name":"b"},{"steam_id":7,"name":"c"}]"#;
        std::fs::write(user.join("friends.json"), list).unwrap();
        assert_eq!(invite_friends(&env), Ok(2));
        for code in ["13835058055282163712", "7"] {
            assert_eq!(wait_for(&meeting, "friendinvite").0, ["1", code, "123456789012", "hunters"]);
        }
        // The next looks at the order do not send them again.
        let until = Instant::now() + LOOK * 2;
        while Instant::now() < until {
            let mut packet = [0u8; 2048];
            let (n, _) = meeting.recv_from(&mut packet).unwrap();
            assert_ne!(read_message(&packet[..n]).unwrap().0, "friendinvite");
        }
        close(tmp.path());
        serving.join().unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_does_not_end_the_line() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(look_at_order(tmp.path()), Some(Order::default()));
        store(&order_file(tmp.path()), &Order { code: 7, open: true, ..Order::default() }).unwrap();
        assert!(look_at_order(tmp.path()).unwrap().open);
        std::fs::write(order_file(tmp.path()), "{ half").unwrap();
        assert_eq!(look_at_order(tmp.path()), None);
        std::fs::remove_file(order_file(tmp.path())).unwrap();
        std::fs::create_dir(order_file(tmp.path())).unwrap(); // access denied
        assert_eq!(look_at_order(tmp.path()), None);
    }

    #[test]
    fn what_a_dead_helper_wrote_is_not_true_any_more() {
        let tmp = tempfile::tempdir().unwrap();
        let now = |at| Now { address: Some("51.39.1.2:10273".into()), varies: true, at };
        store(&state_file(tmp.path()), &now(seconds())).unwrap();
        assert!(is_known(tmp.path()) && public_ip(tmp.path()).is_some() && mapping_varies(tmp.path()));
        store(&state_file(tmp.path()), &now(seconds() - 2 * TOO_OLD)).unwrap();
        assert!(!is_known(tmp.path()) && public_ip(tmp.path()).is_none() && !mapping_varies(tmp.path()));
    }

    #[test]
    fn the_way_of_a_silent_friend_is_kept_open() {
        let tmp = tempfile::tempdir().unwrap();
        let (server, meeting, friend) = (socket(), socket(), socket());
        let line = line(tmp.path(), &server, &meeting);
        let long_ago = Instant::now() - REMIND;
        let mut door = Door { line: &line, welcome: HashMap::new(), players: HashMap::new() };
        let SocketAddr::V4(to) = friend.local_addr().unwrap() else { unreachable!() };
        door.welcome(to);
        door.welcome.get_mut(&to).unwrap().reminded = long_ago;
        door.remind();
        door.remind(); // not twice
        let (words, _) = wait_for(&friend, "punch");
        assert_eq!(words.join(" "), line.token);
        friend.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        assert!(friend.recv_from(&mut [0; 64]).is_err());
    }

    #[test]
    fn a_code_is_told_from_an_address() {
        let code = new_code().unwrap().to_string();
        assert_eq!(code_in(&code), Some(code.as_str()));
        assert_ne!(new_code().unwrap().to_string(), code);
        for address in ["1.2.3.4:27017", "name.joinmc.link:12345", "", "12345"] {
            assert_eq!(code_in(address), None, "{address}");
        }
        let invite = how_to_join(&code, "brains");
        assert!(invite.contains(&code) && invite.ends_with("password brains"), "{invite}");
        assert!(!how_to_join(&code, "").contains("password"));
    }

    #[test]
    fn reads_the_answer_of_a_mirror() {
        let mut answer = vec![1, 1, 0, 20];
        answer.extend(STUN_MARK);
        answer.extend([7; 12]);
        // Something else first, padded to four bytes.
        answer.extend([0x80, 0x22, 0, 3, b'a', b'b', b'c', 0]);
        // 51.39.1.2:10273
        answer.extend([0, 0x20, 0, 8, 0, 1]);
        answer.extend([0x28 ^ 0x21, 0x21 ^ 0x12]);
        answer.extend([51 ^ 0x21, 39 ^ 0x12, 1 ^ 0xA4, 2 ^ 0x42]);
        assert_eq!(mirrored(&answer, &[7; 12]), Some("51.39.1.2:10273".parse().unwrap()));
        for cut in 0..answer.len() {
            assert_eq!(mirrored(&answer[..cut], &[7; 12]), None, "{cut} bytes");
        }
        assert_eq!(mirrored(&answer, &[8; 12]), None, "nobody asked for that");
        assert_eq!(mirrored(&message("getInfo", "abc"), &[7; 12]), None);
    }

    #[test]
    fn every_friend_has_an_own_address_inside() {
        let inside = |ip: [u8; 4]| address_inside(ip.into());
        assert_eq!(inside([51, 39, 1, 2]), inside([51, 39, 1, 2]));
        assert_ne!(inside([51, 39, 1, 2]), inside([51, 39, 1, 3]));
        for ip in [[255; 4], [1, 1, 0, 0], [0; 4], [51, 39, 1, 254]] {
            let inside = inside(ip);
            assert!(inside.is_loopback() && inside != Ipv4Addr::LOCALHOST, "{inside}");
        }
    }
}
