//! Looks after a running server for as long as a window or `bsm watch` is
//! open, or its part in the background runs: starts it again after a crash, keeps the PC awake for its players and
//! the router's port open while it is public, changes the map of a rotation
//! the game cannot change itself, keeps banned players out, shows the state on
//! Discord, does what the Automation page promises, and gets the server the new
//! version of its Workshop map when Steam has it.

use crate::autopilot::{self, Autopilot, Seen, Step};
use crate::discord::{Discord, Notice};
use crate::error::Error;
use crate::left_out::Part;
use crate::newer::{self, Newer};
use crate::public::{self, Opening};
use crate::rcon::{self, Player};
use crate::renewal::Renewal;
use crate::script_errors::{ScriptError, Watch};
use crate::server::{self, Culprit, Env, How, RunInfo, State, Status};
use crate::{content, crash, fsutil, net, proc, trial};
use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Time between two looks at the server.
const INTERVAL: Duration = Duration::from_secs(2);

/// Calls `look` every two seconds until it returns false. A mistake in this
/// program is reported and does not end it: a public server is not left alone.
pub fn keep_looking(log: impl Fn(&str), look: impl FnMut() -> bool) {
    looking(trial::time(INTERVAL), log, look);
}

fn looking(interval: Duration, log: impl Fn(&str), mut look: impl FnMut() -> bool) {
    let mut last = String::new();
    loop {
        match crash::contained(&mut look) {
            Ok(true) => {}
            Ok(false) => return,
            // The same one can come every two seconds: say it once.
            Err(e) if e.to_string() == last => {}
            Err(e) => {
                last = e.to_string();
                log(&format!("ERROR: {last}"));
            }
        }
        std::thread::sleep(interval);
    }
}

/// Process id and creation time of a server.
type Id = (u32, u64);

fn id(run: &RunInfo) -> Id {
    (run.pid, run.created)
}

/// How often the player list is read while somebody wants it, and after the
/// server did not answer.
const PLAYERS_INTERVAL: Duration = Duration::from_secs(5);
const PLAYERS_RETRY: Duration = Duration::from_secs(30);

/// Time between two tries to tell the server about BOIII's server list.
const LIST_RETRY: Duration = Duration::from_secs(30);

/// Time the players get to see the end-of-game screen before the map changes.
const GAME_OVER_PAUSE: Duration = Duration::from_secs(8);

/// Who is in the game, or why that cannot be told.
pub type Players = Result<Vec<Player>, String>;

#[derive(Default)]
pub struct Caretaker {
    /// Keeps the PC awake as long as the server runs, whoever may come.
    stays_up: bool,
    /// Held open by the one in charge.
    lock: Option<File>,
    watchdog: Watchdog,
    awake: bool,
    renewal: Renewal,
    /// The last try to change whether BOIII's server list is told.
    list_tried: Option<Instant>,
    mobile_refresh: Option<Instant>,
    players: PlayerWatch,
    pilot: Autopilot,
    discord: Discord,
    /// The players at the last look, for Discord.
    names: Vec<String>,
    /// The map being played and its title.
    title: (String, String),
    scripts: Watch,
    versions: newer::Watch,
    /// Parts that ended the map once and were given another chance, and when.
    warned: Vec<(Part, Instant)>,
}

fn mobile_refresh_due(next: &mut Option<Instant>, enabled: bool, now: Instant) -> bool {
    if !enabled {
        *next = None;
        return false;
    }
    let due = next.is_some_and(|at| now >= at);
    if due || next.is_none() {
        *next = Some(now + Duration::from_secs(60));
    }
    due
}

/// How long a part is remembered after that.
const DAY: Duration = Duration::from_secs(24 * 3600);

impl Caretaker {
    /// For somebody who asked for nothing else: the PC stays awake as long as
    /// the server runs.
    pub fn that_stays_up() -> Self {
        Caretaker { stays_up: true, ..Default::default() }
    }

    /// For the one that goes on when a window is closed: a server that is down
    /// at that moment, and was not stopped on purpose, is started again.
    pub fn that_goes_on() -> Self {
        Caretaker { watchdog: Watchdog { restarting: true, ..Default::default() }, ..Default::default() }
    }

    /// The server could not be started again, and that is tried until it works.
    pub fn is_retrying(&self) -> bool {
        self.watchdog.failed > 0
    }

    /// Only one looks after a server, even with two windows open. When that
    /// one is closed, the next one takes over. Windows lets go of the file by
    /// itself if the program crashes.
    pub fn in_charge(&mut self, data_dir: &Path) -> bool {
        if self.lock.is_none() {
            self.lock = fsutil::open_alone(&Self::lock_file(data_dir)).ok();
        }
        self.lock.is_some()
    }

    pub(crate) fn lock_file(data_dir: &Path) -> PathBuf {
        data_dir.join("caretaker.lock")
    }

    /// Looks at the server once and does what is needed; that can take a
    /// while. Returns the players when they were looked up: `want_players`
    /// asks for that.
    pub fn look(
        &mut self,
        env: &Env,
        status: &Status,
        open: Option<&Opening>,
        want_players: bool,
        log: &dyn Fn(&str),
    ) -> Option<Players> {
        if !self.in_charge(&env.data_dir) {
            return self.players.look(env, status, open, want_players, None);
        }
        let run = server::load_run(env);
        if run.is_none() && !server::is_stopped_on_purpose(env) {
            return None; // Somebody restarts it, or stops it and is not done.
        }
        let awake = self.needs_the_pc_awake(env, status, open, run.as_ref());
        if awake != self.awake {
            proc::keep_awake(awake);
            self.awake = awake;
        }
        if self.repair(env, status, open, run, log) {
            return None;
        }
        self.keep_port_open(env, status, open, log);
        self.keep_the_list_right(env, status, log);
        // The native five-minute heartbeat can outlive an idle mobile UDP
        // mapping. Refresh only managed, explicitly listed discovery sessions.
        let mobile = open.is_some_and(|o| o.discover && o.port == status.port)
            && status.managed
            && status.state == State::Running
            && env.settings.listed
            && env.settings.tunnel_address().is_none()
            && !crate::router::is_trial();
        if mobile_refresh_due(&mut self.mobile_refresh, mobile, Instant::now()) && public::is_announced(env) {
            if let Err(why) = server::console(env).and_then(|c| c.send("heartbeat")) {
                log(&format!("BOIII could not refresh its mobile listing ({why})."));
            }
        }
        self.look_for_script_errors(env, log);
        self.look_for_newer_versions(env, status, log);
        // A finished game moves a rotation with workshop maps on.
        if server::game_ended(env) {
            next_map(env, log);
            return None;
        }
        if self.steer(env, status, log) {
            return None;
        }
        let shown = !env.settings.discord_webhook.is_empty();
        let players = self.players.look(env, status, open, want_players || shown, Some(log));
        if let Some(Ok(players)) = &players {
            self.names = players.iter().map(|p| p.name.clone()).collect();
        }
        if shown {
            let map = status.info.get("mapname").cloned().unwrap_or_default();
            if self.title.0 != map {
                // Looks through all maps on the PC, so not each time.
                let maps = env.rediscover().content().maps;
                let title = maps.into_iter().find(|m| m.name == map).map_or(map.clone(), |m| m.title);
                self.title = (map, title);
            }
            let notice = notice(env, status, open, &self.names, &self.title.1);
            self.discord.show(&env.data_dir, &env.settings.discord_webhook, notice, Instant::now(), log);
        }
        players
    }

    /// Whether players would lose their game, or find nobody at home, if this
    /// PC went to sleep by itself now.
    fn needs_the_pc_awake(
        &self,
        env: &Env,
        status: &Status,
        open: Option<&Opening>,
        run: Option<&RunInfo>,
    ) -> bool {
        let given_up = run.is_some() && self.watchdog.given_up == run.map(id);
        // Friends on the internet can come at any time.
        let expected = self.stays_up || open.is_some() || env.settings.tunnel_address().is_some();
        match status.state {
            State::Running => expected || count_players(status) > 0,
            _ if given_up => false,
            // The next map loads, and says nothing about its players yet.
            State::Starting => expected || self.awake,
            // It crashed, and is started again in a moment. If that does not
            // work, only a server that others count on is worth the power.
            State::Stopped => self.awake && run.is_some() && (expected || !self.watchdog.is_slow()),
        }
    }

    /// Mistakes in the scripts of the running server.
    pub fn script_errors(&self) -> &[ScriptError] {
        &self.scripts.found
    }

    fn look_for_script_errors(&mut self, env: &Env, log: &dyn Fn(&str)) {
        let Some(run) = server::load_run(env) else { return };
        for error in self.scripts.look(&run.log) {
            let culprit = Culprit::new(env, error);
            let end = if culprit.error.stops { ", which ended the map" } else { "" };
            log(&format!("ERROR in {}{end}: {}", culprit.whose(), culprit.error.describe()));
        }
    }

    /// BOIII's server list hears of a server exactly while it is public, and the
    /// switch for that takes effect without a restart.
    fn keep_the_list_right(&mut self, env: &Env, status: &Status, log: &dyn Fn(&str)) {
        let run = server::load_run(env).filter(|_| status.managed && status.state == State::Running);
        let wanted = public::is_announced(env);
        if run.is_none_or(|run| run.announced == wanted) {
            self.list_tried = None;
            return;
        }
        let now = Instant::now();
        if self.list_tried.is_some_and(|tried| now.saturating_duration_since(tried) < LIST_RETRY) {
            return;
        }
        self.list_tried = Some(now);
        if public::announce(env).is_ok() {
            log(if wanted {
                "BOIII was asked to announce the server. Listing is still unverified."
            } else {
                "BOIII's server list is not told about the server any more, and forgets it after a while."
            });
        }
    }

    /// Maps and mods of the running server that have a newer version.
    pub fn newer_versions(&self) -> &[Newer] {
        &self.versions.found
    }

    fn look_for_newer_versions(&mut self, env: &Env, status: &Status, log: &dyn Fn(&str)) {
        // While a map loads it does not answer, and that is no new server.
        if status.state == State::Starting {
            return;
        }
        let run = server::load_run(env).filter(|_| status.managed && status.state == State::Running);
        let Some(run) = run else {
            self.versions = newer::Watch::default();
            return;
        };
        for newer in self.versions.look(env, &run, &self.scripts.outdated, Instant::now()) {
            log(&newer.explain());
        }
    }

    /// Restarts, stops and messages by the clock. Returns true if what was
    /// seen of the server is out of date now.
    fn steer(&mut self, env: &Env, status: &Status, log: &dyn Fn(&str)) -> bool {
        let seen = Seen {
            running: status.state == State::Running,
            players: count_players(status),
            outdated: self.versions.waits_for_restart(),
            started: server::load_run(env).map_or(0, |run| proc::since_1970(run.created)),
            time: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            offset: autopilot::clock_offset(),
        };
        let done = match self.pilot.look(&env.settings, &seen, Instant::now()) {
            None => return false,
            Some(Step::Say(text)) => {
                let said = server::console(env).and_then(|console| console.say(&text));
                if let Err(e) = said {
                    log(&format!("The timed message was not sent: {e}"));
                }
                return false;
            }
            Some(step @ (Step::Restart | Step::Renew)) => {
                log(if step == Step::Renew {
                    "--- Nobody is playing: starting the server with the new version of its map ---"
                } else {
                    "--- Daily restart: nobody is playing ---"
                });
                let env = env.rediscover();
                let done = server::restart(&env, log);
                if let Err(e) = &done {
                    self.watchdog.restart_failed(Instant::now());
                    if never_ran(&env, e) {
                        self.watchdog.start_failed(Instant::now());
                    }
                }
                done
            }
            Some(Step::Stop) => {
                log(&format!(
                    "--- Nobody has played for {} minutes: stopping the server ---",
                    env.settings.stop_when_empty
                ));
                public::stop(env, log).map(drop)
            }
        };
        if let Err(e) = done {
            log(&format!("ERROR: {e}"));
        }
        true
    }

    /// Starts a crashed or frozen server again. Returns true if it did
    /// something, so that what was seen of the server is out of date.
    fn repair(
        &mut self,
        env: &Env,
        status: &Status,
        open: Option<&Opening>,
        run: Option<RunInfo>,
        log: &dyn Fn(&str),
    ) -> bool {
        // It answers, but there is no map any more: as good as stopped.
        let ended = status.stopped_by.is_some();
        let state = if ended { State::Stopped } else { status.state };
        if ended && status.state != State::Stopped {
            self.watchdog.runs_on(run.as_ref());
        }
        match (self.watchdog.look(run.as_ref(), state, Instant::now()), &run) {
            (Care::Nothing, _) | (Care::Restart { .. }, None) => false,
            (Care::Restart { again, frozen }, Some(run)) => {
                let env = env.rediscover();
                // After a start that failed, the reason was told already.
                let quiet = self.watchdog.failed > 0;
                let held = RefCell::new(Vec::new());
                let said = |line: &str| match quiet {
                    true => held.borrow_mut().push(line.to_string()),
                    false => log(line),
                };
                // In a rotation another map may start where this one cannot.
                let again = again || (quiet && server::has_next_map(&env));
                let culprit = status.stopped_by.as_ref();
                if let Some(culprit) = culprit.filter(|c| c.how == How::Crash && !quiet) {
                    log(&culprit.explain());
                    if let Some(report) = &culprit.report {
                        log(&format!("BOIII's report about it: {}", report.display()));
                    }
                }
                // What only shows after a while gets a second chance.
                if !quiet && (again || !self.watchdog.answered || self.was_warned(culprit)) {
                    match server::restart_without_culprit(&env, status, log) {
                        Ok(false) => {}
                        Ok(true) => {
                            // One part less, so this is no try that failed.
                            self.watchdog.restarts.pop();
                            self.watchdog.started();
                            return true;
                        }
                        Err(e) => {
                            log(&format!("ERROR: {e}"));
                            if never_ran(&env, &e) {
                                self.watchdog.restarts.pop();
                                self.watchdog.start_failed(Instant::now());
                            }
                            return true;
                        }
                    }
                }
                said(match culprit.map(|c| c.how) {
                    Some(How::Mistake) => {
                        "--- A mistake in a script ended the map: starting the server again ---"
                    }
                    Some(How::GameError { .. }) => {
                        "--- The game ended the map: starting the server again ---"
                    }
                    _ if frozen => "--- The server has not answered for minutes: starting it again ---",
                    _ => "--- The server stopped unexpectedly: starting it again ---",
                });
                let started = server::restart_crashed(&env, run, again, &said);
                if let Err(e) = &started {
                    if never_ran(&env, e) {
                        self.watchdog.restarts.pop();
                        let was_slow = self.watchdog.is_slow();
                        self.watchdog.start_failed(Instant::now());
                        if !quiet {
                            log(&format!("ERROR: {e}"));
                        } else if self.watchdog.is_slow() && !was_slow {
                            log(&format!(
                                "ERROR: the server still does not start. It is tried again every {} minutes, until it \
                                 runs or you stop it. {e}",
                                Watchdog::SLOW.as_secs() / 60
                            ));
                        }
                        return true;
                    }
                }
                self.watchdog.started();
                held.borrow().iter().for_each(|line| log(line));
                match started {
                    // Only a word for the user: the server runs without it too.
                    Ok(true) => drop(server::note_mended(&env, run, frozen)),
                    Ok(false) => {}
                    Err(e) => log(&format!("ERROR: {e}")),
                }
                true
            }
            (Care::GiveUp, _) => {
                // Going without the extras cannot help then.
                let known = status
                    .stopped_by
                    .as_ref()
                    .filter(|c| matches!(c.how, How::Mistake | How::GameError { files: true }));
                if known.is_none() && run.is_some() {
                    let env = env.rediscover();
                    match server::restart_without_extras(&env, status, log) {
                        Ok(false) => server::extras_are_innocent(&env, log),
                        tried => {
                            self.watchdog.last_try(Instant::now());
                            if let Err(e) = tried {
                                log(&format!("ERROR: {e}"));
                                if never_ran(&env, &e) {
                                    self.watchdog.start_failed(Instant::now());
                                }
                            }
                            return true;
                        }
                    }
                }
                log(&match known {
                    Some(Culprit { how: How::GameError { .. }, error, .. }) => format!(
                        "ERROR: the game ends the map every time, so the server is not started again. {}",
                        error.text
                    ),
                    Some(culprit) => format!(
                        "ERROR: a mistake in {} ends the map every time, so the server is not started again.",
                        culprit.whose()
                    ),
                    None if status.state == State::Starting => {
                        "ERROR: the server is there but does not answer, also after several starts, so it is not \
                         started again. Try another map, or \"Repair files\"."
                            .into()
                    }
                    None => "ERROR: the server keeps crashing, so it is not started again.".into(),
                });
                if open.is_some() {
                    log("It is closed to the internet.");
                    public::close(env, log);
                }
                true
            }
        }
    }

    /// Whether this part ended the map before, in the last day. From now on it
    /// did.
    fn was_warned(&mut self, culprit: Option<&Culprit>) -> bool {
        let Some(part) = culprit.and_then(|c| c.part.as_ref()) else { return false };
        self.warned.retain(|(_, at)| at.elapsed() < DAY);
        let known = self.warned.iter().any(|(warned, _)| warned == part);
        self.warned.push((part.clone(), Instant::now()));
        known
    }

    fn keep_port_open(&mut self, env: &Env, status: &Status, open: Option<&Opening>, log: &dyn Fn(&str)) {
        let Some(open) = open else {
            self.renewal = Renewal::default();
            return;
        };
        if status.state == State::Stopped {
            return;
        }
        let here = net::default_local_ip();
        if !self.renewal.is_due(open, status.port, here, Instant::now()) {
            return;
        }
        let answer = public::keep_open(env, log);
        if let Some(news) = self.renewal.asked(status.port, here, Instant::now(), answer) {
            log(&news);
        }
    }
}

/// Whether a start failed before there was a server that could crash: the port
/// is taken, the disk is full or gone. That can pass.
fn never_ran(env: &Env, error: &Error) -> bool {
    !matches!(error, Error::Exited(_)) && server::status(env).state == State::Stopped
}

pub fn count_players(status: &Status) -> u32 {
    let number = |key: &str| status.info.get(key).and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
    number("clients").max(number("bots"))
}

/// What Discord shows of the server.
fn notice(env: &Env, status: &Status, open: Option<&Opening>, names: &[String], map: &str) -> Notice {
    let s = &env.settings;
    if status.state != State::Running {
        return Notice { server: s.server_name.clone(), ..Notice::default() };
    }
    let players = count_players(status);
    // Only an address that others can reach helps anybody there.
    let address = s.tunnel_address().or(open.map(|open| open.address.as_str()));
    Notice {
        online: true,
        server: s.server_name.clone(),
        map: map.to_string(),
        players,
        room: status.info.get("sv_maxclients").and_then(|n| n.parse().ok()).unwrap_or(s.max_players.into()),
        names: if players == 0 { Vec::new() } else { names.to_vec() },
        join: address.filter(|_| s.discord_invite).map(|address| net::connect_to(address, &s.password)),
    }
}

/// A rotation with workshop maps is switched by this program rather than the
/// game (see [`server::tool_rotates`]): restart the server on the next map.
fn next_map(env: &Env, log: &dyn Fn(&str)) {
    let env = env.rediscover();
    let selection = content::select_list(&env.content(), &env.settings.play_list(), &env.settings.mod_id);
    let tool_rotates = selection.map(|s| server::tool_rotates(&s)).unwrap_or(false);
    if !tool_rotates || server::status(&env).state == State::Stopped {
        return;
    }
    std::thread::sleep(GAME_OVER_PAUSE);
    log("--- Game over: changing to the next map of the rotation ---");
    if let Err(e) = server::next_map(&env, log) {
        log(&format!("ERROR: {e}"));
    }
}

/// Reads the player list when somebody wants to know, and removes the banned.
#[derive(Default)]
struct PlayerWatch {
    next: Option<Instant>,
    /// Players the server counted at the last look.
    count: u32,
}

impl PlayerWatch {
    /// `keep_out`: remove banned players, and say so there.
    fn look(
        &mut self,
        env: &Env,
        status: &Status,
        open: Option<&Opening>,
        wanted: bool,
        keep_out: Option<&dyn Fn(&str)>,
    ) -> Option<Players> {
        let count = count_players(status);
        if status.state != State::Running || count == 0 {
            *self = PlayerWatch::default();
            return Some(Ok(Vec::new()));
        }
        let banned = if keep_out.is_some() { rcon::banned(&env.data_dir) } else { Vec::new() };
        let due = count != self.count || self.next.is_none_or(|next| Instant::now() >= next);
        if !due || !(wanted || !banned.is_empty()) {
            return None;
        }
        self.count = count;
        let console = server::console(env);
        let found = console.as_ref().map_err(|e| e.to_string());
        let host = open.and_then(|o| {
            if o.discover {
                crate::direct::public_ip(&env.data_dir)
            } else {
                o.address.parse::<std::net::SocketAddrV4>().ok().map(|a| *a.ip())
            }
        });
        let players = found.and_then(|c| c.players_at(host).map_err(|e| e.to_string()));
        if let (Some(log), Ok(console), Ok(players)) = (keep_out, &console, &players) {
            for player in players.iter().filter(|p| banned.iter().any(|b| b.id == p.id)) {
                match console.kick(player) {
                    Ok(()) => log(&format!("{} is banned and was removed.", player.name)),
                    Err(e) => log(&format!("{} is banned: {e}", player.name)),
                }
            }
        }
        self.next = Some(Instant::now() + if players.is_ok() { PLAYERS_INTERVAL } else { PLAYERS_RETRY });
        Some(players)
    }
}

/// Notices when a server crashes or freezes, so that it can be started
/// again.
#[derive(Debug, Default)]
struct Watchdog {
    /// The server seen running.
    seen: Option<Id>,
    /// A restart was asked for and no server has been seen since. The new one
    /// may be gone before anybody looks.
    restarting: bool,
    looks_down: usize,
    /// It has answered since it was started.
    answered: bool,
    /// How long the server has been there without answering.
    silent: Duration,
    last_look: Option<Instant>,
    /// Forgotten after a while, but only once the server has answered again.
    restarts: Vec<Instant>,
    /// Starts in a row that failed before there was a server, and the last one.
    failed: usize,
    failed_at: Option<Instant>,
    /// The server at which it gave up.
    given_up: Option<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Care {
    Nothing,
    /// The server is gone and nobody stopped it, or it is `frozen`: start it
    /// again. `again` if that was tried a moment ago.
    Restart {
        again: bool,
        frozen: bool,
    },
    /// It keeps crashing; restarting does not help.
    GiveUp,
}

impl Watchdog {
    /// Looks at a stopped server in a row before the first restart, the second
    /// and the third. At least two: a stop on purpose is between the first and
    /// the second. More later on, so that whatever was in the way can pass.
    const LOOKS: [usize; 3] = [2, 5, 15];
    /// Time between two tries, after as many starts have failed.
    const SLOW: Duration = Duration::from_secs(10 * 60);
    const WITHIN: Duration = Duration::from_secs(15 * 60);
    /// Silence after which a server counts as frozen: when it has answered
    /// before (a map change takes a minute or so), and while it loads its
    /// first map.
    const SILENT: Duration = Duration::from_secs(5 * 60);
    const SILENT_AT_START: Duration = Duration::from_secs(15 * 60);
    /// The most that counts between two looks. When a PC wakes up, its server
    /// was asleep, not frozen.
    const LONGEST_STEP: Duration = Duration::from_secs(10);

    /// Somebody else has just stopped the server to start it again, and it did
    /// not start.
    fn restart_failed(&mut self, now: Instant) {
        *self = Watchdog { restarting: true, restarts: vec![now], ..Watchdog::default() };
    }

    /// A start failed without a server that crashed. There is no limit for
    /// that: it is tried again, less and less often, until somebody stops it.
    fn start_failed(&mut self, now: Instant) {
        self.failed += 1;
        self.failed_at = Some(now);
    }

    /// There was a server again, even if it is gone before the next look: from
    /// here on it is crashes that count, and those end in giving up.
    fn started(&mut self) {
        (self.failed, self.failed_at) = (0, None);
    }

    fn is_slow(&self) -> bool {
        self.failed >= Self::LOOKS.len()
    }

    /// Started in the last way that is left. If that crashes too, it is over.
    fn last_try(&mut self, now: Instant) {
        *self = Watchdog { restarting: true, restarts: vec![now; Self::LOOKS.len()], ..Watchdog::default() };
    }

    /// The server is there without a map. That needs care, also when nobody
    /// saw how it came to that, but not once more after giving up.
    fn runs_on(&mut self, run: Option<&RunInfo>) {
        let id = run.map(id);
        if id != self.given_up && id != self.seen {
            (self.seen, self.answered) = (id, false);
        }
    }

    /// `run` is what the last start noted down; stopping the server on
    /// purpose removes it. Only a server that this window saw running is
    /// started again, so opening the program after a reboot starts nothing.
    fn look(&mut self, run: Option<&RunInfo>, state: State, now: Instant) -> Care {
        let id = run.map(id);
        let since = now.saturating_duration_since(self.last_look.replace(now).unwrap_or(now));
        if id.is_none() && state != State::Stopped {
            // Not started by this program, or the note could not be read just now.
            return Care::Nothing;
        }
        if id.is_none() || state != State::Stopped {
            if self.seen != id || state == State::Running {
                self.answered = state == State::Running;
                self.silent = Duration::ZERO;
            }
            if state == State::Running {
                self.given_up = None;
            } else if id.is_some() && id == self.given_up {
                return Care::Nothing; // Still there without a map: that was the last word.
            }
            if id.is_none() {
                self.restarts.clear(); // Stopped on purpose: all chances again.
            }
            self.seen = id;
            self.restarting = false;
            self.looks_down = 0;
            (self.failed, self.failed_at) = (0, None);
        } else if self.seen != id && !self.restarting {
            if self.seen.is_none() {
                return Care::Nothing;
            }
            // Another program put it in the place of the one seen here, and it
            // was gone before the next look.
            (self.seen, self.answered) = (id, false);
        }
        if self.answered {
            self.restarts.retain(|t| now.saturating_duration_since(*t) < Self::WITHIN);
        }
        let tried = self.restarts.len();
        let frozen = state == State::Starting;
        let needed = match (id, state) {
            (None, _) | (_, State::Running) => false,
            (_, State::Stopped) => {
                self.looks_down += 1;
                let turn = if self.failed > 0 { self.failed } else { tried };
                match self.failed_at.filter(|_| self.is_slow()) {
                    Some(last) => now.saturating_duration_since(last) >= trial::time(Self::SLOW),
                    None => self.looks_down >= Self::LOOKS.get(turn).copied().unwrap_or(2),
                }
            }
            (_, State::Starting) => {
                self.silent += since.min(Self::LONGEST_STEP);
                self.silent >= trial::time(if self.answered { Self::SILENT } else { Self::SILENT_AT_START })
            }
        };
        if !needed {
            return Care::Nothing;
        }
        (self.looks_down, self.silent) = (0, Duration::ZERO);
        if tried >= Self::LOOKS.len() && self.failed == 0 {
            *self = Watchdog { given_up: id, ..Watchdog::default() };
            return Care::GiveUp;
        }
        self.restarts.push(now);
        self.restarting = true;
        Care::Restart { again: tried > 0, frozen }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_heartbeat_is_bounded_and_cancelled_when_unlisted() {
        let mut next = None;
        let now = Instant::now();
        let mut tick = |sec, enabled| mobile_refresh_due(&mut next, enabled, now + Duration::from_secs(sec));
        assert!(!tick(0, true));
        assert!(!tick(59, true));
        assert!(tick(60, true));
        assert!(!tick(61, true));
        assert!(!tick(120, false));
        assert!(!tick(180, true));
        assert!(tick(240, true));
    }
    use crate::settings::Settings;

    #[test]
    fn a_server_from_elsewhere_that_crashes_at_once_is_started_again() {
        let now = Instant::now();
        let mut dog = Watchdog::default();
        // Nobody looked while this one ran, as after the PC was started.
        for _ in 0..5 {
            assert_eq!(dog.look(Some(&run(1)), State::Stopped, now), Care::Nothing);
        }
        dog.look(Some(&run(1)), State::Running, now);
        // Another program put 2 in its place, and 2 is gone already.
        assert_eq!(dog.look(Some(&run(2)), State::Stopped, now), Care::Nothing);
        let again = Care::Restart { again: false, frozen: false };
        assert_eq!(dog.look(Some(&run(2)), State::Stopped, now), again);
    }

    #[test]
    fn a_mistake_does_not_end_the_looking() {
        let said = std::cell::RefCell::new(Vec::new());
        let mut looks = 0;
        looking(
            Duration::ZERO,
            |line| said.borrow_mut().push(line.to_string()),
            || {
                looks += 1;
                assert!(![2, 3].contains(&looks), "a mistake");
                looks < 5
            },
        );
        assert_eq!((looks, said.borrow().len()), (5, 1));
        assert!(said.borrow()[0].contains("a mistake"));
    }

    #[test]
    fn the_pc_sleeps_only_when_nobody_needs_it() {
        let env = |s: Settings| Env::new(s, PathBuf::from("data"), Vec::new());
        let home = env(Settings::default());
        let tunnel = env(Settings {
            use_playit: true,
            playit_address: "a.gl.at.ply.gg:1234".into(),
            ..Default::default()
        });
        let status = |state: State, players: u32| Status {
            state,
            pid: Some(1),
            port: 27017,
            managed: true,
            info: [("clients".to_string(), players.to_string())].into(),
            log: None,
            stopped_by: None,
            warnings: Vec::new(),
        };
        let open =
            Opening { discover: false, address: "203.0.113.7:27017".into(), port: 27017, mapping: None };
        let run = run(1);
        let mut care = Caretaker::default();
        let look = |care: &mut Caretaker, env: &Env, state, players, open, run| {
            care.awake = care.needs_the_pc_awake(env, &status(state, players), open, run);
            care.awake
        };
        use State::*;
        assert!(!look(&mut care, &home, Starting, 0, None, Some(&run)));
        assert!(!look(&mut care, &home, Running, 0, None, Some(&run)), "nobody plays");
        assert!(look(&mut care, &home, Running, 1, None, Some(&run)));
        assert!(look(&mut care, &home, Starting, 0, None, Some(&run)), "the next map loads");
        assert!(look(&mut care, &home, Stopped, 0, None, Some(&run)), "it crashed");
        assert!(!look(&mut care, &home, Stopped, 0, None, None), "stopped on purpose");
        assert!(!look(&mut care, &home, Stopped, 0, None, Some(&run)), "since the PC was switched off");
        care.awake = true;
        care.watchdog.failed = Watchdog::LOOKS.len();
        assert!(look(&mut care, &tunnel, Stopped, 0, None, Some(&run)), "friends wait for it");
        assert!(!look(&mut care, &home, Stopped, 0, None, Some(&run)), "it may never start");
        care.watchdog.failed = 0;

        assert!(look(&mut care, &home, Running, 0, Some(&open), Some(&run)), "public");
        assert!(look(&mut care, &tunnel, Running, 0, None, Some(&run)));
        care.watchdog.given_up = Some(id(&run));
        assert!(!look(&mut care, &tunnel, Starting, 0, None, Some(&run)), "it has no map any more");

        let mut watch = Caretaker::that_stays_up();
        assert!(look(&mut watch, &home, Running, 0, None, Some(&run)));
    }

    fn run(pid: u32) -> RunInfo {
        RunInfo {
            pid,
            created: 1,
            exe: PathBuf::new(),
            port: 27017,
            map: String::new(),
            log: PathBuf::new(),
            console_password: String::new(),
            announced: false,
            mended: None,
        }
    }

    #[test]
    fn a_part_gets_one_more_chance_a_day() {
        let culprit = |part: Option<&str>| Culprit {
            error: ScriptError { file: String::new(), line: 0, text: String::new(), stops: true },
            part: part.map(|name| Part::ScriptMod(name.into())),
            how: How::Crash,
            report: None,
        };
        let mut care = Caretaker::default();
        assert!(!care.was_warned(None) && !care.was_warned(Some(&culprit(None))));
        assert!(!care.was_warned(Some(&culprit(Some("a")))) && !care.was_warned(Some(&culprit(Some("b")))));
        assert!(care.was_warned(Some(&culprit(Some("a")))));
    }

    #[test]
    fn only_one_is_in_charge_and_the_next_takes_over() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut first, mut second) = (Caretaker::default(), Caretaker::default());
        assert!(first.in_charge(tmp.path()) && !second.in_charge(tmp.path()));
        assert!(first.in_charge(tmp.path()), "stays in charge");
        drop(first);
        assert!(second.in_charge(tmp.path()));
        assert!(!Caretaker::default().in_charge(&tmp.path().join("missing")));
    }

    /// Looks every few seconds; gives what is to be done, and after how long.
    fn wait_for(dog: &mut Watchdog, pid: u32, state: State, now: &mut Instant) -> Option<(Care, Duration)> {
        let start = *now;
        while *now - start < Duration::from_secs(6 * 3600) {
            *now += Duration::from_secs(2);
            match dog.look(Some(&run(pid)), state, *now) {
                Care::Nothing => {}
                care => return Some((care, *now - start)),
            }
        }
        None
    }

    #[test]
    fn a_map_that_never_comes_up_is_given_up() {
        let (mut dog, mut now) = (Watchdog::default(), Instant::now());
        for (pid, again) in [(1, false), (2, true), (3, true)] {
            let (care, _) = wait_for(&mut dog, pid, State::Starting, &mut now).unwrap();
            assert_eq!(care, Care::Restart { again, frozen: true }, "server {pid}");
        }
        assert_eq!(wait_for(&mut dog, 4, State::Starting, &mut now).unwrap().0, Care::GiveUp);
        assert_eq!(wait_for(&mut dog, 4, State::Starting, &mut now), None, "that was the last word");
        // The map came up after all: looked after again.
        dog.look(Some(&run(4)), State::Running, now);
        let first = Care::Restart { again: false, frozen: true };
        assert_eq!(wait_for(&mut dog, 4, State::Starting, &mut now).unwrap().0, first);
        // Stopped on purpose: the next server has all chances.
        dog.look(None, State::Stopped, now);
        assert_eq!(wait_for(&mut dog, 5, State::Starting, &mut now).unwrap().0, first);
    }

    #[test]
    fn a_start_that_fails_is_tried_for_as_long_as_it_takes() {
        let (mut dog, mut now) = (Watchdog::default(), Instant::now());
        dog.look(Some(&run(1)), State::Running, now);
        let mut waits = Vec::new();
        for _ in 0..20 {
            let (care, after) = wait_for(&mut dog, 1, State::Stopped, &mut now).unwrap();
            assert_eq!(care, Care::Restart { again: false, frozen: false });
            waits.push(after);
            // What the caller does then: this was no crash.
            dog.restarts.pop();
            dog.start_failed(now);
        }
        assert!(waits[..3].iter().all(|wait| *wait < Duration::from_secs(60)), "{waits:?}");
        assert!(waits[3..].iter().all(|wait| *wait == Watchdog::SLOW), "{waits:?}");
        // Somebody stops it: over.
        let mut stopped = dog;
        stopped.look(None, State::Stopped, now);
        assert_eq!(wait_for(&mut stopped, 1, State::Stopped, &mut now), None);
    }

    /// Each of them is gone within seconds, so that no look ever sees it.
    #[test]
    fn crashes_right_after_a_start_that_failed_end_in_giving_up() {
        for failures in [1, 3] {
            let (mut dog, mut now) = (Watchdog::default(), Instant::now());
            dog.look(Some(&run(1)), State::Running, now);
            for _ in 0..failures {
                wait_for(&mut dog, 1, State::Stopped, &mut now).unwrap();
                dog.restarts.pop();
                dog.start_failed(now);
            }
            let mut tries = 0;
            while wait_for(&mut dog, 1, State::Stopped, &mut now).unwrap().0 != Care::GiveUp {
                tries += 1;
                assert!(tries < 10, "it goes on for ever");
                dog.started();
            }
            assert_eq!(tries, 3);
        }
    }

    #[test]
    fn a_server_that_was_down_when_the_window_closed_is_started_again() {
        let (mut dog, mut now) = (Caretaker::that_goes_on().watchdog, Instant::now());
        assert!(wait_for(&mut dog, 1, State::Stopped, &mut now).is_some());
        let mut dog = Caretaker::that_goes_on().watchdog;
        dog.look(None, State::Stopped, now);
        assert_eq!(wait_for(&mut dog, 1, State::Stopped, &mut now), None, "stopped on purpose before that");
    }

    #[test]
    fn a_crash_after_starts_that_failed_still_counts() {
        let (mut dog, mut now) = (Watchdog::default(), Instant::now());
        dog.last_try(now);
        dog.start_failed(now);
        let (care, _) = wait_for(&mut dog, 1, State::Stopped, &mut now).unwrap();
        assert!(matches!(care, Care::Restart { .. }), "{care:?}");
        dog.look(Some(&run(2)), State::Starting, now);
        assert_eq!(wait_for(&mut dog, 2, State::Stopped, &mut now).unwrap().0, Care::GiveUp);
    }

    #[test]
    fn a_server_that_cannot_start_is_told_once_and_not_given_up() {
        let tmp = tempfile::tempdir().unwrap();
        // Nothing is set up here, so no start can work.
        let env = Env::new(Settings::default(), tmp.path().into(), Vec::new());
        std::fs::write(env.run_file(), serde_json::to_string(&run(u32::MAX)).unwrap()).unwrap();
        let status = server::status(&env);
        assert_eq!(status.state, State::Stopped);
        let note = server::load_run(&env).unwrap();
        let mut care = Caretaker::default();
        care.watchdog.look(Some(&note), State::Running, Instant::now());
        let said = RefCell::new(Vec::new());
        let log = |line: &str| said.borrow_mut().push(line.to_string());
        let mut tries = 0;
        for _ in 0..60 {
            // The slow tries, without the wait.
            care.watchdog.failed_at = care.watchdog.failed_at.and_then(|at| at.checked_sub(Watchdog::SLOW));
            tries += u32::from(care.repair(&env, &status, None, Some(note.clone()), &log));
        }
        assert!(tries > 10, "{tries}");
        let said = said.into_inner();
        let errors: Vec<&String> = said.iter().filter(|line| line.starts_with("ERROR")).collect();
        assert_eq!(errors.len(), 2, "{said:?}");
        assert!(errors[1].contains("every 10 minutes") && said.len() == 3, "{said:?}");
        assert!(care.watchdog.given_up.is_none());
    }

    #[test]
    fn a_crash_is_told_from_a_stop() {
        let start = Instant::now();
        let mut dog = Watchdog::default();
        // Left over from before a reboot: never seen running by this window.
        for _ in 0..3 {
            assert_eq!(dog.look(Some(&run(1)), State::Stopped, start), Care::Nothing);
        }

        // Stopped on purpose: the process goes first, then the note.
        dog.look(Some(&run(2)), State::Running, start);
        assert_eq!(dog.look(Some(&run(2)), State::Stopped, start), Care::Nothing);
        assert_eq!(dog.look(None, State::Stopped, start), Care::Nothing);

        // Looks until something is to be done; gives the number of looks too.
        let wait = |dog: &mut Watchdog, pid: u32, now: Instant| {
            (1..100).find_map(|n| match dog.look(Some(&run(pid)), State::Stopped, now) {
                Care::Nothing => None,
                care => Some((n, care)),
            })
        };
        // Crashes: started again three times, each time a little later. Then it gives up.
        dog.look(Some(&run(3)), State::Starting, start);
        assert_eq!(wait(&mut dog, 3, start), Some((2, Care::Restart { again: false, frozen: false })));
        // The start itself failed: the note is still the old one.
        assert_eq!(wait(&mut dog, 3, start), Some((5, Care::Restart { again: true, frozen: false })));
        // It started, and was gone before anybody looked.
        assert_eq!(wait(&mut dog, 4, start), Some((15, Care::Restart { again: true, frozen: false })));
        dog.look(Some(&run(5)), State::Running, start);
        assert_eq!(wait(&mut dog, 5, start), Some((2, Care::GiveUp)));
        assert_eq!(wait(&mut dog, 5, start), None, "that was the last word");

        // Alive without a map, and that before anybody looked. The last word
        // stays the last one.
        dog.runs_on(Some(&run(5)));
        assert_eq!(wait(&mut dog, 5, start), None);
        dog.runs_on(Some(&run(9)));
        assert_eq!(wait(&mut dog, 9, start), Some((2, Care::Restart { again: false, frozen: false })));
        dog = Watchdog::default();

        // Given one last way to run: a single crash ends that.
        dog.last_try(start);
        dog.look(Some(&run(10)), State::Running, start);
        assert_eq!(wait(&mut dog, 10, start), Some((2, Care::GiveUp)));
        // It ran for long enough: all chances again.
        dog.last_try(start);
        let later = start + Watchdog::WITHIN;
        dog.look(Some(&run(11)), State::Running, later);
        assert_eq!(wait(&mut dog, 11, later), Some((2, Care::Restart { again: false, frozen: false })));
        dog = Watchdog::default();

        // Stopped by the user while a restart was due.
        dog.look(Some(&run(6)), State::Running, start);
        assert_eq!(wait(&mut dog, 6, start), Some((2, Care::Restart { again: false, frozen: false })));
        assert_eq!(dog.look(None, State::Stopped, start), Care::Nothing);
        assert_eq!(wait(&mut dog, 6, start), None);

        // The daily restart did not get it going: tried again, a little later.
        let mut dog = Watchdog::default();
        dog.restart_failed(start);
        assert_eq!(wait(&mut dog, 7, start), Some((5, Care::Restart { again: true, frozen: false })));

        // Frozen after it had answered. Loading a map is no reason yet.
        let mut dog = Watchdog::default();
        let frozen_after = |dog: &mut Watchdog, run: Option<&RunInfo>, step: u64| {
            let mut now = start;
            dog.look(run, State::Starting, now);
            for _ in 0..1000 {
                now += Duration::from_secs(step);
                match dog.look(run, State::Starting, now) {
                    Care::Nothing => {}
                    care => return (care, now - start),
                }
            }
            (Care::Nothing, Duration::ZERO)
        };
        let frozen = Care::Restart { again: false, frozen: true };
        dog.look(Some(&run(8)), State::Running, start);
        assert_eq!(frozen_after(&mut dog, Some(&run(8)), 3), (frozen, Watchdog::SILENT));
        // A first map may take longer.
        let mut dog = Watchdog::default();
        assert_eq!(frozen_after(&mut dog, Some(&run(9)), 3), (frozen, Watchdog::SILENT_AT_START));
        // The PC sleeps for an hour between two looks: 30 looks, not one.
        let mut dog = Watchdog::default();
        dog.look(Some(&run(8)), State::Running, start);
        assert_eq!(frozen_after(&mut dog, Some(&run(8)), 3600).1, Duration::from_secs(30 * 3600));
        // The next map is up in time: counts from zero.
        let mut dog = Watchdog::default();
        dog.look(Some(&run(8)), State::Running, start);
        for minute in 0..60 {
            for second in (0..60).step_by(5) {
                let state = if minute % 4 == 0 { State::Running } else { State::Starting };
                let at = start + Duration::from_secs(minute * 60 + second);
                assert_eq!(dog.look(Some(&run(8)), state, at), Care::Nothing);
            }
        }
        // The note cannot be read for a moment: no reason to forget anything.
        let mut dog = Watchdog::default();
        dog.look(Some(&run(8)), State::Running, start);
        dog.look(None, State::Starting, start);
        assert_eq!(frozen_after(&mut dog, Some(&run(8)), 3), (frozen, Watchdog::SILENT));
        // Not started by this program: left alone.
        assert_eq!(frozen_after(&mut Watchdog::default(), None, 3).0, Care::Nothing);

        // A crash long after the last one starts counting again.
        let mut dog = Watchdog { restarts: vec![start; 2], ..Default::default() };
        let later = start + Watchdog::WITHIN * 2;
        dog.look(Some(&run(7)), State::Running, later);
        assert_eq!(wait(&mut dog, 7, later), Some((2, Care::Restart { again: false, frozen: false })));
    }
}
