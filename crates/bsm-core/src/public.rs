//! "Go public": one step from a stopped server to one that players on the
//! internet can join, and back.
//!
//! 1. [`plan`] looks at what has to change, and [`Plan::question`] puts it
//!    in plain words for the user to agree to.
//! 2. [`go`] sets up and starts the server, lets it through the Windows
//!    Firewall, opens the router's port and works out the public address.
//! 3. [`keep_open`] follows router restarts and a new address. The
//!    [`Caretaker`](crate::caretaker::Caretaker) calls it.
//! 4. [`stop`] stops the server and closes the router's port again.

use crate::direct;
use crate::error::{io_ctx, Error, Result};
use crate::firewall::{self, Answer};
use crate::fsutil;
use crate::left_out;
use crate::net::{self, AddrKind};
use crate::netcheck::{self, Firewall, Level};
use crate::router::{self, is_internet_address, OpenPort, Router, Way};
use crate::sent_invite;
use crate::server::{self, Env, RunInfo, SetupOptions, State, Status};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A port the router forwards to this PC, as asked for by this program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapping {
    /// Port on the router's internet side.
    pub external: u16,
    /// Seconds since 1970.
    pub opened_at: u64,
    /// Seconds after which the router drops it by itself. 0 = never.
    pub lease: u32,
    /// How the router was asked.
    #[serde(default)]
    pub way: Way,
}

impl Mapping {
    /// Seconds after which to ask again at the latest, so that it never runs out.
    pub fn renew_within(&self) -> Option<u64> {
        (self.lease > 0).then_some(u64::from(self.lease) / 2)
    }

    /// Whether the router agreed in that time.
    pub(crate) fn is_from_the_last(&self, time: Duration) -> bool {
        now().saturating_sub(self.opened_at) < time.as_secs()
    }

    /// False once the router has dropped it: the port may be another device's now.
    fn still_ours(&self, now: u64) -> bool {
        self.lease == 0 || now < self.opened_at.saturating_add(self.lease.into())
    }
}

/// The server is open to the internet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    /// The game can announce itself even if we cannot predict its external
    /// port. Only a new public start opts in. Old private codes stay private.
    #[serde(default)]
    pub discover: bool,
    /// Direct endpoint or the server’s
    /// friend code (see [`crate::direct`]).
    pub address: String,
    /// The server's port on this PC that it leads to.
    pub port: u16,
    /// None when no port had to be opened (a tunnel, or forwarded by hand).
    pub mapping: Option<Mapping>,
}

impl Opening {
    /// Optional friend route, independent of the public browser.
    pub fn friend_code(&self) -> Option<&str> {
        direct::code_in(&self.address)
    }

    /// False for what the router said while it was not known yet whether
    /// players can get in: its address may be one only the provider can reach.
    fn can_be_reached(&self) -> bool {
        // A tunnel has a name instead.
        self.address.parse::<SocketAddrV4>().map_or(true, |a| is_internet_address(*a.ip()))
    }
}

/// `public.json` in the data folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    #[serde(skip_serializing_if = "Option::is_none")]
    gateway: Option<GatewaySession>,
    // Old files had a global "agreed" flag with no server identity.
    approval: Option<Approval>,
    open: Option<Opening>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct GatewaySession {
    id: String,
    owner: u32,
    created: u64,
    latency_ms: u64,
}

impl GatewaySession {
    fn alive(&self) -> bool {
        crate::proc::info(self.owner).is_some_and(|p| p.created == self.created)
    }
}

pub fn gateway_latency(env: &Env) -> Option<u64> {
    load(env).gateway.filter(GatewaySession::alive).map(|g| g.latency_ms)
}

/// Only remember exposure settings. Never copy a password into public.json.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Approval {
    server_dir: PathBuf,
    server_name: String,
    port: u16,
    listed: bool,
    password_required: bool,
    menu_access: Option<String>,
    tunnel: Option<String>,
    forwarded: bool,
}

#[cfg(test)]
fn approval(env: &Env) -> Option<Approval> {
    approval_for(env, false)
}

fn approval_for(env: &Env, community: bool) -> Option<Approval> {
    let s = &env.settings;
    s.remember_public.then(|| Approval {
        server_dir: env.server_dir.clone(),
        server_name: s.server_name.clone(),
        port: s.port,
        listed: s.listed,
        password_required: !s.password.is_empty(),
        menu_access: s.menu.then(|| s.menu_players.clone()),
        tunnel: if community {
            Some(crate::gateway::community_id())
        } else if s.use_gateway {
            Some(crate::gateway::identity(&env.data_dir))
        } else {
            s.tunnel_address().map(str::to_owned)
        },
        forwarded: s.port_forwarded,
    })
}

/// Going public, closing and renewing never run at the same time.
static ROUTER_WORK: Mutex<()> = Mutex::new(());

fn router_work() -> MutexGuard<'static, ()> {
    ROUTER_WORK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn file(env: &Env) -> PathBuf {
    env.data_dir.join("public.json")
}

fn load(env: &Env) -> Saved {
    fsutil::load_json(&file(env))
}

/// For whoever stores it again: the note about an open port must not get lost
/// because the file cannot be read for a moment.
fn load_to_change(env: &Env) -> Result<Saved> {
    fsutil::load_to_change(&file(env))
}

fn store(env: &Env, saved: &Saved) -> Result<()> {
    io_ctx(std::fs::create_dir_all(&env.data_dir), "create", &env.data_dir)?;
    fsutil::write_whole(&file(env), &serde_json::to_string_pretty(saved)?)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// How players on the internet reach the server, if it is public.
pub fn current(env: &Env) -> Option<Opening> {
    let saved = load(env);
    if saved.gateway.is_some_and(|g| !g.alive()) {
        return None;
    }
    saved.open.filter(Opening::can_be_reached)
}

/// This PC's address as BOIII's master server sees it, if it was asked.
pub fn seen_from_outside(env: &Env) -> Option<Ipv4Addr> {
    direct::public_ip(&env.data_dir)
}

/// Whether BOIII's server list, which everybody sees in the game, is told about
/// the server. It would show the address of this PC: of no use while others
/// cannot reach it there, and what somebody with a tunnel may want to hide.
pub fn is_announced(env: &Env) -> bool {
    let direct = |open: Opening| open.discover || open.address.parse::<SocketAddrV4>().is_ok();
    let saved = load(env);
    env.settings.listed
        && env.settings.tunnel_address().is_none()
        && saved.gateway.is_none()
        && saved.open.filter(Opening::can_be_reached).is_some_and(direct)
}

/// Tells the running server the same, and the list at once. By itself the
/// server speaks up every five minutes.
pub fn announce(env: &Env) -> Result<()> {
    let console = server::console(env)?;
    let announced = is_announced(env);
    if announced {
        console.send("set sv_lanonly 0")?;
        console.send("heartbeat")?;
    } else {
        console.send("set sv_lanonly 1")?;
    }
    server::note_announced(env, announced)
}

// ----------------------------------------------------------------------------
// Before: what changes, and asking for it.

/// What going public takes on this PC.
#[derive(Debug, Clone)]
pub struct Plan {
    pub port: u16,
    pub firewall: Firewall,
    /// False: leave the Windows Firewall alone.
    pub change_firewall: bool,
    pub tunnel: Option<String>,
    gateway: Option<String>,
    pub agreed_before: bool,
    pub approval_changed: bool,
    remember: bool,
    /// The user has forwarded the port in the router.
    by_hand: bool,
    listed: bool,
    has_password: bool,
    menu: bool,
    menu_for_everyone: bool,
    /// The server that runs was started with another password or other rights
    /// in the mod menu, so it has to start again first.
    restart: bool,
}

/// Who gets in, and who may cheat, is read when the server starts. What was
/// changed since then would only be in the invite.
fn runs_with_other_access(env: &Env, status: &server::Status) -> bool {
    let access = |s: &crate::settings::Settings| {
        (s.password.clone(), s.menu, if s.menu { s.menu_players.clone() } else { String::new() })
    };
    let differs = |started: crate::settings::Settings| access(&started) != access(&env.settings);
    status.state != State::Stopped && status.managed && server::started_with(env).is_some_and(differs)
}

/// Looks at what has to change. Changes nothing. Takes a few seconds.
pub fn plan(env: &Env, change_firewall: bool, log: &dyn Fn(&str)) -> Plan {
    make_plan(env, change_firewall, log, false)
}

/// Only the interactive desktop action can opt into a bundled public node.
pub fn desktop_plan(env: &Env, log: &dyn Fn(&str)) -> Plan {
    make_plan(env, true, log, crate::gateway::automatic(&env.settings, &env.data_dir))
}

fn make_plan(env: &Env, change_firewall: bool, log: &dyn Fn(&str), community: bool) -> Plan {
    let settings = &env.settings;
    let gateway = if community {
        Some(crate::gateway::community_id())
    } else {
        settings.use_gateway.then(|| crate::gateway::identity(&env.data_dir))
    };
    let change_firewall = change_firewall && !router::is_trial() && gateway.is_none();
    let tunnel = settings.tunnel_address().map(str::to_string);
    let firewall = if tunnel.is_some() || !change_firewall {
        Firewall::Unknown("not looked at".into())
    } else {
        log("Reading the Windows firewall rules for the server...");
        netcheck::firewall_for(&env.client_exe())
    };
    let status = server::status(env);
    let previous = load(env).approval;
    let agreed_before = previous.is_some() && previous == approval_for(env, community);
    Plan {
        port: status.port,
        firewall,
        gateway,
        change_firewall,
        tunnel,
        agreed_before,
        approval_changed: previous.is_some() && !agreed_before,
        remember: settings.remember_public,
        by_hand: settings.port_forwarded,
        listed: settings.listed,
        has_password: !settings.password.is_empty(),
        menu: settings.menu,
        menu_for_everyone: settings.menu_players.is_empty(),
        restart: runs_with_other_access(env, &status),
    }
}

impl Plan {
    /// The firewall keeps players out until a rule is added.
    fn needs_rule(&self) -> bool {
        let closed = matches!(self.firewall, Firewall::NoRule | Firewall::Blocked);
        closed && self.change_firewall && self.tunnel.is_none()
    }

    /// Strangers can join, open the mod menu and use every cheat in it.
    fn strangers_get_the_menu(&self) -> bool {
        self.menu && self.menu_for_everyone && !self.has_password
    }

    /// What to ask before going public. None when there is nothing new to
    /// agree to: then going public really is one click.
    pub fn question(&self) -> Option<String> {
        if self.remember && self.agreed_before && !self.needs_rule() && !self.restart {
            return None;
        }
        let mut s = String::from(
            "This starts the server and opens it to the internet, so people outside your home can join.\n\n\
             What changes:\n",
        );
        if self.restart {
            s.push_str(
                "- The server that runs now is restarted, because your password or the rights in the mod menu \
                 were changed after it had started. Whoever is playing is sent out.\n",
            );
        }
        match (&self.tunnel, &self.firewall) {
            _ if self.gateway.is_some() => s.push_str("- Use the paired game gateway. Its operator can see game traffic and player addresses. Keep BSM open. No router or firewall rule is requested.\n"),
            (Some(tunnel), _) => s.push_str(&format!(
                "- Nothing on this PC or your router: players use your tunnel {tunnel}.\n"
            )),
            (None, firewall) => {
                if self.needs_rule() {
                    s.push_str(match firewall {
                        Firewall::Blocked => {
                            "- Windows Firewall blocks boiii.exe at the moment. The rules for boiii.exe are \
                             replaced by one that lets players in. Windows asks for permission next.\n"
                        }
                        _ => "- Windows Firewall lets players reach boiii.exe. Windows asks for permission next.\n",
                    });
                }
                s.push_str(&if self.by_hand {
                    format!("- Nothing on your router: you sent UDP port {} to this PC there yourself.\n", self.port)
                } else {
                    format!(
                        "- Your router is asked to send UDP port {} to this PC. \"Stop server\" undoes that.\n",
                        self.port
                    )
                });
                if !self.by_hand {
                    s.push_str(
                        "- If no port can be opened there (4G/5G, for example), the app requests a backup friend code. BOIII's master server then tells them and this PC each other's address.\n",
                    );
                }
            }
        }
        s.push_str("\nGood to know:\n");
        if self.gateway.is_some() && self.listed {
            s.push_str("- The gateway will announce its public game port to BOIII.\n");
        } else if self.gateway.is_none() && self.tunnel.is_none() {
            s.push_str("- Players can see your public internet address.\n");
            if self.listed {
                s.push_str(
                    "- BOIII will try to list the server even on mobile data. A switch on the Friends page keeps \
                     it out of the list.\n",
                );
            }
        }
        if !self.has_password {
            s.push_str("- No password is set: anyone who finds the server can join.\n");
        }
        if self.strangers_get_the_menu() {
            s.push_str(
                "- The mod menu is open to EVERYONE: strangers could use every cheat, kick players and end \
                 the game. Set a password, switch the menu off, or list the names that may use it.\n",
            );
        } else if self.menu && !self.has_password {
            s.push_str(
                "- The mod menu checks player names only, and a stranger can use the same name. A password is safer.\n",
            );
        }
        s.push_str("- This PC stays awake while the server is public.\n");
        if self.remember {
            s.push_str(
                "- BSM will remember this approval for repeat starts. Turn it off on the Friends page.\n",
            );
        }
        Some(s)
    }
}

// ----------------------------------------------------------------------------
// Going public.

/// What came of it.
#[derive(Debug, Clone)]
pub struct Report {
    /// The server's port on this PC. Differs from the settings when that one was taken.
    pub port: u16,
    /// What players on the internet connect to. None if they cannot.
    pub address: Option<String>,
    /// The server answered at that address.
    pub confirmed: bool,
    pub findings: Vec<(Level, String)>,
}

impl Report {
    pub fn title(&self) -> &'static str {
        match (&self.address, self.confirmed) {
            (Some(address), _) if direct::code_in(address).is_some() => "Outside access unverified",
            (Some(_), true) => "The server answered at its public address",
            (Some(_), false) => "Outside access unverified",
            (None, _) => "The server runs, but not for the internet yet",
        }
    }
}

/// What the router said.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RouterAnswer {
    Silent,
    Refused(String),
    Open { external: u16, outside: Option<Ipv4Addr> },
}

/// Everything known about the way in from the internet.
#[derive(Debug, Clone)]
struct Facts {
    port: u16,
    /// This PC's address in the home network.
    local_ip: Option<Ipv4Addr>,
    /// This PC's address as a server on the internet sees it.
    public_ip: Option<Ipv4Addr>,
    /// That address belongs to this PC itself: there is no router in between.
    own_address: bool,
    router: RouterAnswer,
    /// The user has forwarded the port, so the router was not asked.
    by_hand: bool,
    /// The server answered at the public address.
    answered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict {
    Open {
        ip: Ipv4Addr,
        port: u16,
        confirmed: bool,
    },
    /// Players on the internet cannot get in; why, and what to do.
    Closed(String),
}

impl Facts {
    /// The address and port players would use, if there is a way in.
    fn candidate(&self) -> Option<(Ipv4Addr, u16)> {
        let (port, outside) = match &self.router {
            RouterAnswer::Open { external, outside } => (*external, *outside),
            _ => (self.port, None),
        };
        let ip = self.public_ip.or(outside).filter(|ip| is_internet_address(*ip))?;
        Some((ip, port))
    }

    fn verdict(&self) -> Verdict {
        const OTHER_WAYS: &str = "BOIII needs a reachable public UDP port to list this server.";
        let Some((ip, port)) = self.candidate() else {
            return Verdict::Closed(
                "Your public internet address could not be found. Is this PC online? Friends in your home \
                 network can join."
                    .into(),
            );
        };
        // An answer at the public address settles it, however the port got open.
        // This PC's own address always answers here, so that proves nothing.
        if self.own_address || self.answered {
            return Verdict::Open { ip, port, confirmed: !self.own_address };
        }
        // Many routers do not let this PC try it from inside.
        if self.by_hand {
            return Verdict::Open { ip, port, confirmed: false };
        }
        let to = self.local_ip.map_or("this PC".to_string(), |local| local.to_string());
        let route = format!("UDP port {} to {to}", self.port);
        match &self.router {
            RouterAnswer::Open { outside: Some(outside), .. } if !is_internet_address(*outside) => {
                Verdict::Closed(format!(
                    "Your router's own address is {outside}, not a public one: your internet provider shares \
                     one address between customers (common on 4G/5G), or there is a second router in between. \
                     No port can be opened from here. {OTHER_WAYS}"
                ))
            }
            RouterAnswer::Open { outside: Some(outside), .. } if *outside != ip => Verdict::Closed(format!(
                "Your router's address is {outside}, but the internet sees this PC as {ip}. If a VPN is \
                 running on this PC, switch it off and press Go public again. Otherwise your provider shares \
                 the address. {OTHER_WAYS}"
            )),
            RouterAnswer::Open { .. } => Verdict::Open { ip, port, confirmed: false },
            RouterAnswer::Silent => Verdict::Closed(format!(
                "No automatic mapping for {route} via UPnP, NAT-PMP or PCP. {OTHER_WAYS}"
            )),
            RouterAnswer::Refused(why) => Verdict::Closed(format!(
                "The gateway refused to forward {route} ({why}). {OTHER_WAYS}"
            )),
        }
    }
}

/// Lets players through the Windows Firewall when the plan says so. Never
/// fails: a server without the rule still works at home.
fn open_firewall(env: &Env, plan: &Plan, log: &dyn Fn(&str)) -> Result<Option<(Level, String)>> {
    let hint =
        "Players may not get in. Press Go public again, or choose Allow if Windows asks about boiii.exe.";
    if plan.tunnel.is_some() || !plan.change_firewall {
        return Ok(None);
    }
    match &plan.firewall {
        Firewall::Unknown(why) => {
            return Ok(Some((Level::Info, format!("The Windows Firewall could not be read ({why}). {hint}"))))
        }
        Firewall::Allowed(_) | Firewall::Off => return Ok(None),
        Firewall::NoRule | Firewall::Blocked => {}
    }
    log("Asking Windows to let players through the firewall (Windows wants your permission)...");
    match firewall::allow(&env.client_exe(), plan.firewall == Firewall::Blocked)? {
        Answer::Added => {
            log("Windows Firewall now lets players reach the server.");
            Ok(None)
        }
        Answer::Declined => Err(Error::other("Windows permission declined. Public start cancelled.")),
    }
}

/// Starts the server if needed and opens it to the internet. The user has
/// agreed to [`Plan::question`] by now.
///
/// An error means the server does not run; then no port is left open either.
/// When it runs but players on the internet cannot get in, the [`Report`]
/// says why.
pub fn go(env: &Env, plan: &Plan, log: &dyn Fn(&str)) -> Result<Report> {
    let report = open_up(env, plan, log);
    if report.as_ref().is_ok_and(|r| r.address.is_some()) {
        let _guard = router_work();
        // Not from a file that cannot be read: the open port would be forgotten.
        let stored = load_to_change(env).and_then(|mut saved| {
            // The port may have been taken, and the server has another one since.
            let mut now = env.clone();
            now.settings.port = report.as_ref().map_or(env.settings.port, |r| r.port);
            saved.approval =
                approval_for(&now, plan.gateway.as_ref() == Some(&crate::gateway::community_id()));
            store(env, &saved)
        });
        if let Err(e) = stored {
            log(&format!("Could not save the Go public preference ({e})."));
        }
    }
    if report.is_err() && server::status(env).state == State::Stopped {
        close(env, log);
    }
    report
}

/// A paired gateway owns both the BOIII announcement socket and the public game port.
/// The game remains on LAN mode. Closing BSM drops QUIC and expires the public socket.
fn open_gateway(
    env: &Env,
    identity: &str,
    status: Status,
    mut findings: Vec<(Level, String)>,
    log: &dyn Fn(&str),
) -> Result<Report> {
    let port = status.port;
    let run = server::load_run(env)
        .filter(|r| Some(r.pid) == status.pid && r.port == port)
        .ok_or_else(|| Error::other("Server changed before the gateway could open."))?;
    let routes = crate::gateway::routes(&env.data_dir, identity)?;
    let io = |e: std::io::Error| Error::other(format!("BSM gateway: {e}"));
    log("Measuring paired gateway latency...");
    let rt = bsm_gateway::runtime().map_err(io)?;
    let listed = env.settings.listed;
    let owner = crate::proc::info(std::process::id())
        .ok_or_else(|| Error::other("Cannot identify gateway owner."))?;
    let id = crate::rcon::new_password()?;
    let links = rt.block_on(bsm_gateway::ranked(routes)).map_err(io)?;
    let _guard = router_work();
    let mut saved = load_to_change(env)?;
    if saved.open.is_some() || !crate::proc::info(run.pid).is_some_and(|p| p.created == run.created) {
        return Err(Error::other("Server access changed during gateway selection."));
    }
    let link = rt.block_on(bsm_gateway::activate_best(links, listed)).map_err(io)?;
    let address = link.route.public().to_string();
    let session = GatewaySession {
        id,
        owner: owner.pid,
        created: owner.created,
        latency_ms: link.latency.as_millis() as u64,
    };
    let detail = format!(
        "BSM gateway {address} · {} ms to gateway. Keep BSM open. Public joins remain unverified.",
        session.latency_ms
    );
    log(&detail);
    findings.push((Level::Info, detail));
    saved.open = Some(Opening { discover: false, address: address.clone(), port, mapping: None });
    saved.gateway = Some(session.clone());
    store(env, &saved)?;
    let host = env.clone();
    let community = identity == crate::gateway::community_id();
    let started = std::thread::Builder::new().name("BOIII gateway".into()).spawn(move || {
        rt.block_on(bsm_gateway::maintain(link, port, listed, || {
            let active = load(&host).gateway == Some(session.clone());
            if !active || !crate::proc::info(run.pid).is_some_and(|p| p.created == run.created) {
                return false;
            }
            let settings = crate::settings::Settings::load(&host.data_dir);
            settings.listed == listed
                && if community {
                    crate::gateway::automatic(&settings, &host.data_dir)
                } else {
                    settings.use_gateway
                }
        }));
        let _guard = router_work();
        if let Ok(mut saved) = load_to_change(&host) {
            if saved.gateway.as_ref() == Some(&session) {
                saved.open = None;
                saved.gateway = None;
                let _ = store(&host, &saved);
            }
        }
    });
    if let Err(e) = started {
        saved.open = None;
        saved.gateway = None;
        store(env, &saved)?;
        return Err(io(e));
    }
    Ok(Report { port, address: Some(address), confirmed: false, findings })
}

fn open_up(env: &Env, plan: &Plan, log: &dyn Fn(&str)) -> Result<Report> {
    let mut env = env.clone();
    let mut saved = load_to_change(&env)?;
    if let Some(identity) = &plan.gateway {
        if plan.tunnel.is_some() || plan.by_hand {
            return Err(Error::other(
                "Turn off the other tunnel or manual port forwarding before using a BSM gateway.",
            ));
        }
        crate::gateway::routes(&env.data_dir, identity)?;
    }
    if saved.gateway.is_some() {
        close(&env, log);
        saved = load_to_change(&env)?;
    }

    let before = server::status(&env);
    if before.stopped_by.is_some() && before.state != State::Stopped {
        // Nobody can be on it: a mistake in a script or a crash has ended the map.
        server::stop(&env, log)?;
    }
    let restart = before.stopped_by.is_none() && runs_with_other_access(&env, &before);
    let running = before.state != State::Stopped && before.stopped_by.is_none() && !restart;
    let can_set_up = env.has_server_files() || env.steam_server_dir.is_some();
    if !running && !can_set_up {
        // Ends here, with an error that says how to get the files.
        server::run_setup(&env, SetupOptions::default(), log)?;
    }
    // Early, while the user is still at the PC: setup can take a while.
    let mut findings: Vec<_> = open_firewall(&env, plan, log)?.into_iter().collect();
    if restart {
        log("The password or the rights in the mod menu were changed: restarting the server with them.");
        server::prepare_players(&env, log);
        server::stop(&env, log)?;
    }
    if !running {
        server::run_setup(&env, SetupOptions::default(), log)?;
        server::start(&env, log)?;
        // Another one if that was taken.
        env.settings.port = server::started_with(&env).map_or(env.settings.port, |s| s.port);
    }
    let port = server::status(&env).port;
    let by_hand = env.settings.port_forwarded;
    if (by_hand || plan.tunnel.is_some() || plan.gateway.is_some())
        && saved.open.as_ref().is_some_and(|o| o.mapping.is_some())
    {
        // The router is not needed any more.
        close(&env, log);
        saved.open = None;
    }

    if let Some(identity) = &plan.gateway {
        direct::close(&env.data_dir);
        if saved.open.is_some() {
            close(&env, log);
        }
        let status = load_map(&env, &mut findings, log)?;
        if !status.managed || status.state != State::Running {
            return Err(Error::other("The gateway needs a running server managed by BSM. Wait for Running and press Go public again."));
        }
        // Do not leave a native heartbeat advertising the carrier address.
        announce(&env)?;
        return open_gateway(&env, identity, status, findings, log);
    }

    if let Some(tunnel) = &plan.tunnel {
        direct::close(&env.data_dir);
        saved.open = Some(Opening { discover: false, address: tunnel.clone(), port, mapping: None });
        store(&env, &saved)?;
        let status = load_map(&env, &mut findings, log)?;
        findings.extend(cut_off(&env, status.port));
        findings.push((
            Level::Info,
            format!("Players use your tunnel address {tunnel}. Keep the tunnel program running, pointing to 127.0.0.1:{port}."),
        ));
        return Ok(Report { port, address: Some(tunnel.clone()), confirmed: false, findings });
    }

    // The map first: only then it is certain which port the server got.
    let status = load_map(&env, &mut findings, log)?;
    let port = status.port;
    findings.extend(cut_off(&env, port));
    log("Asking for the public address...");
    let public_ip = netcheck::public_ip(&env.data_dir.join("tmp"));
    let own_address = net::addresses().iter().any(|a| a.kind == AddrKind::Public && Some(a.ip) == public_ip);
    // A direct-only test must not request a PCP lease or reuse a previous one.
    let allow_pcp = std::env::var_os("BSM_DISABLE_PCP").is_none();
    if !allow_pcp
        && saved.open.as_ref().and_then(|o| o.mapping.as_ref()).is_some_and(|m| matches!(m.way, Way::Pcp(_)))
    {
        close_port(&env, log).map_err(Error::other)?;
        saved.open = None;
    }
    if !allow_pcp {
        log("PCP disabled for this session.");
    }
    let previous_pcp = saved
        .open
        .as_ref()
        .and_then(|o| o.mapping.as_ref())
        .filter(|m| matches!(m.way, Way::Pcp(_)))
        .map(|m| m.way);
    let (router, mut mapping, local_ip) = if own_address || by_hand {
        (RouterAnswer::Silent, None, public_ip)
    } else {
        open_router(&env, port, previous_pcp, log)
    };

    // A carrier's assigned UDP address may differ from the HTTPS lookup.
    let public_ip = match (&router, previous_pcp) {
        (RouterAnswer::Open { outside, .. }, Some(_)) => *outside,
        _ => public_ip,
    };
    let mut facts = Facts { port, local_ip, public_ip, own_address, router, by_hand, answered: false };
    let can_try = !own_address && status.state == State::Running && netcheck::stand_in().is_none();
    if let Some((ip, external)) = facts.candidate().filter(|_| can_try) {
        log("Trying the public address...");
        let try_once = || {
            net::query(ip.into(), external, Duration::from_millis(1500))
                .is_some_and(|there| same_server(&status.info, &there))
        };
        facts.answered = try_once() || try_once();
    }
    let mut verdict = facts.verdict();
    let mut one_lease = true;
    // A mobile router can report its carrier-side private address even when
    // its PCP proxy can obtain a public mapping. Release the inner mapping
    // first so we never manage two leases for the same game port.
    if matches!(verdict, Verdict::Closed(_))
        && allow_pcp
        && previous_pcp.is_none()
        && !by_hand
        && !own_address
        && status.state == State::Running
    {
        if mapping.is_some() {
            // With that port still open, PCP would be a second one to look after.
            if let Err(why) = close_port(&env, log) {
                log(&why);
                one_lease = false;
            }
            saved.open = None;
        }
        if let Some(bytes) = crate::rcon::random().ok().filter(|_| one_lease) {
            let mut nonce = [0; 12];
            nonce.copy_from_slice(&bytes[..12]);
            let (answer, lease, _) = open_router(&env, port, Some(Way::Pcp(nonce)), log);
            if let RouterAnswer::Open { external, outside: Some(ip) } = answer {
                log("PCP provided a public UDP port. Checking BOIII listing separately.");
                mapping = lease;
                verdict = Verdict::Open { ip, port: external, confirmed: false };
            }
        }
    }
    let (address, confirmed) = match verdict {
        Verdict::Open { ip, port: external, confirmed } => {
            direct::close(&env.data_dir);
            let address = format!("{ip}:{external}");
            // Reachable although the router says nothing now: it may still have the port from before.
            let mapping = mapping.or_else(|| saved.open.take()?.mapping.filter(|m| m.still_ours(now())));
            let open = Opening { discover: false, address: address.clone(), port, mapping };
            if sent_invite::outdated(&env, Some(&open)).is_some() {
                let text =
                    "Your internet address is not the same as the last time. Friends need this new invite: \
                            the old one, and the server in their Favorites, lead nowhere now.";
                findings.push((Level::Warn, text.into()));
            }
            sent_invite::note(&env.data_dir, &address);
            saved.open = Some(open);
            store(&env, &saved)?;
            findings.extend(tell_the_list(&env));
            findings.insert(
                0,
                if confirmed {
                    (
                        Level::Good,
                        "This PC can reach the public address. An outside join is unverified.".into(),
                    )
                } else {
                    (
                        Level::Info,
                        "This PC cannot test its own public address (many routers do not allow that), so ask \
                         one friend to join to be sure."
                            .into(),
                    )
                },
            );
            (Some(address), confirmed)
        }
        Verdict::Closed(why) => {
            // The port leads nowhere: do not leave it open.
            if let Err(why) = close_port(&env, log) {
                log(&why);
            }
            (open_for_friends(&env, port, why, &mut findings, log)?, false)
        }
    };
    Ok(Report { port, address, confirmed, findings })
}

/// With no mapping, try the native Internet heartbeat and the separate
/// friend route. The returned code is never sent to the Internet list.
fn open_for_friends(
    env: &Env,
    port: u16,
    why: String,
    findings: &mut Vec<(Level, String)>,
    log: &dyn Fn(&str),
) -> Result<Option<String>> {
    let discover = env.settings.listed && env.settings.tunnel_address().is_none() && !router::is_trial();
    let mut not_yet = None;
    let registration = if discover {
        direct::request(env, log).map(|code| {
            // BOIII's list is tried in any case. The code is of use only once it is known.
            not_yet = direct::wait_until_known(env, code).err();
            code.to_string()
        })
    } else {
        direct::open(env, log)
    };
    let code = match registration {
        Ok(code) => code,
        Err(problem) => {
            direct::close(&env.data_dir);
            findings.insert(0, (Level::Warn, why));
            findings.insert(1, (Level::Warn, problem));
            return Ok(None);
        }
    };
    let noted = load_to_change(env).and_then(|mut saved| {
        saved.open = Some(Opening { discover, address: code.clone(), port, mapping: None });
        store(env, &saved)
    });
    if let Err(e) = noted {
        direct::close(&env.data_dir);
        return Err(e);
    }
    if not_yet.is_none() {
        sent_invite::note(&env.data_dir, &code);
    }
    if discover {
        log("Trying a public heartbeat from BOIII's game port without a router mapping...");
        findings.extend(tell_the_list(env));
    }
    let news = [
        match not_yet {
            None => (
                Level::Info,
                format!("Friend code {code}. BOIII's master server knows it, so friends can join through Social."),
            ),
            Some(problem) => (Level::Warn, problem.into()),
        },
        (
            Level::Info,
            why,
        ),
        (
            Level::Info,
            if discover {
                "Checking for a carrier-assigned port on BOIII's Internet list. A strict carrier may block players. Friend registration runs separately."
            } else {
                "This server is unlisted. Ask a friend on another network to try joining."
            }.into(),
        ),
    ];
    findings.splice(0..0, news);
    if direct::mapping_varies(&env.data_dir) {
        findings.insert(0, (Level::Warn, "Your network changes the public port for different destinations. BOIII will try a direct connection when someone joins. Two restrictive networks may prevent it.".into()));
    }
    Ok(not_yet.is_none().then_some(code))
}

/// Another program can take the port while the server is still starting.
fn cut_off(env: &Env, port: u16) -> Option<(Level, String)> {
    let wanted = env.settings.port;
    let what = env.settings.leads_to_the_port().filter(|_| port != wanted)?;
    let text = format!(
        "Another program, perhaps the game, took UDP port {wanted} while the server was starting, so the server uses \
         {port}. But {what} leads to {wanted}. Close that program, restart the server, and open the game after that."
    );
    Some((Level::Warn, text))
}

/// The list hears of the server now that it can be reached, and with the port
/// that the router uses.
fn tell_the_list(env: &Env) -> Option<(Level, String)> {
    let told = announce(env);
    is_announced(env).then(|| {
        let text = match told {
            Ok(()) => "Announcement requested. BOIII may take a few minutes to list the server. A listing alone cannot confirm an outside join.",
            Err(_) => "BOIII's server list could not be told about it yet. An open window of this program tries again.",
        };
        (Level::Info, text.into())
    })
}

/// Waits until players can join. A script that ends the map is left out, and
/// the findings say so.
fn load_map(env: &Env, findings: &mut Vec<(Level, String)>, log: &dyn Fn(&str)) -> Result<Status> {
    log("Waiting for the map to load...");
    let status = server::wait_and_mend(env, server::LOADING_TIME, log)?;
    if let Some(culprit) = &status.stopped_by {
        close(env, log);
        return Err(Error::Other(format!("The map did not load, so nobody can join. {}", culprit.explain())));
    }
    if status.state == State::Stopped {
        let why = status.closed(true);
        return Err(Error::Other(
            why.unwrap_or_else(|| "The server was stopped before the map came up.".into()),
        ));
    }
    if status.state == State::Starting {
        let text = "The map is still loading. Players can join when the header says Running.";
        findings.push((Level::Info, text.into()));
        findings.extend(status.trouble(Duration::ZERO).map(|why| (Level::Warn, why)));
    }
    let out = left_out::describe(&left_out::list(&env.data_dir, &env.settings));
    findings.extend(out.into_iter().map(|out| (Level::Warn, out)));
    Ok(status)
}

/// Asks the router for the port and notes it straight away, so that a crash
/// of this program does not leave a port open that nobody knows of.
fn open_router(
    env: &Env,
    port: u16,
    via: Option<Way>,
    log: &dyn Fn(&str),
) -> (RouterAnswer, Option<Mapping>, Option<Ipv4Addr>) {
    let _one_at_a_time = router_work();
    let found = match via {
        Some(way) => {
            log("Requesting a direct UDP port from the gateway via PCP...");
            Router::find_by(way)
        }
        None => {
            log("Looking for your router...");
            Router::find()
        }
    };
    let Some(router) = found else {
        log("No router answered.");
        return (RouterAnswer::Silent, None, net::default_local_ip());
    };
    let local_ip = Some(router.local_ip());
    let mut saved = match load_to_change(env) {
        Ok(saved) => saved,
        // Without a note, nobody would close the port again.
        Err(e) => {
            log(&format!("The router was not asked for a port, because that could not be noted: {e}"));
            return (RouterAnswer::Refused(e.to_string()), None, local_ip);
        }
    };
    let before = saved.open.take().and_then(|o| o.mapping);
    let first = before.as_ref().filter(|m| m.still_ours(now())).map_or(port, |m| m.external);
    let natpmp = || Router::find_by(Way::NatPmp);
    let (router, opened) = open_with(router, natpmp, port, first);
    match opened {
        Ok(open) => {
            log(&format!("The router sends UDP port {} to this PC.", open.external));
            let mapping =
                Mapping { external: open.external, opened_at: now(), lease: open.lease, way: router.way() };
            let outside = router.outside_address();
            let address = format!("{}:{}", outside.unwrap_or(Ipv4Addr::UNSPECIFIED), open.external);
            saved.open = Some(Opening { discover: false, address, port, mapping: Some(mapping.clone()) });
            if let Err(e) = store(env, &saved) {
                log(&format!("Could not note the open port: {e}"));
                if let Err(why) = router.close(open.external, port) {
                    log(&format!("Could not release UDP port {}: {why}", open.external));
                }
                return (RouterAnswer::Refused(e.to_string()), None, local_ip);
            }
            (RouterAnswer::Open { external: open.external, outside }, Some(mapping), local_ip)
        }
        Err(why) => {
            log(&format!("The router did not open the port: {why}."));
            (RouterAnswer::Refused(why), None, local_ip)
        }
    }
}

/// A router that refuses with UPnP may still agree when asked with NAT-PMP.
fn open_with(
    router: Router,
    natpmp: impl FnOnce() -> Option<Router>,
    port: u16,
    first: u16,
) -> (Router, std::result::Result<OpenPort, String>) {
    let opened = router.open(port, first);
    if opened.is_err() && router.way() == Way::Upnp {
        if let Some(other) = natpmp() {
            if let Ok(open) = other.open(port, first) {
                return (other, Ok(open));
            }
        }
    }
    (router, opened)
}

/// Whether an answer from the public address came from this server. The port
/// may lead to another PC at home that hosts a server too.
pub(crate) fn same_server(here: &BTreeMap<String, String>, there: &BTreeMap<String, String>) -> bool {
    here.get("hostname").is_some_and(|s| !s.is_empty())
        && ["hostname", "sv_maxclients", "xuid"].iter().all(|key| here.get(*key) == there.get(*key))
}

// ----------------------------------------------------------------------------
// While it is public.

/// Asks the router for the port again: it forgets it when it restarts, and
/// after a week. Also follows a changed server port or public address.
/// Does nothing when the server is not public or uses a tunnel.
pub fn keep_open(env: &Env, log: &dyn Fn(&str)) -> std::result::Result<(), String> {
    let _one_at_a_time = router_work();
    let saved = load_to_change(env).map_err(|e| e.to_string())?;
    if saved.gateway.is_some() {
        return Ok(());
    }
    let Some(open) = saved.open else { return Ok(()) };
    let status = server::status(env);
    if status.state == State::Stopped {
        return Ok(());
    }
    let public_ip = || netcheck::public_ip(&env.data_dir.join("tmp"));
    let renewed = match &open.mapping {
        Some(mapping) => {
            let router = Router::find_by(mapping.way).ok_or("The router does not answer")?;
            let renewed = renew(&router, &open, mapping, status.port, now(), public_ip)?;
            if !note_renewed(env, &open, &renewed, Some(&router))? {
                return Ok(());
            }
            renewed
        }
        None => match moved_to(&open, status.port, public_ip) {
            Some(moved) if note_renewed(env, &open, &moved, None)? => moved,
            _ => return Ok(()),
        },
    };
    if renewed.address != open.address {
        log(&format!("The public address of the server is now {}. Send a new invite.", renewed.address));
    }
    let moved = renewed.address != open.address;
    if (moved || status.port != open.port) && is_announced(env) {
        let _ = announce(env); // within five minutes it does so by itself
    }
    Ok(())
}

/// Asking takes a while. Returns false if the server is not public any more, or
/// in another way: another program did that meanwhile. Then the port that was
/// opened again just now is closed.
fn note_renewed(
    env: &Env,
    before: &Opening,
    renewed: &Opening,
    router: Option<&Router>,
) -> std::result::Result<bool, String> {
    // A file that is held for a moment does not mean that it was closed.
    let mut saved = load_to_change(env).map_err(|e| e.to_string())?;
    if saved.open.as_ref() == Some(before) {
        saved.open = Some(renewed.clone());
        store(env, &saved).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    let in_use = saved.open.and_then(|open| open.mapping).map(|mapping| mapping.external);
    if let (Some(router), Some(mapping)) = (router, &renewed.mapping) {
        if in_use != Some(mapping.external) {
            router.close(mapping.external, renewed.port)?;
        }
    }
    Ok(false)
}

/// A port that was forwarded by hand stays open, but the provider may give the
/// router another address. The server's own port is the one that players use.
/// None if nothing changed, and for a tunnel.
fn moved_to(open: &Opening, port: u16, public_ip: impl FnOnce() -> Option<Ipv4Addr>) -> Option<Opening> {
    if open.friend_code().is_some() {
        // The code stays; only this PC has to know the new port.
        return (port != open.port).then(|| Opening { port, ..open.clone() });
    }
    let before: SocketAddrV4 = open.address.parse().ok()?;
    let ip = public_ip().filter(|ip| is_internet_address(*ip)).unwrap_or(*before.ip());
    let now = Opening { discover: false, address: format!("{ip}:{port}"), port, mapping: None };
    (now != *open).then_some(now)
}

fn renew(
    router: &Router,
    open: &Opening,
    mapping: &Mapping,
    port: u16,
    now: u64,
    public_ip: impl FnOnce() -> Option<Ipv4Addr>,
) -> std::result::Result<Opening, String> {
    let moved = port != open.port;
    if moved && mapping.still_ours(now) {
        router.close(mapping.external, open.port)?;
    }
    let got = router.open(port, if moved { port } else { mapping.external })?;
    let before = open.address.split(':').next().unwrap_or_default().to_string();
    // Behind a second router or a VPN the router names an address where nobody
    // finds this PC, so a new one takes a second opinion. With PCP it is the
    // address of this very port, which others cannot know.
    let is_right = |ip: &Ipv4Addr| {
        ip.to_string() == before || matches!(mapping.way, Way::Pcp(_)) || public_ip() == Some(*ip)
    };
    let ip = router
        .outside_address()
        .filter(|ip| is_internet_address(*ip))
        .filter(is_right)
        .map(|ip| ip.to_string())
        .unwrap_or(before.clone());
    Ok(Opening {
        discover: false,
        address: format!("{ip}:{}", got.external),
        port,
        mapping: Some(Mapping {
            external: got.external,
            opened_at: now,
            lease: got.lease,
            way: router.way(),
        }),
    })
}

/// Starts the server for the home network: a port that a crash left open is
/// closed. With a server that runs already, nothing is closed and this fails.
pub fn start_at_home(env: &Env, log: &dyn Fn(&str)) -> Result<RunInfo> {
    server::refuse_if_running(env)?;
    close(env, log);
    server::start(env, log)
}

/// Closes the router's port and forgets the public address. The server, if
/// it runs, stays reachable at home.
pub fn close(env: &Env, log: &dyn Fn(&str)) {
    if let Err(why) = try_close(env, log) {
        log(&why);
    }
}

/// An error says that the port is still open on the router.
fn try_close(env: &Env, log: &dyn Fn(&str)) -> std::result::Result<(), String> {
    direct::close(&env.data_dir);
    close_port(env, log)
}

fn close_port(env: &Env, log: &dyn Fn(&str)) -> std::result::Result<(), String> {
    let _one_at_a_time = router_work();
    let mut saved = load_to_change(env)
        .map_err(|e| format!("Whether a port is still open on the router could not be looked up: {e}"))?;
    saved.gateway = None;
    let Some(open) = saved.open.take() else { return Ok(()) };
    if let Err(e) = store(env, &saved) {
        log(&format!("Could not save that the server is no longer public: {e}"));
    }
    if server::status(env).state == State::Running {
        let _ = announce(env);
    }
    let Some(mapping) = open.mapping.filter(|m| m.still_ours(now())) else { return Ok(()) };
    let router = Router::find_by(mapping.way).ok_or("it does not answer".to_string());
    let closed = router.and_then(|r| r.close(mapping.external, open.port));
    closed.map_err(|why| {
        format!(
            "UDP port {} could not be closed on the router ({why}). {}",
            mapping.external,
            if mapping.lease == 0 {
                "Remove \"Boiii Server Maker\" from the port forwarding or UPnP list in the router's settings."
            } else {
                "The router closes it by itself later, within a week at most."
            }
        )
    })?;
    log(&format!("Closed UDP port {} on the router.", mapping.external));
    Ok(())
}

/// Closes it for the internet while the server runs on. Returns what is still
/// open: this program closes only what it opened itself.
pub fn make_private(env: &Env, log: &dyn Fn(&str)) -> Option<String> {
    let open = current(env).filter(|_| load(env).gateway.is_none());
    if let Err(why) = try_close(env, log) {
        return Some(format!(
            "{why}\n\nUntil then, whoever knows the address can join. \"Stop server\" ends that."
        ));
    }
    let still = still_open(open.as_ref()).map(str::to_string);
    if still.is_none() {
        log("The server is no longer open to the internet. It keeps running for your home network.");
    }
    still
}

fn still_open(open: Option<&Opening>) -> Option<&'static str> {
    let open = open.filter(|open| open.mapping.is_none() && open.friend_code().is_none())?;
    Some(if open.address.parse::<SocketAddrV4>().is_ok() {
        "The port that you opened in your router yourself is STILL OPEN: whoever knows the address can join \
         until you remove it there or stop the server."
    } else {
        "Your tunnel is STILL OPEN: whoever knows its address can join until you close the tunnel program or \
         stop the server."
    })
}

/// [`stop`] the way a host would: first the countdown and the save for the
/// players, when they are switched on (see [`server::prepare_players`]).
pub fn stop_for_players(env: &Env, log: &dyn Fn(&str)) -> Result<u32> {
    server::prepare_players(env, log);
    stop(env, log)
}

/// Stops the server and closes what [`go`] opened on the router.
pub fn stop(env: &Env, log: &dyn Fn(&str)) -> Result<u32> {
    let stopped = server::stop(env, log);
    close(env, log);
    stopped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::router::fake::{Behaviour, FakeRouter};
    use crate::router::LEASE_SECONDS;
    use crate::settings::Settings;

    const PUBLIC: Ipv4Addr = Ipv4Addr::new(51, 235, 8, 110);

    fn facts() -> Facts {
        Facts {
            port: 27017,
            local_ip: Some(Ipv4Addr::new(192, 168, 1, 20)),
            public_ip: Some(PUBLIC),
            own_address: false,
            router: RouterAnswer::Open { external: 27017, outside: Some(PUBLIC) },
            by_hand: false,
            answered: false,
        }
    }

    fn reason(f: &Facts) -> String {
        match f.verdict() {
            Verdict::Closed(why) => why,
            open => panic!("expected no way in, got {open:?}"),
        }
    }

    #[test]
    fn an_open_port_is_public_and_an_answer_confirms_it() {
        let mut f = facts();
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27017, confirmed: false });
        f.answered = true;
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27017, confirmed: true });

        // Another device had the port: players use the router's port, not the server's.
        f.router = RouterAnswer::Open { external: 27019, outside: None };
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27019, confirmed: true });

        // Forwarded by hand, on a router without UPnP.
        f.router = RouterAnswer::Silent;
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27017, confirmed: true });

        // The lookup service is down: the router knows its address too.
        let f = Facts { public_ip: None, ..facts() };
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27017, confirmed: false });

        // No router at all. An answer to this PC's own address proves nothing.
        let f = Facts { own_address: true, router: RouterAnswer::Silent, answered: true, ..facts() };
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27017, confirmed: false });
    }

    #[test]
    fn no_invite_is_handed_out_that_cannot_work() {
        let shared = Ipv4Addr::new(100, 70, 1, 2);
        let behind_nat = RouterAnswer::Open { external: 27017, outside: Some(shared) };
        let why = reason(&Facts { router: behind_nat, ..facts() });
        assert!(
            why.contains("100.70.1.2") && why.contains("shares") && why.contains("public UDP port"),
            "{why}"
        );

        let vpn = RouterAnswer::Open { external: 27017, outside: Some(Ipv4Addr::new(81, 2, 69, 142)) };
        let why = reason(&Facts { router: vpn, ..facts() });
        assert!(why.contains("VPN") && why.contains("81.2.69.142"), "{why}");

        let why = reason(&Facts { router: RouterAnswer::Silent, ..facts() });
        assert!(why.contains("UPnP") && why.contains("UDP port 27017 to 192.168.1.20"), "{why}");
        let why = reason(&Facts { router: RouterAnswer::Refused("not today".into()), ..facts() });
        assert!(why.contains("not today"), "{why}");

        let offline = Facts { public_ip: None, router: RouterAnswer::Silent, ..facts() };
        assert!(reason(&offline).contains("online"));
    }

    #[test]
    fn a_port_that_was_forwarded_by_hand() {
        // The router says nothing, and does not let this PC in from inside.
        let mut f = Facts { router: RouterAnswer::Silent, ..facts() };
        let why = reason(&f);
        assert!(why.contains("No automatic mapping") && why.contains("192.168.1.20"));
        assert!(!why.contains("by hand") && !why.contains("tunnel"));
        f.by_hand = true;
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27017, confirmed: false });
        f.answered = true;
        assert_eq!(f.verdict(), Verdict::Open { ip: PUBLIC, port: 27017, confirmed: true });
        let ask = Plan { agreed_before: false, by_hand: true, ..a_plan() }.question().unwrap();
        assert!(ask.contains("Nothing on your router") && !ask.contains("is asked to send"), "{ask}");

        // Closing it is not up to this program then.
        let own =
            Opening { discover: false, address: "51.235.8.110:27017".into(), port: 27017, mapping: None };
        assert!(still_open(Some(&own)).unwrap().contains("in your router yourself is STILL OPEN"));
        let tunnel = Opening { address: "x.joinmc.link:1".into(), ..own.clone() };
        assert!(still_open(Some(&tunnel)).unwrap().contains("tunnel is STILL OPEN"));
        let mapping = Mapping { external: 27017, opened_at: 1, lease: 0, way: Way::Upnp };
        assert_eq!(still_open(Some(&Opening { mapping: Some(mapping), ..own })), None);

        // The provider gave the router another address.
        let open =
            |address: &str| Opening { discover: false, address: address.into(), port: 27017, mapping: None };
        let other = Ipv4Addr::new(51, 235, 9, 7);
        let before = open("51.235.8.110:27017");
        assert_eq!(moved_to(&before, 27017, || Some(other)), Some(open("51.235.9.7:27017")));
        assert_eq!(moved_to(&before, 27017, || Some(PUBLIC)), None);
        assert_eq!(moved_to(&before, 27017, || None), None, "offline for a moment");
        // The server was started on another port since.
        let moved = Opening { port: 27020, ..open("51.235.8.110:27020") };
        assert_eq!(moved_to(&before, 27020, || Some(PUBLIC)), Some(moved));
        assert_eq!(moved_to(&open("x.joinmc.link:1"), 27020, || panic!("a tunnel has a name")), None);
    }

    fn a_plan() -> Plan {
        Plan {
            port: 27017,
            firewall: Firewall::Allowed(1),
            gateway: None,
            change_firewall: true,
            tunnel: None,
            agreed_before: true,
            approval_changed: false,
            remember: true,
            by_hand: false,
            listed: true,
            has_password: true,
            menu: false,
            menu_for_everyone: true,
            restart: false,
        }
    }

    #[test]
    fn asks_only_when_there_is_something_new_to_agree_to() {
        assert_eq!(a_plan().question(), None, "after the first time it is one click");

        let first = Plan { agreed_before: false, ..a_plan() }.question().unwrap();
        assert!(first.contains("UDP port 27017") && first.contains("public internet address"));
        assert!(!first.contains("Firewall"), "the rule is there already: {first}");

        let rule = Plan { firewall: Firewall::NoRule, ..a_plan() };
        assert!(rule.question().unwrap().contains("lets players reach boiii.exe"));
        let blocked = Plan { firewall: Firewall::Blocked, ..a_plan() };
        assert!(blocked.question().unwrap().contains("replaced"));
        assert_eq!(Plan { change_firewall: false, ..rule.clone() }.question(), None);
        assert_eq!(Plan { firewall: Firewall::Off, ..a_plan() }.question(), None);

        let tunnel = Plan { tunnel: Some("x.joinmc.link:1".into()), ..rule };
        assert_eq!(tunnel.question(), None, "a tunnel needs neither firewall nor router");
        let first_tunnel = Plan { agreed_before: false, ..tunnel }.question().unwrap();
        assert!(first_tunnel.contains("x.joinmc.link:1") && !first_tunnel.contains("Firewall"));
    }

    #[test]
    fn warns_before_remembering_an_unrestricted_menu() {
        let open_menu = Plan { menu: true, has_password: false, ..a_plan() };
        assert!(Plan { agreed_before: false, ..open_menu.clone() }
            .question()
            .unwrap()
            .contains("open to EVERYONE"));
        assert!(open_menu.question().is_none());
        assert!(Plan { remember: false, ..open_menu.clone() }.question().is_some());
        assert_eq!(Plan { has_password: true, ..open_menu.clone() }.question(), None);
        let names = Plan { menu_for_everyone: false, ..open_menu };
        assert_eq!(names.question(), None);
        assert!(Plan { agreed_before: false, ..names }.question().unwrap().contains("same name"));
    }

    fn env_in(dir: &std::path::Path, settings: Settings) -> Env {
        Env::new(settings, dir.to_path_buf(), Vec::new())
    }

    #[test]
    fn a_password_typed_after_the_start_needs_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let open = Settings { menu: true, ..Default::default() };
        let env = env_in(tmp.path(), open.clone());
        std::fs::write(tmp.path().join(crate::settings::STARTED_WITH), serde_json::to_string(&open).unwrap())
            .unwrap();
        let mut status = server::status(&env);
        (status.state, status.managed) = (State::Running, true);
        assert!(!runs_with_other_access(&env, &status));
        for change in [
            Settings { password: "new".into(), ..open.clone() },
            Settings { menu: false, ..open.clone() },
            Settings { menu_players: "Joe".into(), ..open.clone() },
        ] {
            assert!(runs_with_other_access(&env_in(tmp.path(), change), &status));
        }
        // Not read by a server without the menu, or by one that does not run.
        let other_map = Settings { map: "zm_tomb".into(), ..open.clone() };
        assert!(!runs_with_other_access(&env_in(tmp.path(), other_map), &status));
        status.state = State::Stopped;
        let changed = Settings { password: "new".into(), ..open };
        assert!(!runs_with_other_access(&env_in(tmp.path(), changed), &status));
        let asks = Plan { restart: true, ..a_plan() }.question().unwrap();
        assert!(asks.contains("is restarted"), "also when it was agreed to before");
    }

    #[test]
    fn repeat_approval_is_scoped_to_the_host_and_access_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = env_in(
            tmp.path(),
            Settings { menu: true, password: "private-example".into(), ..Default::default() },
        );
        let saved = Saved { gateway: None, approval: approval(&env), open: None };
        store(&env, &saved).unwrap();
        assert!(!std::fs::read_to_string(file(&env)).unwrap().contains("private-example"));
        let repeat = |env: &Env| plan(env, false, &|_| {}).question().is_none();
        assert!(repeat(&env));
        env.settings.map = "zm_another".into();
        assert!(repeat(&env));
        let original = env.settings.clone();
        for change in [
            Settings { port: 41999, ..original.clone() },
            Settings { listed: !original.listed, ..original.clone() },
            Settings { server_name: "another host".into(), ..original.clone() },
            Settings { password: String::new(), ..original.clone() },
            Settings { menu_players: "Joe".into(), ..original.clone() },
            Settings { remember_public: false, ..original.clone() },
        ] {
            env.settings = change;
            assert!(plan(&env, false, &|_| {}).approval_changed);
            assert!(!repeat(&env));
        }
        env.settings = original;
        std::fs::write(file(&env), r#"{"agreed":true}"#).unwrap();
        assert!(!repeat(&env));
    }

    #[test]
    fn community_plan_skips_router_setup_and_separates_approval() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_in(tmp.path(), Settings { remember_public: true, ..Settings::default() });
        let planned = make_plan(&env, true, &|_| {}, true);
        assert_eq!(planned.gateway, Some(crate::gateway::community_id()));
        assert!(!planned.change_firewall && !planned.needs_rule());
        assert_ne!(approval_for(&env, true), approval(&env));
        assert!(!tmp.path().join("gateway.json").exists());
    }

    #[test]
    fn gateway_mode_skips_firewall_and_fails_closed_without_pairing() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_in(tmp.path(), Settings { use_gateway: true, ..Settings::default() });
        let plan = plan(&env, true, &|_| {});
        assert!(!plan.change_firewall);
        assert!(plan.gateway.is_some());
        assert!(!is_announced(&env));
        assert!(matches!(open_up(&env, &plan, &|_| {}), Err(e) if e.to_string().contains("gateway.json")));
    }

    #[test]
    fn only_the_public_pcp_endpoint_is_eligible_for_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = env_in(tmp.path(), Settings::default());
        let mapping = Mapping { external: 31000, opened_at: now(), lease: 3600, way: Way::Pcp([8; 12]) };
        let open = Opening {
            discover: false,
            address: format!("{PUBLIC}:31000"),
            port: 27017,
            mapping: Some(mapping),
        };
        store(&env, &Saved { gateway: None, approval: approval(&env), open: Some(open.clone()) }).unwrap();
        assert_eq!(current(&env), Some(open));
        assert!(is_announced(&env));
        env.settings.listed = false;
        assert!(!is_announced(&env));
        env.settings.listed = true;
        let invite = Opening { discover: false, address: "123456789012".into(), port: 27017, mapping: None };
        store(&env, &Saved { gateway: None, approval: approval(&env), open: Some(invite) }).unwrap();
        assert!(!is_announced(&env));
        let mut saved = load(&env);
        saved.open.as_mut().unwrap().discover = true;
        store(&env, &saved).unwrap();
        assert!(is_announced(&env));
        env.settings.listed = false;
        assert!(!is_announced(&env));
    }

    #[test]
    fn the_open_port_is_remembered_and_agreement_outlives_it() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_in(tmp.path(), Settings::default());
        assert_eq!((current(&env), load(&env).approval.is_some()), (None, false));

        // Forwarded by hand, so closing has nothing to ask the router.
        let open =
            Opening { discover: false, address: "51.235.8.110:27017".into(), port: 27017, mapping: None };
        store(&env, &Saved { gateway: None, approval: approval(&env), open: Some(open.clone()) }).unwrap();
        assert_eq!(current(&env), Some(open));
        close(&env, &|_| {});
        assert_eq!((current(&env), load(&env).approval.is_some()), (None, true));

        std::fs::write(file(&env), "{ broken").unwrap();
        assert_eq!(load(&env), Saved::default());
    }

    #[test]
    fn a_code_that_nobody_can_use_is_not_handed_out() {
        // Nothing serves the line here, as after an update of the program.
        let tmp = tempfile::tempdir().unwrap();
        let env = env_in(tmp.path(), Settings::default());
        assert!(env.settings.listed);
        let mut findings = Vec::new();
        let code = open_for_friends(&env, 27017, "No port.".into(), &mut findings, &|_| {}).unwrap();
        assert_eq!(code, None);
        assert!(findings.iter().any(|(level, text)| *level == Level::Warn && text.contains("started again")));
        assert!(current(&env).is_some_and(|open| open.discover), "BOIII's list is tried all the same");
    }

    #[test]
    fn a_friend_code_follows_the_server_to_another_port() {
        let open = Opening { discover: true, address: "123456789012".into(), port: 27017, mapping: None };
        assert_eq!(moved_to(&open, 27017, || panic!("no need to ask")), None);
        let moved = moved_to(&open, 27018, || panic!("no need to ask")).unwrap();
        assert_eq!(moved, Opening { port: 27018, ..open });
    }

    #[test]
    fn the_note_about_an_open_port_outlives_a_file_that_cannot_be_read() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_in(tmp.path(), Settings::default());
        let open =
            Opening { discover: false, address: "51.235.8.110:27017".into(), port: 27017, mapping: None };
        store(&env, &Saved { gateway: None, approval: approval(&env), open: Some(open.clone()) }).unwrap();
        let held = fsutil::open_alone(&file(&env)).unwrap();
        let error = close_port(&env, &|_| {}).unwrap_err();
        assert!(error.contains("could not be looked up"), "{error}");
        assert!(keep_open(&env, &|_| {}).is_err());
        drop(held);
        assert_eq!(load(&env), Saved { gateway: None, approval: approval(&env), open: Some(open) });
    }

    #[test]
    fn a_dropped_port_is_not_taken_from_someone_else() {
        let week = Mapping { external: 27017, opened_at: 1000, lease: LEASE_SECONDS, way: Way::Upnp };
        assert!(week.still_ours(1000 + u64::from(LEASE_SECONDS) - 1));
        assert!(!week.still_ours(1000 + u64::from(LEASE_SECONDS)));
        assert!(Mapping { lease: 0, ..week }.still_ours(u64::MAX));
    }

    #[test]
    fn renewing_follows_the_server_port_and_the_address() {
        let fake = FakeRouter::start(Behaviour { outside: PUBLIC.to_string(), ..Default::default() });
        let router = fake.find();
        let mapping = Mapping { external: 27019, opened_at: 0, lease: 0, way: Way::Upnp };
        let open = Opening {
            discover: false,
            address: "9.9.9.9:27019".into(),
            port: 27017,
            mapping: Some(mapping.clone()),
        };

        // The router restarted and forgot the port; the provider gave out a new address.
        let renewed = renew(&router, &open, &mapping, 27017, 500, || Some(PUBLIC)).unwrap();
        assert_eq!(renewed.address, "51.235.8.110:27019", "players keep the same port");
        assert_eq!(fake.mappings.lock().unwrap().get(&27019).map(|m| m.1), Some(27017));

        // The server was restarted on another port.
        let mapping = renewed.mapping.clone().unwrap();
        assert_eq!((mapping.opened_at, mapping.lease), (500, LEASE_SECONDS));
        let moved = renew(&router, &renewed, &mapping, 27030, 600, || panic!("the same address")).unwrap();
        assert_eq!((moved.address.as_str(), moved.port), ("51.235.8.110:27030", 27030));
        let ports: Vec<u16> = fake.mappings.lock().unwrap().keys().copied().collect();
        assert_eq!(ports, [27030], "the old port is closed");
    }

    #[test]
    fn a_new_address_from_the_router_needs_a_second_opinion() {
        let fake = FakeRouter::start(Behaviour { outside: PUBLIC.to_string(), ..Default::default() });
        let router = fake.find();
        let mapping = Mapping { external: 27017, opened_at: 0, lease: 0, way: Way::Upnp };
        let open = Opening {
            discover: false,
            address: "9.9.9.9:27017".into(),
            port: 27017,
            mapping: Some(mapping.clone()),
        };
        let other = Some(Ipv4Addr::new(9, 9, 9, 9));
        for (seen, address) in
            [(other, "9.9.9.9:27017"), (None, "9.9.9.9:27017"), (Some(PUBLIC), "51.235.8.110:27017")]
        {
            assert_eq!(renew(&router, &open, &mapping, 27017, 5, || seen).unwrap().address, address);
        }
    }

    #[test]
    fn a_server_closed_while_the_router_was_asked_stays_closed() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_in(tmp.path(), Settings::default());
        let fake = FakeRouter::start(Behaviour { outside: PUBLIC.to_string(), ..Default::default() });
        let router = fake.find();
        let ports = || fake.mappings.lock().unwrap().keys().copied().collect::<Vec<u16>>();
        let mapping = Mapping { external: 27017, opened_at: now(), lease: 0, way: Way::Upnp };
        let open = Opening {
            discover: false,
            address: format!("{PUBLIC}:27017"),
            port: 27017,
            mapping: Some(mapping.clone()),
        };
        let renewed = renew(&router, &open, &mapping, 27017, now() + 9, || None).unwrap();

        store(&env, &Saved { gateway: None, approval: approval(&env), open: Some(open.clone()) }).unwrap();
        assert_eq!(note_renewed(&env, &open, &renewed, Some(&router)), Ok(true));
        assert_eq!((load(&env).open, ports()), (Some(renewed.clone()), vec![27017]));

        // Opened anew with the same port: that one is in use.
        assert_eq!(note_renewed(&env, &open, &renewed, Some(&router)), Ok(false));
        assert_eq!(ports(), [27017]);

        // Held by another program: that says nothing, so the port stays open.
        let held = fsutil::open_alone(&file(&env)).unwrap();
        assert!(note_renewed(&env, &open, &renewed, Some(&router)).is_err());
        drop(held);
        assert_eq!((load(&env).open, ports()), (Some(renewed.clone()), vec![27017]));

        store(&env, &Saved { gateway: None, approval: approval(&env), open: None }).unwrap();
        assert_eq!(note_renewed(&env, &open, &renewed, Some(&router)), Ok(false));
        assert_eq!((load(&env).open, ports()), (None, vec![]));
    }

    #[test]
    fn starting_a_server_that_runs_does_not_close_it() {
        let tmp = tempfile::tempdir().unwrap();
        let env = env_in(tmp.path(), Settings::default());
        // This process stands in for the server.
        let this = crate::proc::info(std::process::id()).unwrap();
        let run = serde_json::json!({
            "pid": std::process::id(), "created": this.created, "exe": std::env::current_exe().unwrap(),
            "port": 27017, "map": "zm_zod", "log": tmp.path().join("server-1.log"),
        });
        std::fs::write(env.run_file(), run.to_string()).unwrap();
        assert_eq!(server::status(&env).state, State::Starting);
        let open =
            Opening { discover: false, address: format!("{PUBLIC}:27017"), port: 27017, mapping: None };
        store(&env, &Saved { gateway: None, approval: approval(&env), open: Some(open.clone()) }).unwrap();

        let error = start_at_home(&env, &|_| {}).unwrap_err().to_string();
        assert!(error.contains("already running"), "{error}");
        assert_eq!(current(&env), Some(open), "players on the internet still get in");
    }

    #[test]
    fn says_when_the_way_in_leads_to_another_port() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = env_in(tmp.path(), Settings::default());
        assert_eq!(cut_off(&env, 27018), None, "the router is asked for the port the server got");
        env.settings.port_forwarded = true;
        assert_eq!(cut_off(&env, 27017), None);
        let (level, text) = cut_off(&env, 27018).unwrap();
        assert!(level == Level::Warn && text.contains("your router leads to 27017"), "{text}");
    }

    #[test]
    fn an_address_nobody_can_reach_is_never_shown() {
        let tmp = tempfile::tempdir().unwrap();
        let env = Env::new(Settings::default(), tmp.path().to_path_buf(), Vec::new());
        for (address, shown) in [
            ("51.235.8.110:27017", true),
            ("abc.playit.gg:1234", true),
            ("0.0.0.0:27017", false),
            ("100.72.1.9:27017", false),
            ("192.168.0.2:27017", false),
        ] {
            let mapping = Some(Mapping { external: 27017, opened_at: now(), lease: 0, way: Way::Upnp });
            let open = Some(Opening { discover: false, address: address.into(), port: 27017, mapping });
            store(&env, &Saved { gateway: None, approval: approval(&env), open: open.clone() }).unwrap();
            assert_eq!(current(&env).is_some(), shown, "{address}");
            assert_eq!(load(&env).open, open, "still known, so that Stop closes the port");
        }
    }

    #[test]
    fn a_refusal_with_upnp_is_not_the_last_word() {
        use crate::natpmp::fake;
        let refuses = || FakeRouter::start(Behaviour { refuse: Some(606), ..Default::default() });
        let how = fake::Behaviour { longest: 7200, ..Default::default() };
        let (at, ports) = fake::start(how);
        let (router, opened) = open_with(refuses().find(), || Router::find_natpmp_at(at), 27017, 27017);
        assert_eq!((router.way(), opened.unwrap().external), (Way::NatPmp, 27017));
        assert_eq!(ports.lock().unwrap().len(), 1);

        // Neither: the first reason counts.
        let (router, opened) = open_with(refuses().find(), || None, 27017, 27017);
        assert_eq!((router.way(), opened.is_err()), (Way::Upnp, true));

        // UPnP agrees: nobody else is asked.
        let agrees = FakeRouter::start(Behaviour::default());
        let (router, opened) = open_with(agrees.find(), || panic!("not needed"), 27017, 27017);
        assert_eq!((router.way(), opened.is_ok()), (Way::Upnp, true));
    }

    #[test]
    fn the_answer_of_another_pc_is_not_this_server() {
        let info = |name: &str, players: &str| -> BTreeMap<String, String> {
            let pairs = [("hostname", name), ("sv_maxclients", "4"), ("clients", players)];
            pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
        };
        assert!(same_server(&info("Mine", "0"), &info("Mine", "1")), "somebody joined in between");
        assert!(!same_server(&info("Mine", "0"), &info("Theirs", "0")));
    }
}
