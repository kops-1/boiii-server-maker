//! Slow work on worker threads, and the messages they send back to the window.
//!
//! The window never blocks: a job runs on its own thread with a copy of the
//! settings and reports through [`Message`]s, which [`App::handle_messages`]
//! applies at the start of the next frame.

use crate::actions::ask;
use crate::i18n::{tl, tlf};
use crate::shell::{call_for_attention, open_url};
use crate::{App, Dialog, Discovery, Tab, Vitals};
use bsm_core::background::TakeOver;
use bsm_core::caretaker::{self, Caretaker, Players};
use bsm_core::left_out::{self, LeftOut};
use bsm_core::netcheck::Level;
use bsm_core::newer::Newer;
use bsm_core::public::{self, Opening};
use bsm_core::script_errors::ScriptError;
use bsm_core::server::{self, CheckState, Env, Mended, Seen, State, Status};
use bsm_core::server_log::{self, Line, Tone};
use bsm_core::settings::{self, OnDisk, Settings};
use bsm_core::steam::ServerTool;
use bsm_core::{
    antivirus, boiii, crash, fsutil, live, net, paths, proc, saves, scores, script_mods, sent_invite, update,
    Error, APP_TITLE,
};
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// What a job returns; an error is shown to the user in a dialog.
pub type JobResult = Result<(), Error>;

/// What a worker thread can tell the window.
pub enum Message {
    /// A line (or several) for the Log tab.
    Log(String),
    /// What the server wrote.
    ServerLog(Vec<Line>),
    /// What the server answered to a command.
    Answer(String),
    /// A fresh look at the PC finished.
    Discovered(Discovery),
    /// The status poller's latest view of the server.
    Status(Status),
    /// The server was opened to the internet, or closed again.
    /// The server is down, and is started again as soon as that works.
    Retrying(bool),
    Public(Option<Opening>),
    Listing(u64, bsm_core::netcheck::Listing),
    /// Whether the friend code works, and this PC's address at home and outside.
    Line(bool, Option<std::net::Ipv4Addr>, Option<std::net::Ipv4Addr>),
    /// Who is in the game, or why that cannot be told.
    Players(Instant, Players),
    /// Memory and age of the server process.
    Vitals(Option<Vitals>),
    /// What the running server was started with.
    StartedWith(Option<Box<Settings>>),
    /// What the server goes without, because it ended the map.
    LeftOut(Vec<LeftOut>),
    /// The internet address in the invite that the user copied, if the server
    /// is not there any more.
    OldInvite(Option<String>),
    /// The newer version of this program, if there is one.
    Update(Option<String>),
    /// Maps and mods of the running server that have a newer version.
    Newer(Vec<Newer>),
    /// The server crashed and was started again.
    Mended(Option<Mended>),
    /// Mistakes in the scripts of the running server.
    ScriptErrors(Vec<(ScriptError, Option<String>)>),
    /// This PC joined or left a network.
    Addresses(Vec<net::Addr>),
    /// How far Steam is with the server files.
    Tool(ServerTool),
    /// The server files have come.
    FilesCame,
    /// A job failed; shown as a dialog and logged.
    Error(String),
    /// A notice with a title, shown as a dialog.
    Info(String, String),
    /// A question; the worker waits for the answer on `reply`.
    AskYesNo {
        title: String,
        text: String,
        yes: &'static str,
        no: &'static str,
        reply: Sender<bool>,
    },
    /// Put this text on the clipboard.
    Clipboard(String),
    /// Results of the network check.
    NetFindings(Vec<(Level, String)>),
    /// A map picture was made (or could not be): map name and file.
    Picture(String, Option<PathBuf>),
    /// The scoreboard changed because a game finished.
    Scores(Vec<scores::Game>),
    /// The list of saved games changed.
    Saves(Vec<saves::Save>),
    /// What the in-game script last reported (live actions).
    Live(Option<live::LiveStatus>),
    /// A live command finished: the log line (English) and the toast text.
    LiveDone(String, String),
    /// What is in the settings file, and when that was looked up.
    OnDisk(Instant, OnDisk),
    /// The settings file is there and cannot be read now.
    Unreadable(String),
    /// Switch to this tab.
    GoTo(Tab),
    /// The running job is over.
    Done,
    /// Close the window; the server is stopped.
    Close,
}

/// Looks at the PC: what is installed, what is missing, which maps and mods exist.
pub fn scan_pc(settings: Settings) -> Discovery {
    let env = Env::discover(settings);
    let checks = server::checks(&env);
    let content = env.content();
    let ready = checks
        .iter()
        .filter(|c| matches!(c.name, "Server files" | "BOIII client" | "Zombies files"))
        .all(|c| c.state == CheckState::Ok);
    Discovery {
        checks,
        maps: content.maps,
        mods: content.mods,
        script_mods: script_mods::list(&env.data_dir),
        by_hand: script_mods::placed_by_hand(&env.server_dir),
        server_dir: env.server_dir.clone(),
        game_dir: env.game_dir.clone(),
        ready,
        server_boiii: boiii::version_of(&env.client_exe()),
        server_files: env.has_server_files(),
        tool: ServerTool::find(&env.libraries),
    }
}

/// The job that changes nothing.
const LOOK: &str = "Checking this PC";

/// The Log tab keeps at most this many lines.
const MAX_LOG_LINES: usize = 3000;

/// The Proton VPN port is checked every this many polls (about 30 seconds).
const VPN_CHECK_ROUNDS: u32 = 15;

/// Keeps memory bounded on servers that run for days.
fn shorten<T>(log: &mut Vec<T>) {
    if log.len() > MAX_LOG_LINES {
        log.drain(..log.len() - MAX_LOG_LINES * 2 / 3);
    }
}

/// Remember only the current session. The first roster establishes who was
/// already present. A missed poll cannot bridge two separate connections.
#[derive(Default)]
struct JoinWatch {
    existing: Option<Vec<String>>,
    pending: Vec<(String, Instant)>,
    observed: bool,
}

impl JoinWatch {
    fn sample(&mut self, now: Instant, players: Option<&[crate::Player]>) -> bool {
        if self.observed {
            return false;
        }
        let Some(players) = players else {
            self.pending.clear();
            return false;
        };
        let Some(existing) = &mut self.existing else {
            self.existing = Some(players.iter().map(|p| p.id.clone()).collect());
            return false;
        };
        existing.retain(|id| players.iter().any(|p| p.id == *id));
        let previous = std::mem::take(&mut self.pending);
        for player in players {
            if !player.different_public_ip
                || !player.connected_public_peer()
                || existing.contains(&player.id)
                || player.id == "0"
            {
                continue;
            }
            let start = previous.iter().find(|(id, _)| id == &player.id).map(|(_, at)| *at);
            if let Some(at) = start {
                let elapsed = now.saturating_duration_since(at);
                if (Duration::from_secs(4)..=Duration::from_secs(15)).contains(&elapsed) {
                    self.observed = true;
                    self.pending.clear();
                    self.existing = None;
                    return true;
                }
                if elapsed < Duration::from_secs(4) {
                    self.pending.push((player.id.clone(), at));
                    continue;
                }
            }
            self.pending.push((player.id.clone(), now));
        }
        false
    }
}

/// One check at a time for a particular server process and advertised address.
/// Ignore a late reply after Stop, a move, or switching off the list.
#[derive(Default)]
pub(crate) struct ListingCheck {
    key: Option<(Option<u32>, u16, Option<std::net::SocketAddrV4>)>,
    generation: u64,
    next: Option<Instant>,
    pub state: Option<bsm_core::netcheck::Listing>,
    /// This PC's address at home, and the one the internet sees.
    network: (Option<std::net::Ipv4Addr>, Option<std::net::Ipv4Addr>),
    joins: JoinWatch,
    pub listed_after_join: bool,
}

impl ListingCheck {
    pub fn saw_join(&self) -> bool {
        self.joins.observed
    }

    fn sample(&mut self, now: Instant, players: Option<&[crate::Player]>) -> bool {
        if self.key.is_none() || !self.joins.sample(now, players) {
            return false;
        }
        // Require a fresh list response after the second player sample.
        // Any request that started before this observation is stale.
        self.generation += 1;
        self.next = Some(Instant::now());
        true
    }

    /// Whatever was found out before a change of the network is not true any
    /// more. `outside` is None while nobody knows it, which is no change yet.
    fn network_is(&mut self, home: Option<std::net::Ipv4Addr>, outside: Option<std::net::Ipv4Addr>) {
        let before = self.network;
        self.network = (home, outside.or(before.1));
        if home != before.0 || (before.1.is_some() && self.network.1 != before.1) {
            // The next look starts afresh.
            self.key = None;
            self.state = None;
        }
    }

    fn poll(&mut self, status: &Status, open: Option<&Opening>, settings: &Settings, tx: &Sender<Message>) {
        let key = open
            .filter(|o| {
                status.state == State::Running
                    && o.port == status.port
                    && settings.listed
                    && settings.tunnel_address().is_none()
                    && !bsm_core::router::is_trial()
            })
            .and_then(|o| if o.discover { Some(None) } else { o.address.parse().ok().map(Some) })
            .map(|addr| (status.pid, status.port, addr));
        if self.key != key {
            self.key = key;
            self.generation += 1;
            self.state = None;
            self.joins = JoinWatch::default();
            self.listed_after_join = false;
            self.next = Some(Instant::now() + Duration::from_secs(6));
        }
        let Some((_, _, endpoint)) = key else { return };
        if !self.next.is_some_and(|when| Instant::now() >= when) {
            return;
        }
        self.next = None;
        let generation = self.generation;
        let info = status.info.clone();
        let protocol = info.get("protocol").and_then(|s| s.parse().ok()).unwrap_or(8);
        let tx = tx.clone();
        std::thread::spawn(move || {
            let state = match endpoint {
                Some(endpoint) => bsm_core::netcheck::listing(endpoint, protocol),
                None => bsm_core::netcheck::mobile_listing(&paths::data_dir(), &info),
            };
            let _ = tx.send(Message::Listing(generation, state));
        });
    }

    fn accept(&mut self, generation: u64, state: bsm_core::netcheck::Listing) {
        if generation == self.generation {
            self.state = Some(state);
            self.listed_after_join = self.saw_join() && state == bsm_core::netcheck::Listing::Listed;
            let seconds = if state == bsm_core::netcheck::Listing::Listed { 120 } else { 45 };
            self.next = Some(Instant::now() + Duration::from_secs(seconds));
        }
    }
}

// A map change or missed query can temporarily put a running process back in Starting.
fn became_ready(
    seen: &mut Option<u32>,
    previous: Option<State>,
    state: State,
    managed_pid: Option<u32>,
) -> bool {
    if state == State::Stopped {
        *seen = None;
    }
    if state != State::Running || managed_pid.is_none() || *seen == managed_pid {
        return false;
    }
    *seen = managed_pid;
    previous.is_some()
}

impl App {
    // Start the toast timer on return to BSM. Recheck status in case the host
    // stopped or restarted the game while the window was in the background.
    pub(crate) fn show_status_alert(&mut self) {
        self.pending_status_alert = false;
        let Some(status) = &self.status else { return };
        let name = status.info.get("hostname").unwrap_or(&self.settings.server_name);
        if status.stopped_by.is_some() {
            self.toast(tlf("{} needs attention", &[name]));
        } else if status.state == State::Running && status.managed && status.pid == self.ready_pid {
            self.toast(tlf("{} is running locally", &[name]));
        }
    }

    /// Keeps the status header, saved games and scoreboard up to date for as
    /// long as the window is open.
    pub(crate) fn start_status_poller(&self, ctx: egui::Context) {
        let tx = self.tx.clone();
        let mut last_saves: Option<Vec<saves::Save>> = None;
        let mut round = 0u32;
        let mut warned_port: Option<u16> = None;
        let mut last_open: Option<Opening> = None;
        let mut last_line = None;
        let mut last_old_invite = None;
        let mut last_addresses = self.addresses.clone();
        let mut care = Caretaker::default();
        let mut take_over = TakeOver::default();
        let mut game_log = scores::Follower::default();
        let mut last_vitals: Option<Vitals> = None;
        let mut last_start: Option<Settings> = None;
        let mut last_left_out = Vec::new();
        let mut last_errors = 0;
        let mut last_newer = Vec::new();
        let mut last_mended = None;
        let mut last_retrying = false;
        let players_visible = self.players_visible.clone();
        let mut settings = settings::Follower::default();
        let mut look = move || {
            let data = paths::data_dir();
            let (at, disk) = (Instant::now(), OnDisk::read(&data));
            // `bsm`, or a restart that found the port taken, may have changed something.
            let news = match &disk {
                Ok(disk) => Message::OnDisk(at, disk.clone()),
                Err(e) => Message::Unreadable(e.to_string()),
            };
            if tx.send(news).is_err() {
                return false; // the window is gone
            }
            for damage in fsutil::damage_news() {
                let _ = tx.send(Message::Log(damage));
            }
            ctx.request_repaint();
            let Ok(now) = settings.take(disk, &data) else { return true };
            let env = Env::new(now, data, Vec::new());
            let status = server::status(&env);
            let running_port = (status.state != State::Stopped).then_some(status.port);
            if tx.send(Message::Status(status.clone())).is_err() {
                return false; // the window is gone
            }
            let addresses = net::addresses();
            if addresses != last_addresses {
                let _ = tx.send(Message::Addresses(addresses.clone()));
                last_addresses = addresses;
            }
            let home = net::default_local_ip();
            let line = (bsm_core::direct::is_known(&env.data_dir), home, public::seen_from_outside(&env));
            if last_line != Some(line) {
                let _ = tx.send(Message::Line(line.0, line.1, line.2));
                last_line = Some(line);
            }
            let open = public::current(&env);
            if open != last_open {
                let _ = tx.send(Message::Public(open.clone()));
                last_open = open.clone();
            }
            let old_invite = sent_invite::outdated(&env, open.as_ref());
            if old_invite != last_old_invite {
                let _ = tx.send(Message::OldInvite(old_invite.clone()));
                last_old_invite = old_invite;
            }
            let log = |line: &str| {
                let _ = tx.send(Message::Log(line.to_string()));
            };
            take_over.look(&mut care, &env.data_dir, &log);
            let players = care.look(
                &env,
                &status,
                open.as_ref(),
                players_visible.load(Ordering::Relaxed) || public::is_announced(&env),
                &log,
            );
            if care.is_retrying() != last_retrying {
                last_retrying = care.is_retrying();
                let _ = tx.send(Message::Retrying(last_retrying));
            }
            // Identical consecutive status replies are independent evidence.
            if let Some(players) = players {
                let _ = tx.send(Message::Players(Instant::now(), players));
            }

            let vitals = status.pid.filter(|_| status.managed).and_then(proc::info).and_then(|process| {
                let started = proc::since_1970(process.created);
                proc::memory(process.pid).map(|memory| Vitals { memory, started })
            });
            if vitals != last_vitals {
                let _ = tx.send(Message::Vitals(vitals));
                last_vitals = vitals;
            }
            let start = vitals.and_then(|_| server::started_with(&env));
            if start != last_start {
                let _ = tx.send(Message::StartedWith(start.clone().map(Box::new)));
                last_start = start;
            }
            let left_out = left_out::list(&env.data_dir, &env.settings);
            if left_out != last_left_out {
                let _ = tx.send(Message::LeftOut(left_out.clone()));
                last_left_out = left_out;
            }
            if care.newer_versions() != last_newer {
                last_newer = care.newer_versions().to_vec();
                let _ = tx.send(Message::Newer(last_newer.clone()));
            }
            // Also by the part in the background, before this window was opened.
            let mended = server::load_run(&env).and_then(|run| run.mended);
            if mended != last_mended {
                let _ = tx.send(Message::Mended(mended));
                last_mended = mended;
            }
            let errors = care.script_errors();
            if errors.len() != last_errors {
                let owner = |e: &ScriptError| script_mods::owner(&env.server_dir, &e.file);
                let errors = errors.iter().map(|e| (e.clone(), owner(e))).collect();
                let _ = tx.send(Message::ScriptErrors(errors));
                last_errors = care.script_errors().len();
            }

            // Proton VPN can hand out a new forwarded port after a reconnect;
            // friends then cannot reach the running server until it restarts.
            if round.is_multiple_of(VPN_CHECK_ROUNDS) {
                if let (Some(port), Some(fwd)) = (running_port, bsm_core::vpn::proton_forwarded()) {
                    if port != fwd.internal && warned_port != Some(fwd.internal) {
                        warned_port = Some(fwd.internal);
                        // The log is in English; the dialog looks the text up.
                        let text = format!(
                            "Proton VPN now forwards port {}, but the server runs on port {port}. Friends cannot reach it until you press Restart: the server then uses the new port. Send friends the new invite afterwards.",
                            fwd.internal
                        );
                        let _ = tx.send(Message::Log(text.clone()));
                        let _ = tx.send(Message::Info("Proton VPN port changed".into(), text));
                    }
                }
            }
            round = round.wrapping_add(1);

            // Saved games are written by the game; show new ones as they appear.
            let saves = saves::list(&env.server_dir);
            if last_saves.as_ref() != Some(&saves) {
                let _ = tx.send(Message::Saves(saves.clone()));
                last_saves = Some(saves);
            }

            // The in-game script's status, for the live actions.
            let _ = tx.send(Message::Live(live::status(&env.server_dir)));

            // Finished games the server wrote to its log go onto the scoreboard,
            // if it is switched on.
            if env.settings.scoreboard && game_log.import(&env.server_dir, &env.data_dir).unwrap_or(0) > 0 {
                let _ = tx.send(Message::Scores(scores::load(&env.data_dir)));
            }

            ctx.request_repaint();
            true
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let log = |line: &str| drop(tx.send(Message::Log(line.to_string())));
            caretaker::keep_looking(log, &mut look);
        });
    }

    /// Looks once a day whether there is a newer version of this program.
    pub(crate) fn start_update_look(&self, ctx: egui::Context) {
        let tx = self.tx.clone();
        std::thread::spawn(move || loop {
            let data = paths::data_dir();
            let found = crash::contained(|| {
                let settings = Settings::read(&data);
                let wanted = settings.is_ok_and(|(s, _)| s.look_for_updates) && update::is_due(&data);
                wanted.then(|| update::look(&data).ok()).flatten()
            });
            // Without an answer (no internet, perhaps) it is asked again later.
            if let Ok(Some(version)) = found {
                if tx.send(Message::Update(version)).is_err() {
                    return; // the window is gone
                }
                ctx.request_repaint();
            }
            std::thread::sleep(Duration::from_secs(60 * 60));
        });
    }

    /// While the server files are missing: looks whether Steam has them now.
    pub(crate) fn start_steam_look(&self, ctx: egui::Context) {
        let (tx, needs_files) = (self.tx.clone(), self.needs_files.clone());
        std::thread::spawn(move || {
            let mut before = None;
            loop {
                std::thread::sleep(Duration::from_secs(3));
                if !needs_files.load(Ordering::Relaxed) {
                    before = None;
                    continue;
                }
                let Ok(tool) = crash::contained(ServerTool::look) else { continue };
                if before == Some(tool) {
                    continue;
                }
                let news = if tool.has_come(before) { Message::FilesCame } else { Message::Tool(tool) };
                before = Some(tool);
                if tx.send(news).is_err() {
                    return; // the window is gone
                }
                ctx.request_repaint();
            }
        });
    }

    /// Reads what the server writes, while the Log page shows it.
    pub(crate) fn start_server_log(&self, ctx: egui::Context) {
        let (tx, visible) = (self.tx.clone(), self.server_log_visible.clone());
        std::thread::spawn(move || {
            let logs = Env::new(Settings::default(), paths::data_dir(), Vec::new()).logs_dir();
            let mut follower = server_log::Follower::default();
            loop {
                std::thread::sleep(Duration::from_millis(250));
                if !visible.load(Ordering::Relaxed) {
                    continue;
                }
                let lines = crash::contained(|| follower.look(&logs)).unwrap_or_default();
                if lines.is_empty() {
                    continue;
                }
                if tx.send(Message::ServerLog(lines)).is_err() {
                    return; // the window is gone
                }
                ctx.request_repaint();
            }
        });
    }

    /// Runs `job` on a worker thread with the current settings, then looks at the PC again.
    ///
    /// The job gets the environment, a function that writes a line to the Log
    /// tab, and the channel for any other [`Message`]. Only one job runs at a
    /// time; while one is busy this does nothing.
    pub(crate) fn run_job<F>(&mut self, ctx: &egui::Context, title: &str, job: F)
    where
        F: FnOnce(&Env, &dyn Fn(&str), &Sender<Message>) -> JobResult + Send + 'static,
    {
        if self.busy.is_some() || self.unread.is_some() {
            return;
        }
        if let Err(e) = server::validate_settings(&self.settings.sanitized()) {
            self.dialog = Some(Dialog::notice("Check the settings", e.to_string()));
            return;
        }
        // A mere look leaves a damaged file alone until the user has read of it.
        if title != LOOK || self.saver.has_work(&self.settings, &self.saved) {
            if let Err(e) = self.save_now() {
                self.dialog = Some(Dialog::notice(APP_TITLE, e.to_string()));
                if title != LOOK {
                    return;
                }
            }
        }
        let settings = self.settings.sanitized();
        self.busy = Some(title.to_string());
        self.log.push(format!("--- {title} ---"));
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let env = Env::discover(settings.clone());
            let log_tx = tx.clone();
            let log_ctx = ctx.clone();
            let log = move |line: &str| {
                let _ = log_tx.send(Message::Log(line.to_string()));
                log_ctx.request_repaint();
            };
            match crash::contained(|| job(&env, &log, &tx)).and_then(|result| result) {
                Err(Error::Blocked(why)) => {
                    log(&format!("ERROR: {why}"));
                    if ask(&tx, &ctx, antivirus::TITLE, why.replace("\r\n", "\n"), "Open Windows Security") {
                        open_url(antivirus::HISTORY);
                    }
                }
                Err(e) => drop(tx.send(Message::Error(e.to_string()))),
                Ok(()) => {}
            }
            if let Ok(found) = crash::contained(|| scan_pc(settings)) {
                let _ = tx.send(Message::Discovered(found));
            }
            // The job may have changed some: a start uses up "continue from save".
            let at = Instant::now();
            if let Ok(disk) = OnDisk::read(&paths::data_dir()) {
                let _ = tx.send(Message::OnDisk(at, disk));
            }
            let _ = tx.send(Message::Done);
            ctx.request_repaint();
        });
    }

    /// Looks at the PC again (the checklist, maps and mods).
    pub(crate) fn refresh(&mut self, ctx: &egui::Context) {
        self.run_job(ctx, LOOK, |_, _, _| Ok(()));
    }

    /// Applies everything the worker threads sent since the last frame.
    pub(crate) fn handle_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Message::Log(line) => {
                    for l in line.replace("\r\n", "\n").split('\n') {
                        self.log.push(l.to_string());
                    }
                    shorten(&mut self.log);
                }
                Message::ServerLog(lines) => {
                    self.server_log.extend(lines);
                    shorten(&mut self.server_log);
                }
                Message::Answer(text) => {
                    let _ = self.tx.send(Message::Log(text.clone()));
                    let tone = if text.starts_with("ERROR") { Tone::Bad } else { Tone::Plain };
                    self.server_log.extend(text.lines().map(|l| Line { text: l.to_string(), tone }));
                }
                Message::Discovered(discovery) => {
                    // Only a missing game needs manual folder selection.
                    if !self.discovered && discovery.game_dir.is_none() {
                        self.tab = Tab::Setup;
                    }
                    self.discovered = true;
                    self.needs_files.store(!discovery.server_files, Ordering::Relaxed);
                    self.discovery = discovery;
                }
                Message::Status(status) => {
                    self.seen = Seen::next(self.seen, &status, Instant::now());
                    let known = self.status.as_ref().and_then(|s| s.stopped_by.as_ref());
                    let ended = status.stopped_by.is_some() && status.stopped_by.as_ref() != known;
                    let pid = status.pid.filter(|_| status.managed);
                    let ready = became_ready(&mut self.ready_pid, self.last_state, status.state, pid);
                    if ready || (ended && self.last_state.is_some()) {
                        self.pending_status_alert = true;
                        call_for_attention(self.window);
                    }
                    if self.last_state != Some(status.state) || ended {
                        if self.last_state.is_some() || ended {
                            self.log.push(status.summary());
                        }
                        let report = status.stopped_by.as_ref().and_then(|c| c.report.as_ref());
                        if let Some(report) = report.filter(|_| ended) {
                            self.log.push(format!("BOIII's report about it: {}", report.display()));
                        }
                        self.last_state = Some(status.state);
                    }
                    self.listing.poll(&status, self.public.as_ref(), &self.settings, &self.tx);
                    self.status = Some(status);
                }
                Message::Retrying(on) => self.retrying = on,
                Message::Public(open) => {
                    self.public = open;
                    if let Some(status) = &self.status {
                        self.listing.poll(status, self.public.as_ref(), &self.settings, &self.tx);
                    }
                }
                Message::Line(code_works, home, outside) => {
                    self.code_works = code_works;
                    self.listing.network_is(home, outside);
                }
                Message::Listing(generation, state) => self.listing.accept(generation, state),
                Message::OldInvite(address) => self.old_invite = address,
                Message::Vitals(vitals) => self.vitals = vitals,
                Message::StartedWith(settings) => self.started_with = settings.map(|s| *s),
                Message::LeftOut(left_out) => self.left_out = left_out,
                Message::Newer(newer) => self.newer = newer,
                Message::Mended(mended) => {
                    if mended.is_some() {
                        call_for_attention(self.window);
                    }
                    self.mended = mended;
                }
                Message::Update(version) => self.update = version,
                Message::ScriptErrors(errors) => {
                    if errors.len() > self.script_errors.len() {
                        self.toast("A script has a mistake. The Mods page says which one");
                    }
                    self.script_errors = errors;
                }
                Message::Addresses(addresses) => self.addresses = addresses,
                Message::Players(at, result) => {
                    if self.listing.sample(at, result.as_deref().ok()) {
                        self.log.push("A new player stayed connected from a different public IP. Rechecking BOIII's Internet list.".into());
                    }
                    match result {
                        Ok(players) => (self.players, self.players_error) = (players, None),
                        Err(why) => (self.players, self.players_error) = (Vec::new(), Some(why)),
                    }
                }
                Message::Error(e) => {
                    self.log.push(format!("ERROR: {e}"));
                    call_for_attention(self.window);
                    self.dialog = Some(Dialog::notice("That did not work", e));
                }
                Message::Info(title, text) => {
                    call_for_attention(self.window);
                    self.dialog = Some(Dialog::notice(title, text));
                }
                Message::AskYesNo { title, text, yes, no, reply } => {
                    call_for_attention(self.window);
                    self.dialog =
                        Some(Dialog { title, text, yes, no: Some(no), cancel: false, reply: Some(reply) });
                }
                Message::Tool(tool) if tool == self.discovery.tool => {}
                // The checklist says how far it is.
                Message::Tool(tool) => {
                    self.discovery.tool = tool;
                    self.refresh(ctx);
                }
                Message::FilesCame => {
                    call_for_attention(self.window);
                    // Somebody who read that the files are missing, and went to
                    // Steam, has left that notice open.
                    if self.dialog.as_ref().is_some_and(|dialog| dialog.reply.is_none()) {
                        self.dialog = None;
                    }
                    self.files_came = self.pending_public.is_none();
                    self.refresh(ctx);
                }
                Message::Clipboard(text) => ctx.copy_text(text),
                Message::NetFindings(findings) => {
                    self.net_findings = Some(findings);
                    self.net_check_running = false;
                }
                Message::Picture(name, path) => {
                    self.pictures.insert(name, path);
                }
                Message::Saves(saves) => self.saves = saves,
                Message::Live(status) => self.live = status,
                Message::LiveDone(text, toast) => {
                    self.live_pending = false;
                    self.log.push(text);
                    self.toast(toast);
                }
                Message::Scores(games) => {
                    self.recap = scores::recap(&games);
                    self.scores = scores::best(games);
                    self.toast(tl("A finished game was added to the scoreboard"));
                }
                Message::OnDisk(_, disk) if self.unread.is_some() => {
                    self.begin_with(&disk);
                    self.refresh(ctx);
                }
                Message::OnDisk(at, disk) => {
                    self.saver.found(at, &disk, &mut self.settings, &mut self.saved);
                }
                Message::Unreadable(why) => {
                    if self.unread.is_some() {
                        self.unread = Some(why);
                    }
                }
                Message::GoTo(tab) => self.tab = tab,
                Message::Close => {
                    self.close_anyway = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Message::Done => {
                    self.busy = None;
                    self.net_check_running = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod listing_tests {
    use super::*;
    use bsm_core::netcheck::Listing;

    #[test]
    fn ready_alert_once_per_start() {
        use State::*;
        let mut seen = None;
        assert!(!became_ready(&mut seen, None, Running, Some(1)));
        assert!(!became_ready(&mut seen, Some(Running), Starting, Some(1)));
        assert!(!became_ready(&mut seen, Some(Starting), Running, Some(1)));
        assert!(!became_ready(&mut seen, Some(Starting), Running, None));
        assert!(became_ready(&mut seen, Some(Running), Running, Some(2)));
        assert!(!became_ready(&mut seen, Some(Running), Running, Some(2)));
        assert!(!became_ready(&mut seen, Some(Running), Stopped, None));
        assert!(became_ready(&mut seen, Some(Starting), Running, Some(2)));
    }

    fn peer(id: &str) -> crate::Player {
        crate::Player {
            slot: 0,
            id: id.into(),
            name: "Player".into(),
            ping: Some(45),
            public_peer: true,
            different_public_ip: true,
        }
    }

    #[test]
    fn join_needs_a_new_peer_and_a_fresh_list_reply() {
        let mut check = ListingCheck { key: Some((Some(42), 27017, None)), ..Default::default() };
        let at = Instant::now();
        let later = |s| at + Duration::from_secs(s);
        check.accept(0, Listing::Listed);
        assert!(!check.sample(at, Some(&[peer("a")])));
        assert!(!check.sample(later(5), Some(&[peer("a")])));
        assert!(!check.sample(later(10), Some(&[peer("a"), peer("b")])));
        assert!(!check.sample(later(11), Some(&[peer("b")])));
        assert!(check.sample(later(15), Some(&[peer("b")])));
        assert!(check.saw_join());
        check.accept(0, Listing::Listed);
        assert!(!check.listed_after_join);
        check.accept(1, Listing::Listed);
        assert!(check.listed_after_join);
        assert!(!check.sample(later(20), Some(&[])));
        check.accept(1, Listing::Missing);
        assert!(!check.listed_after_join);
        assert!(check.saw_join());
    }

    #[test]
    fn incomplete_interrupted_or_local_sessions_do_not_count() {
        let mut watch = JoinWatch::default();
        let at = Instant::now();
        let mut tick = |s, ps: Option<&[crate::Player]>| watch.sample(at + Duration::from_secs(s), ps);
        assert!(!tick(0, Some(&[])));
        for player in [
            peer("bot1"),
            crate::Player { different_public_ip: false, ..peer("a") },
            crate::Player { ping: None, ..peer("b") },
        ] {
            assert!(!tick(1, Some(std::slice::from_ref(&player))));
            assert!(!tick(6, Some(&[player])));
        }
        assert!(!tick(10, Some(&[peer("c")])));
        assert!(!tick(15, None));
        assert!(!tick(20, Some(&[peer("c")])));
        assert!(!tick(25, Some(&[])));
        assert!(!tick(30, Some(&[peer("c")])));
        assert!(!tick(50, Some(&[peer("c")])));
        assert!(!tick(55, Some(&[peer("d")])));
        assert!(tick(60, Some(&[peer("d")])));
    }

    #[test]
    fn another_network_makes_the_old_answer_void() {
        let ip = |last| Some(std::net::Ipv4Addr::new(51, 39, 1, last));
        let key = Some((Some(42), 27017, None));
        let mut check = ListingCheck::default();
        check.network_is(ip(1), None);
        check.key = key;
        check.network_is(ip(1), ip(2)); // it is known now
        check.network_is(ip(1), None); // and for a moment not
        check.network_is(ip(1), ip(2));
        assert_eq!(check.key, key);
        check.network_is(ip(1), ip(3));
        assert_eq!(check.key, None, "the provider gave another address");
        check.key = key;
        check.network_is(None, ip(3));
        assert_eq!(check.key, None, "offline");
    }

    #[test]
    fn ignore_master_replies_after_the_server_changes() {
        let mut check = ListingCheck { generation: 2, ..Default::default() };
        check.accept(1, Listing::Listed);
        assert_eq!(check.state, None);
        check.accept(2, Listing::Missing);
        assert_eq!(check.state, Some(Listing::Missing));
        assert!(check.next.is_some());
    }
}
