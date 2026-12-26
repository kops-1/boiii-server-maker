//! `BoiiiServerMaker.exe`: the main window.
//!
//! Drawn with egui, so it looks the same on every PC. If the graphics
//! driver cannot run it, the classic window (`BoiiiServerMakerClassic.exe`)
//! is started instead.
//!
//! How the pieces fit together:
//!
//! * [`App`] (this file) holds all window state and is drawn once per frame.
//! * `pages/` draws the sidebar, the status header and one module per tab.
//!   Drawing never does slow work: buttons only push an [`actions::Action`].
//! * `actions.rs` carries those actions out after the frame is drawn.
//! * `saving.rs` brings changed settings to the disk, and back.
//! * `background.rs` runs slow work (setup, start, network checks) on worker
//!   threads, which report back through [`background::Message`]s.
#![windows_subsystem = "windows"]

mod actions;
mod background;
mod i18n;
mod icons;
mod overlay;
mod pages;
mod saving;
mod shell;
#[cfg(test)]
mod tests;
mod theme;
mod thumbs;
mod widgets;

use actions::Action;
use background::Message;
use bsm_core::content::{Item, Needed};
use bsm_core::left_out::LeftOut;
use bsm_core::live::LiveStatus;
use bsm_core::netcheck::Level;
use bsm_core::newer::Newer;
use bsm_core::public::Opening;
use bsm_core::rcon::{self, Banned, Player};
use bsm_core::saves::Save;
use bsm_core::scores::{self, Game};
use bsm_core::script_errors::ScriptError;
use bsm_core::script_mods::ScriptMod;
use bsm_core::server::{self, Check, Mended, Seen, State, Status};
use bsm_core::server_log::Line;
use bsm_core::settings::{OnDisk, Settings};
use bsm_core::steam::ServerTool;
use bsm_core::{
    autostart, content, crash, fsutil, install, net, paths, sent_invite, update, APP_TITLE, VERSION,
};
use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
use eframe::{egui, egui_wgpu, wgpu};
use i18n::{tl, tlf};
use pages::Picker;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::{apply_style, BG, WARN};
use widgets::icon_label;
use widgets::keyboard;
use windows_sys::Win32::Foundation::HWND;

/// The window icon; the same artwork is embedded in the .exe by `build.rs`.
const ICON_PNG: &[u8] = include_bytes!("../../../../assets/branding/icon.png");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Host,
    Rules,
    Mods,
    Cheats,
    Graphics,
    InGame,
    Friends,
    Automation,
    Scores,
    Setup,
    Log,
}

/// What a fresh look at the PC found.
#[derive(Default, Clone)]
struct Discovery {
    checks: Vec<Check>,
    maps: Vec<Item>,
    mods: Vec<Item>,
    script_mods: Vec<ScriptMod>,
    /// Scripts somebody put into the server folder by hand.
    by_hand: Vec<String>,
    server_dir: PathBuf,
    game_dir: Option<PathBuf>,
    /// Server files, client and Zombies files are in place.
    ready: bool,
    /// Version of the `boiii.exe` in the server folder, if it says.
    server_boiii: Option<bsm_core::boiii::Version>,
    /// The server files alone are.
    server_files: bool,
    /// How far Steam is with them.
    tool: ServerTool,
}

/// A public start belongs to this window and these settings only. Steam
/// does not signal dismissal of its install prompt, so expire an unstarted
/// request. An active download can take as long as it needs.
struct PendingPublic {
    settings: Settings,
    requested: Instant,
    installing: bool,
}

impl PendingPublic {
    fn new(settings: Settings, tool: ServerTool) -> Self {
        Self { settings, requested: Instant::now(), installing: tool == ServerTool::Installing }
    }

    fn cancelled(&mut self, settings: &Settings, tool: ServerTool, running: bool) -> bool {
        if self.settings != *settings || running {
            return true;
        }
        if tool == ServerTool::Installing {
            self.installing = true;
        }
        tool == ServerTool::NotThere && (self.installing || self.requested.elapsed().as_secs() >= 180)
    }
}

impl Discovery {
    /// The display title of a map ("Shadows of Evil" for `zm_zod`), or the
    /// internal name of a Workshop map that is not installed.
    fn map_title(&self, name: &str) -> String {
        match self.maps.iter().find(|m| m.name == name) {
            Some(map) => map.title.clone(),
            None => content::official_title(name).unwrap_or(name).to_string(),
        }
    }
}

/// What the running server process uses.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Vitals {
    /// In bytes.
    memory: u64,
    /// Seconds since 1970.
    started: u64,
}

/// Jobs that change something, by their title.
fn must_finish(job: &str) -> bool {
    const JOBS: [&str; 8] = [
        "Go public",
        "Close to the internet",
        "Start server",
        "Stop server",
        "Restart server",
        "Start with Windows",
        "Setup",
        "Repair files",
    ];
    JOBS.contains(&job)
}

/// A question or notice shown over the window.
struct Dialog {
    title: String,
    text: String,
    yes: &'static str,
    no: Option<&'static str>,
    /// Neither of the two is possible too. Without that, Esc says no.
    cancel: bool,
    reply: Option<Sender<bool>>,
}

/// What the user is asked before the window closes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Closing {
    /// A job would stop halfway. Yes: close all the same.
    Halfway,
    /// The server is running. Yes: it goes on. No: stop it first.
    Server,
}

/// In points. A laptop with 1080 lines at 200 % has about 460 above the taskbar.
const SMALLEST: [f32; 2] = [760.0, 440.0];

/// For [`App::queued`], not for `--do`.
const STOP_AND_CLOSE: &str = "stop and close";

impl Dialog {
    fn before_closing(job: &str) -> Self {
        Dialog {
            title: "Close now?".into(),
            text: format!("\"{job}\" is not finished yet. If you close the window now, it stops halfway."),
            yes: "Close anyway",
            no: Some("Keep it open"),
            cancel: false,
            reply: None,
        }
    }

    fn about_the_server(public: bool) -> Self {
        let port = if public { ", keeps the router's port open" } else { "" };
        Dialog {
            title: "The server is still running".into(),
            text: format!(
                "It can go on without this window. The program then looks after it in the background: it \
                 starts the server again after a crash{port} and does what the Automation page says.\n\nTo \
                 stop the server later, open this program again."
            ),
            yes: "Keep it running",
            no: Some("Stop the server"),
            cancel: true,
            reply: None,
        }
    }

    /// The server is down, and is started again as soon as that works.
    fn about_trying() -> Self {
        Dialog {
            title: "The server does not start yet".into(),
            text: "This program tries again every few minutes. It can go on with that in the background, \
                   without this window."
                .into(),
            yes: "Keep trying",
            no: Some("Stop trying"),
            cancel: true,
            reply: None,
        }
    }

    /// A message with a single OK button.
    fn notice(title: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into().replace("\r\n", "\n");
        Dialog { title: title.into(), text, yes: "OK", no: None, cancel: false, reply: None }
    }
}

struct App {
    /// This window, for Windows itself.
    window: HWND,
    /// Settings as edited in the window.
    settings: Settings,
    /// The same when they were last in line with the file (see `saving.rs`).
    saved: Settings,
    saver: saving::Saver,
    /// Why the settings could not be read yet. Until they are, the window
    /// shows the defaults, and nothing is saved or started with those.
    unread: Option<String>,
    /// Why the edited settings cannot be saved yet, shown under the page.
    settings_error: Option<String>,

    tab: Tab,
    discovery: Discovery,
    /// Set once the first look at the PC has come back.
    discovered: bool,
    status: Option<Status>,
    /// How players on the internet reach the server, while it is public.
    public: Option<Opening>,
    listing: background::ListingCheck,
    /// BOIII's master server knows the server's friend code.
    code_works: bool,
    pending_public: Option<PendingPublic>,
    /// This PC's addresses, kept up to date by the status poller.
    addresses: Vec<net::Addr>,
    /// Who is in the game, or why that cannot be told.
    players: Vec<Player>,
    players_error: Option<String>,
    banned: Vec<Banned>,
    vitals: Option<Vitals>,
    /// The server that this window saw last, until it is stopped on purpose.
    seen: Option<Seen>,
    /// What the running server read when it was started.
    started_with: Option<Settings>,
    /// Mistakes in game scripts, with the script mod they belong to.
    script_errors: Vec<(ScriptError, Option<String>)>,
    /// Parts that the server goes without, because they ended the map.
    left_out: Vec<LeftOut>,
    /// Maps and mods of the running server that have a newer version.
    newer: Vec<Newer>,
    /// The server crashed and was started again, until the user has read it.
    mended: Option<Mended>,
    /// The address that friends have, when the server is at another one now.
    old_invite: Option<String>,
    /// A newer version of this program.
    update: Option<String>,
    /// What had the keyboard's focus before a dialog came up.
    focus: Option<egui::Id>,
    /// The message being typed for the players.
    message: String,
    /// Windows opens this window at sign-in.
    starts_with_windows: bool,
    /// Tells the status poller that the player list is on screen.
    players_visible: Arc<AtomicBool>,
    /// Last server state seen, so state changes can be written to the log.
    ready_pid: Option<u32>,
    pending_status_alert: bool,
    last_state: Option<State>,
    log: Vec<String>,
    /// Title of the job running on a worker thread, if any.
    busy: Option<String>,
    /// Answer to "keep it open?" when closed in the middle of a job.
    closing: Option<(Closing, Receiver<bool>)>,
    close_anyway: bool,

    /// Worker threads send their results here.
    tx: Sender<Message>,
    rx: Receiver<Message>,
    dialog: Option<Dialog>,
    toast: Option<(String, Instant)>,

    net_findings: Option<Vec<(Level, String)>>,
    net_check_running: bool,
    /// Map name -> picture file (`None` while there is none, or none yet).
    pictures: HashMap<String, Option<PathBuf>>,
    /// The map gallery, while it is open, and what is searched in it.
    picker: Option<Picker>,
    map_search: String,
    game_night: pages::GameNight,
    quick_play: Option<pages::QuickPlay>,
    preset_name: String,
    /// The server is down, and is started again as soon as that works.
    retrying: bool,
    /// When a start with Windows is tried again that found the settings held.
    resume_at: Option<Instant>,
    recap: Option<scores::Recap>,
    scores: Vec<Game>,
    scores_by_player: bool,
    log_search: String,
    /// What the server said, and whether the Log page shows that (1) or what
    /// this program did (0).
    server_log: Vec<Line>,
    log_view: usize,
    server_log_visible: Arc<AtomicBool>,
    /// The command being typed for the server, and the ones before.
    console_line: String,
    console_history: Vec<String>,
    console_at: usize,
    saves: Vec<Save>,
    /// Actions named on the command line (`--do start`), carried out once the window is ready.
    queued: Vec<String>,
    /// What the in-game script last reported (live actions), if anything.
    live: Option<LiveStatus>,
    /// The box for a message in the middle of the screen.
    live_text: String,
    /// Slot for "Save now".
    live_slot: String,
    /// A live command was sent and its answer is not back yet.
    live_pending: bool,
    /// Tells the watcher that the server files are not on this PC yet.
    needs_files: Arc<AtomicBool>,
    /// They have come since: time to go on.
    files_came: bool,
    /// What the server files were needed for: Go public, and not Start server.
    wants_public: bool,
    /// What a dialog asks about, and the answer to come.
    asked: Option<(Action, Receiver<bool>)>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let data = paths::data_dir();
        let found = OnDisk::read(&data);
        let games = scores::load(&data);
        // BSM_START_TAB opens a given page first (used for screenshots and support).
        let tab = match std::env::var("BSM_START_TAB").unwrap_or_default().to_lowercase().as_str() {
            "rules" => Tab::Rules,
            "mods" => Tab::Mods,
            "cheats" => Tab::Cheats,
            "graphics" => Tab::Graphics,
            "ingame" => Tab::InGame,
            "automation" => Tab::Automation,
            "friends" => Tab::Friends,
            "setup" => Tab::Setup,
            "scores" => Tab::Scores,
            "log" => Tab::Log,
            _ => Tab::Host,
        };
        let window = match cc.window_handle().map(|handle| handle.as_raw()) {
            Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get() as HWND,
            _ => std::ptr::null_mut(),
        };
        let mut app = App {
            window,
            addresses: net::addresses(),
            banned: rcon::banned(&data),
            update: update::known(&data),
            starts_with_windows: std::env::current_exe().is_ok_and(|exe| autostart::is_on(&exe)),
            log: vec![format!("{APP_TITLE} {VERSION} - data folder: {}", data.display())],
            recap: scores::recap(&games),
            scores: scores::best(games),
            queued: {
                let args: Vec<String> = std::env::args().collect();
                args.windows(2).filter(|w| w[0] == "--do").map(|w| w[1].to_lowercase()).collect()
            },
            ..App::with(Settings::default(), tab)
        };
        match found {
            Ok(disk) => app.begin_with(&disk),
            Err(e) => app.unread = Some(e.to_string()),
        }
        shell::fit_on_screen(window);
        app.start_status_poller(cc.egui_ctx.clone());
        app.start_server_log(cc.egui_ctx.clone());
        app.start_update_look(cc.egui_ctx.clone());
        app.start_steam_look(cc.egui_ctx.clone());
        app.refresh(&cc.egui_ctx);
        app
    }

    /// A window that knows nothing of this PC yet. It starts no threads, so the
    /// tests can draw it.
    fn with(settings: Settings, tab: Tab) -> Self {
        let (tx, rx) = channel();
        App {
            window: std::ptr::null_mut(),
            saved: settings.clone(),
            settings,
            saver: Default::default(),
            unread: None,
            tab,
            discovery: Discovery::default(),
            discovered: false,
            status: None,
            public: None,
            listing: Default::default(),
            code_works: false,
            pending_public: None,
            addresses: Vec::new(),
            players: Vec::new(),
            players_error: None,
            banned: Vec::new(),
            vitals: None,
            seen: None,
            started_with: None,
            script_errors: Vec::new(),
            newer: Vec::new(),
            mended: None,
            old_invite: None,
            update: None,
            left_out: Vec::new(),
            focus: None,
            message: String::new(),
            starts_with_windows: false,
            players_visible: Arc::default(),
            ready_pid: None,
            pending_status_alert: false,
            last_state: None,
            log: Vec::new(),
            busy: None,
            closing: None,
            close_anyway: false,
            tx,
            rx,
            dialog: None,
            toast: None,
            net_findings: None,
            net_check_running: false,
            pictures: HashMap::new(),
            picker: None,
            map_search: String::new(),
            game_night: pages::GameNight::default(),
            quick_play: None,
            preset_name: String::new(),
            settings_error: None,
            retrying: false,
            resume_at: None,
            recap: None,
            scores: Vec::new(),
            scores_by_player: false,
            log_search: String::new(),
            server_log: Vec::new(),
            log_view: 0,
            server_log_visible: Arc::default(),
            console_line: String::new(),
            console_history: Vec::new(),
            console_at: 0,
            saves: Vec::new(),
            queued: Vec::new(),
            live: None,
            live_text: String::new(),
            live_slot: "1".into(),
            live_pending: false,
            needs_files: Arc::default(),
            files_came: false,
            wants_public: false,
            asked: None,
        }
    }

    /// The first time that the settings could be read.
    fn begin_with(&mut self, disk: &OnDisk) {
        self.unread = None;
        self.settings = disk.settings();
        self.saved = self.settings.clone();
        self.saver = saving::Saver::new(disk);
        let Some(damage) = &disk.damage else { return };
        fsutil::damage_news(); // told here
        self.log.push(damage.explain());
        let mut text =
            tlf("{}\n\nLook through your settings before you start the server.", &[&damage.explain()]);
        // Without its password, for example, it would be open to everybody.
        let starts = |action: &String| matches!(action.as_str(), "start" | "public" | autostart::ACTION);
        if self.queued.iter().any(starts) {
            self.queued.retain(|action| !starts(action));
            text += &tl(" It was not started by itself because of this.");
        }
        self.dialog = Some(Dialog::notice("Some settings are lost", text));
    }

    fn running(&self) -> bool {
        self.status.as_ref().map(|s| s.state != State::Stopped).unwrap_or(false)
    }

    fn server_port(&self) -> u16 {
        self.status
            .as_ref()
            .filter(|s| s.state != State::Stopped)
            .map(|s| s.port)
            .unwrap_or(self.settings.port)
    }

    /// The way in for players on the internet, while the server runs.
    fn open_to_internet(&self) -> Option<&Opening> {
        self.public.as_ref().filter(|_| self.running())
    }

    /// The same, once players can use it: BOIII's master server has to know a
    /// friend code first.
    fn way_in(&self) -> Option<&Opening> {
        self.open_to_internet().filter(|open| open.friend_code().is_none() || self.code_works)
    }

    fn needed_by_players(&self) -> Needed {
        content::needed(&self.discovery.maps, &self.discovery.mods, &self.settings)
    }

    /// Friends join with this code of the server; there is no other way in.
    fn friend_code(&self) -> Option<&str> {
        self.way_in().filter(|_| self.settings.tunnel_address().is_none())?.friend_code()
    }

    /// Where friends find the server.
    fn invite_address(&self) -> String {
        let public = self.way_in().map(|o| o.address.as_str());
        if let Some(address) = self.settings.tunnel_address().or(public) {
            return address.into();
        }
        let ip = net::preferred(&self.addresses).map_or("127.0.0.1".into(), |a| a.ip.to_string());
        format!("{ip}:{}", self.server_port())
    }

    /// The command a friend pastes into the game console, or what to do with
    /// the friend code.
    fn invite(&self) -> String {
        net::connect_to(&self.invite_address(), &self.settings.password)
    }

    /// Who cannot use that command.
    fn limit_of_invite(&self) -> Option<&'static str> {
        if self.settings.tunnel_address().is_some() || self.way_in().is_some() {
            return None;
        }
        if self.open_to_internet().is_some() {
            return Some(
                "BOIII's master server does not know the friend code yet. Until then, this works in your home \
                 network only.",
            );
        }
        net::limit_of_invite(net::preferred(&self.addresses)?.kind)
    }

    /// The invite is on the clipboard, on its way to the friends.
    fn invite_was_copied(&mut self) {
        if self.settings.tunnel_address().is_none() {
            if let Some(open) = self.way_in() {
                sent_invite::note(&paths::data_dir(), &open.address);
            }
        }
        self.old_invite = None;
    }

    /// Some jobs should not end halfway, such as opening the router's port, and
    /// a running server should not lose its care by accident.
    fn ask_before_closing(&mut self, ctx: &egui::Context) {
        match self.closing.as_ref().map(|(what, answer)| (*what, answer.try_recv())) {
            Some((_, Ok(true))) => return self.leave(ctx),
            Some((Closing::Server, Ok(false))) => {
                self.closing = None;
                self.queued.insert(0, STOP_AND_CLOSE.into());
            }
            Some((_, Err(TryRecvError::Empty))) | None => {}
            Some(_) => self.closing = None,
        }
        if self.close_anyway || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        // A job that waits for an answer is not in the middle of anything.
        let waits = self.dialog.is_some() && self.closing.is_none();
        let job = self.busy.clone().filter(|job| must_finish(job) && !waits);
        let (what, question) = if let Some(job) = job {
            (Closing::Halfway, Dialog::before_closing(&job))
        } else if self.has_own_server() && !install::is_closing_windows() {
            (
                Closing::Server,
                match self.retrying && !self.running() {
                    true => Dialog::about_trying(),
                    false => Dialog::about_the_server(self.open_to_internet().is_some()),
                },
            )
        } else {
            return;
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if self.closing.is_none() {
            let (reply, answer) = channel();
            self.dialog = Some(Dialog { reply: Some(reply), ..question });
            self.closing = Some((what, answer));
        }
    }

    /// A server that this program started is running, or is started again as
    /// soon as that works.
    fn has_own_server(&self) -> bool {
        self.retrying || self.status.as_ref().is_some_and(|s| s.managed && s.state != State::Stopped)
    }

    /// Closes the window. A running server is looked after without it.
    fn leave(&mut self, ctx: &egui::Context) {
        self.closing = None;
        self.close_anyway = true;
        if self.has_own_server() {
            if let Err(e) = bsm_core::background::start(&paths::exe_dir(), &paths::data_dir()) {
                let text = format!(
                    "{e}\n\nThe server runs on, but nobody looks after it then. If that is all right, close \
                     the window again."
                );
                self.dialog = Some(Dialog::notice("That did not work", text));
                return;
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// After a dialog or the gallery: back to where the keyboard was.
    fn focus_again(&self, ctx: &egui::Context) {
        if let Some(widget) = self.focus {
            ctx.memory_mut(|m| m.request_focus(widget));
        }
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    /// Files dropped on the window become script mods.
    fn take_dropped_files(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        let files: Vec<PathBuf> = dropped.into_iter().filter_map(|file| file.path).collect();
        if !files.is_empty() && self.dialog.is_none() {
            actions.push(Action::AddScriptMods(files));
        }
    }

    /// Saves the settings shortly after they change, when they are valid.
    fn autosave(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.unread.is_some() || !self.saver.has_arrived(&mut self.settings, &mut self.saved, now) {
            return;
        }
        let Some(wait) = self.saver.wait(&self.settings, &self.saved, now) else {
            self.settings_error = None;
            return;
        };
        if let Err(e) = server::validate_settings(&self.settings.sanitized()) {
            self.settings_error = Some(e.to_string());
            return;
        }
        self.settings_error = self.saver.error.clone();
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        let wake = ctx.clone();
        self.saver.begin(&self.settings, &self.saved, &paths::data_dir(), move || wake.request_repaint());
    }

    fn save_now(&mut self) -> bsm_core::Result<()> {
        self.saver.save_now(&mut self.settings, &mut self.saved, &paths::data_dir())
    }

    /// `BoiiiServerMaker.exe --do start` (also public, stop, resume, setup, netcheck, favorite, report),
    /// for shortcuts and scripts. Runs one queued action whenever the window is idle.
    fn run_queued_action(&mut self, ctx: &egui::Context) {
        let idle = self.discovered && self.busy.is_none() && self.dialog.is_none();
        let running = self.running();
        if self
            .pending_public
            .as_mut()
            .is_some_and(|p| p.cancelled(&self.settings, self.discovery.tool, running))
        {
            self.pending_public = None;
            self.toast("Automatic public start cancelled.");
        }
        if idle
            && self.pending_public.is_some()
            && (self.discovery.tool == ServerTool::Installed || self.discovery.server_files)
        {
            self.pending_public = None;
            self.files_came = false;
            self.perform(ctx, Action::HostPublic);
            return;
        }
        if idle && self.pending_public.is_none() && std::mem::take(&mut self.files_came) && !self.running() {
            self.perform(ctx, Action::GoOn);
            return;
        }
        if !idle || self.queued.is_empty() {
            return;
        }
        // Nobody may be there to answer a dialog, or to press Start.
        if self.queued[0] == autostart::ACTION {
            const AGAIN: Duration = Duration::from_secs(10);
            if self.resume_at.is_some_and(|at| Instant::now() < at) {
                return ctx.request_repaint_after(AGAIN);
            }
            if let Err(e) = self.save_now() {
                if self.resume_at.is_none() {
                    self.log.push(format!("The server is started as soon as the settings can be saved. {e}"));
                }
                self.resume_at = Some(Instant::now() + AGAIN);
                return ctx.request_repaint_after(AGAIN);
            }
        }
        let action = match self.queued.remove(0).as_str() {
            "start" => Action::Start,
            "public" => Action::GoPublic,
            "stop" => Action::Stop,
            STOP_AND_CLOSE => Action::StopAndClose,
            autostart::ACTION => Action::Resume,
            "setup" => Action::Setup,
            "netcheck" => Action::NetCheck,
            "favorite" => Action::Favorite,
            "report" => Action::Report,
            _ => return,
        };
        self.perform(ctx, action);
    }

    /// One picture of the window. Nothing is carried out yet.
    fn draw(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        self.sidebar(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::same(16.0)))
            .show(ctx, |ui| {
                if let Some(e) = &self.unread {
                    let text = tlf(
                        "Your settings could not be read yet, so nothing is saved or started. This program keeps trying. {}",
                        &[e],
                    );
                    icon_label(ui, icons::WARNING, &text, 14.5, WARN);
                }
                let usable = self.dialog.is_none() && self.picker.is_none() && self.unread.is_none();
                ui.add_enabled_ui(usable, |ui| {
                    let scrolls = self.top_scrolls(ui);
                    if !scrolls {
                        self.top(ui, ctx, actions);
                    }
                    // Each page keeps its own place.
                    let area = egui::ScrollArea::vertical().id_salt(self.tab as usize);
                    let page = area.auto_shrink([false, false]).show(ui, |ui| {
                        if scrolls {
                            self.top(ui, ctx, actions);
                        }
                        match self.tab {
                            Tab::Host => self.host_page(ui, ctx, actions),
                            Tab::Rules => self.rules_page(ui),
                            Tab::Mods => self.mods_page(ui, actions),
                            Tab::Cheats => self.cheats_page(ui, actions),
                            Tab::Graphics => self.graphics_page(ui),
                            Tab::InGame => self.ingame_page(ui, actions),
                            Tab::Friends => self.friends_page(ui, actions),
                            Tab::Automation => self.automation_page(ui, actions),
                            Tab::Scores => self.scores_page(ui),
                            Tab::Setup => self.setup_page(ui, actions),
                            Tab::Log => self.log_page(ui, actions),
                        }
                        keyboard(ui);
                    });
                    // egui's Tab key stops here when the page is longer than the window.
                    let words = i18n::tl("The page. Page Up and Page Down scroll it.");
                    ctx.accesskit_node_builder(page.id.with("area"), |node| node.set_name(words));
                });
            });
        self.map_gallery(ctx);
        self.draw_overlays(ctx);
    }

    /// What is above the page: the state of the server, and what has to be said.
    fn top(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let before = ui.cursor().top();
        self.header(ui, ctx, actions);
        ui.add_space(12.0);
        self.restart_notice(ui, actions);
        if let Some(e) = &self.settings_error {
            icon_label(ui, icons::WARNING, &format!("Not saved yet: {e}"), 14.5, WARN);
        }
        let height = ui.cursor().top() - before;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("top"), height));
    }

    /// In a low window that would leave no room for the page, so it scrolls away with it.
    fn top_scrolls(&self, ui: &egui::Ui) -> bool {
        const PAGE: f32 = 260.0;
        let height: f32 = ui.data(|d| d.get_temp(egui::Id::new("top"))).unwrap_or(0.0);
        ui.available_height() < height + PAGE
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        i18n::set_language(&self.settings.language);
        self.handle_messages(ctx);
        if self.pending_status_alert && ctx.input(|i| i.focused) && self.dialog.is_none() {
            self.show_status_alert();
        }
        self.ask_before_closing(ctx);
        self.players_visible.store(self.tab == Tab::Host, Ordering::Relaxed);
        self.server_log_visible.store(self.tab == Tab::Log && self.log_view == 1, Ordering::Relaxed);
        let mut actions = Vec::new();
        self.take_dropped_files(ctx, &mut actions);
        self.shortcuts(ctx);
        if self.dialog.is_none() && self.picker.is_none() {
            self.focus = ctx.memory(|m| m.focused());
        }

        self.draw(ctx, &mut actions);
        // Nothing is done with settings that nobody knows yet.
        if let Some(action) = self.agreed_to().filter(|_| self.unread.is_none()) {
            self.perform(ctx, action);
        }

        for action in actions.into_iter().filter(|_| self.unread.is_none()).collect::<Vec<_>>() {
            self.ask_or_perform(ctx, action);
        }
        self.run_queued_action(ctx);
        self.autosave(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let has_work = self.unread.is_none() && self.saver.has_work(&self.settings, &self.saved);
        if !has_work || server::validate_settings(&self.settings.sanitized()).is_err() {
            return;
        }
        // The last chance: another program may hold the file for a moment.
        for _ in 0..5 {
            if self.save_now().is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

fn window_icon() -> Option<Arc<egui::IconData>> {
    let image = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Some(Arc::new(egui::IconData { rgba: image.into_raw(), width, height }))
}

/// Starts the classic window when this one cannot be shown.
fn fall_back_to_classic() {
    let classic = paths::exe_dir().join("BoiiiServerMakerClassic.exe");
    if classic.is_file() {
        let _ = std::process::Command::new(classic).spawn();
    }
}

/// The ways to draw the window, in the order in which they are tried.
///
/// DirectX 12 is part of Windows, so it also works with a basic display driver
/// and over Remote Desktop. It takes the graphics card that uses the least
/// power: the other one is free for a game on the same PC.
fn ways_to_draw() -> [(&'static str, eframe::Renderer, egui_wgpu::WgpuConfiguration); 3] {
    // Without this, hundreds of megabytes are set aside, as for a game.
    let small = || {
        let usual = egui_wgpu::WgpuConfiguration::default();
        let describe = usual.device_descriptor.clone();
        let memory_hints = wgpu::MemoryHints::MemoryUsage;
        egui_wgpu::WgpuConfiguration {
            device_descriptor: Arc::new(move |card| wgpu::DeviceDescriptor {
                memory_hints: memory_hints.clone(),
                ..describe(card)
            }),
            ..usual
        }
    };
    let directx = egui_wgpu::WgpuConfiguration {
        supported_backends: wgpu::Backends::DX12,
        power_preference: wgpu::PowerPreference::LowPower,
        ..small()
    };
    let vulkan = egui_wgpu::WgpuConfiguration { supported_backends: wgpu::Backends::VULKAN, ..small() };
    [
        ("DirectX 12", eframe::Renderer::Wgpu, directx),
        ("Vulkan", eframe::Renderer::Wgpu, vulkan),
        ("OpenGL", eframe::Renderer::Glow, small()),
    ]
}

fn main() {
    server::keep_output_if_asked();
    if std::env::args().any(|a| a == "--classic") {
        fall_back_to_classic();
        return;
    }
    // If none of the ways to draw it works, the classic window opens.
    crash::write_down(paths::data_dir());
    let mut errors: Vec<String> = Vec::new();
    for (way, renderer, wgpu_options) in ways_to_draw() {
        let mut viewport = egui::ViewportBuilder::default()
            .with_title(format!("{APP_TITLE} {VERSION}"))
            .with_inner_size([1120.0, 800.0]) // or what the screen has room for
            .with_min_inner_size(SMALLEST)
            .with_drag_and_drop(true);
        if let Some(icon) = window_icon() {
            viewport = viewport.with_icon(icon);
        }
        let options = eframe::NativeOptions { renderer, wgpu_options, viewport, ..Default::default() };
        // A mistake while it is open brings it back too: the server may need it.
        let before = errors.last().cloned();
        let create: eframe::AppCreator = Box::new(move |cc| {
            let mut app = App::new(cc);
            if let Some(why) = before {
                app.log.push(format!("ERROR: this window was opened again. {why}"));
                app.queued.clear(); // `--do` was for the first one
            }
            Ok(Box::new(app))
        });
        match crash::contained(|| eframe::run_native(APP_TITLE, options, create)) {
            Ok(Ok(())) => return,
            Ok(Err(e)) => errors.push(format!("{way}: {e}")),
            Err(e) => errors.push(format!("{way}: {e}")),
        }
    }
    // Keep the reason, so a support question can be answered.
    let _ = std::fs::write(
        paths::data_dir().join("window-error.txt"),
        format!(
            "The main window could not be shown.\r\n{}\r\nThe classic window was started instead.\r\n",
            errors.join("\r\n")
        ),
    );
    fall_back_to_classic();
}

#[cfg(test)]
mod pending_tests {
    use super::*;
    #[test]
    fn cancel_a_stale_install_but_keep_an_active_download() {
        let s = Settings::default();
        let mut pending = PendingPublic::new(s.clone(), ServerTool::NotThere);
        pending.requested -= std::time::Duration::from_secs(181);
        assert!(pending.cancelled(&s, ServerTool::NotThere, false));
        assert!(!pending.cancelled(&s, ServerTool::Installing, false));
        assert!(!pending.cancelled(&s, ServerTool::Installed, false));
        assert!(pending.cancelled(&s, ServerTool::NotThere, false));
        assert!(pending.cancelled(&s, ServerTool::Installed, true));
        assert!(pending.cancelled(&Settings { listed: false, ..s }, ServerTool::Installed, false));
    }
}
