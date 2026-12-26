//! What the buttons do. Pages push an [`Action`] while drawing; [`App::perform`]
//! carries it out once the frame is finished.
//!
//! Quick actions run right here. Slow ones are handed to [`App::run_job`] as a
//! job function, which runs on a worker thread.

use crate::background::{JobResult, Message};
use crate::i18n::{tl, tlf};
use crate::shell::{open_in_explorer, open_url};
use crate::{App, Dialog, Tab};
use bsm_core::caretaker::count_players;
use bsm_core::left_out::{self, Cause, Part};
use bsm_core::rcon::{self, Player};
use bsm_core::server::{self, Env, SetupOptions, State};
use bsm_core::server_log::{Line, Tone};
use bsm_core::{
    autostart, direct, discord, game, live, net, netcheck, paths, public, report, saves, script_mods, steam,
    steamcmd, update, Error,
};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender, TryRecvError};

const REPORT_COPIED: &str = "The report is on the clipboard. Paste it into your bug report or message.\n\n\
    Passwords, account names, your Windows user name, internet addresses and player ids were taken out. \
    Player names can still be in the server's output, so read it before you post it.";

const FILES_HERE: &str = "The server files are on this PC now. Go on?\n\n\
    The first start puts the files in place, which can take a few minutes.";

const NO_STEAM: &str = "\"Install through Steam\" needs the Steam program, and it was not found on this PC. \
    Install it from store.steampowered.com, or use \"Download with steamcmd\" below: that works without it.";

/// Steam's app id of "Call of Duty: Black Ops III - Unranked Dedicated Server".
const SERVER_APP_ID: u32 = 545990;

/// Things the user asked for during a frame, carried out after drawing.
pub enum Action {
    // Server
    Start,
    /// Start if needed, and open the server to the internet.
    GoPublic,
    /// Explicit click next to the public hosting disclosure.
    HostPublic,
    CancelPublic,
    /// The server files have come: offer to go on with what needed them.
    GoOn,
    /// Close it to the internet again; the server keeps running.
    GoPrivate,
    /// Send the server to the user's friends in BOIII.
    InviteFriends,
    Stop,
    Restart,
    /// The same without these parts, and why: what happened to the map.
    RestartWithout(Vec<Part>, String, Cause),
    /// Stops the server and closes the window.
    StopAndClose,
    /// The user has read that the server was started again.
    MendedRead,
    /// Uses again what was left out.
    UseAgain,
    /// Windows was started: start the server the way it was.
    Resume,
    /// Open this window at sign-in, or no longer.
    StartWithWindows(bool),
    Kick(Player),
    /// Kick, now and whenever they come back.
    Ban(Player),
    /// Take somebody (by id) off the ban list.
    Unban(String),
    /// A message to everybody in the game.
    Say(String),
    /// A command for the server's console.
    Console(String),
    /// Think of a server password.
    NewPassword,
    Play,
    Setup,
    Repair,
    Refresh,

    // Friends
    CopyInvite,
    /// The invite with all that a new player needs.
    CopyMessage,
    Favorite,
    NetCheck,
    /// Put what a helper needs to know on the clipboard.
    Report,
    /// Put text on the clipboard; the label names it in the toast ("Log copied").
    Copy(String, &'static str),

    // Server files and folders
    SteamInstall,
    Steamcmd,
    PickServerDir,
    ImportGateway,
    TestGateway,
    PickGameDir,
    AutoDirs,
    Open(PathBuf),
    OpenUrl(String),
    /// Asks now whether there is a newer version of this program.
    LookForUpdate,
    /// The page of a Workshop item, by its id.
    OpenWorkshop(String),
    GoTo(Tab),

    // Script mods
    PickScriptFiles,
    PickScriptFolder,
    AddScriptMods(Vec<PathBuf>),
    RemoveScriptMod(String),

    // Automation
    CheckDiscord,

    // Presets and saved games
    SavePreset,
    LoadPreset(String),
    DeletePreset(String),
    ResumeLocal(saves::Save),
    ContinueSave(String),
    DeleteSave(String),

    // Live actions on the running game (In-game tab)
    Live(live::Command),
}

/// A question before something that cannot be taken back.
#[derive(Debug, PartialEq, Eq)]
struct Question {
    title: String,
    text: String,
    yes: &'static str,
}

impl App {
    /// For what a button asks for. What `--do` and a job ask for goes on
    /// without a question: nobody may be there to answer it.
    pub(crate) fn ask_or_perform(&mut self, ctx: &egui::Context, action: Action) {
        let Some(Question { title, text, yes }) = self.question_before(&action) else {
            return self.perform(ctx, action);
        };
        let (reply, answer) = channel();
        let no = Some("Cancel");
        self.dialog = Some(Dialog { title, text, yes, no, cancel: false, reply: Some(reply) });
        self.asked = Some((action, answer));
    }

    /// What the user has just said yes to.
    pub(crate) fn agreed_to(&mut self) -> Option<Action> {
        let (action, answer) = self.asked.as_ref()?;
        let is_job =
            !matches!(action, Action::DeleteSave(_) | Action::RemoveScriptMod(_) | Action::DeletePreset(_));
        if is_job && self.busy.is_some() {
            return None; // Only one at a time: it would be forgotten.
        }
        let answer = answer.try_recv();
        if answer == Err(TryRecvError::Empty) {
            return None;
        }
        // Without an answer another message took the place of the question.
        self.asked.take().filter(|_| answer == Ok(true)).map(|(action, _)| action)
    }

    /// What would be lost by this, if anything is.
    fn question_before(&self, action: &Action) -> Option<Question> {
        let ask = |title: String, text: String, yes| Some(Question { title, text, yes });
        match action {
            Action::Stop => ask(tl("Stop the server?"), self.who_is_dropped()?, "Stop server"),
            Action::Restart | Action::RestartWithout(..) | Action::UseAgain => {
                ask(tl("Restart the server?"), self.who_is_dropped()?, "Restart now")
            }
            Action::DeleteSave(slot) => {
                let save = self.saves.iter().find(|save| save.slot == *slot)?;
                let name = if slot == "auto" { tl("Autosave") } else { tlf("Slot {}", &[slot]) };
                let (round, map) = (save.round.to_string(), self.discovery.map_title(&save.map));
                let text = tlf("{}, round {} on {}. This cannot be undone.", &[&name, &round, &map]);
                ask(tl("Delete this saved game?"), text, "Delete")
            }
            Action::RemoveScriptMod(name) => {
                let text = tl("Its files are deleted from this program. This cannot be undone.");
                ask(tlf("Remove {}?", &[name]), text, "Remove")
            }
            Action::DeletePreset(name) => {
                ask(tlf("Delete the preset {}?", &[name]), tl("This cannot be undone."), "Delete")
            }
            _ => None,
        }
    }

    /// None while nobody is in the game. Counts what the server says: the list
    /// of names is not kept up to date on every page.
    fn who_is_dropped(&self) -> Option<String> {
        let status = self.status.as_ref().filter(|_| self.running())?;
        match count_players(status) {
            0 => None,
            1 => Some(tl(
                "One player is in the game. They are dropped, and the game is lost unless it was saved.",
            )),
            n => Some(tlf(
                "{} players are in the game. They are dropped, and the game is lost unless it was saved.",
                &[&n.to_string()],
            )),
        }
    }

    /// Uses the port Proton VPN forwards, so friends can reach the server.
    fn follow_vpn_port(&mut self) {
        let lines = std::cell::RefCell::new(Vec::new());
        if let Some(port) = bsm_core::vpn::apply_forwarded_port(&mut self.settings, &|l| {
            lines.borrow_mut().push(l.to_string())
        }) {
            self.log.extend(lines.into_inner());
            self.toast(tlf("Proton VPN forwards port {}. The server now uses it.", &[&port.to_string()]));
        }
    }

    fn kick(&mut self, ctx: &egui::Context, player: Player) {
        self.run_job(ctx, "Remove a player", move |env, log, _| {
            server::console(env)?.kick(&player)?;
            log(&format!("{} was removed from the game.", player.name));
            Ok(())
        });
    }

    pub(crate) fn perform(&mut self, ctx: &egui::Context, action: Action) {
        if matches!(
            action,
            Action::Start | Action::GoPublic | Action::GoPrivate | Action::Stop | Action::CancelPublic
        ) {
            self.pending_public = None;
        }
        if matches!(action, Action::Start | Action::GoOn | Action::Restart | Action::Setup | Action::Repair) {
            self.follow_vpn_port();
        }
        match action {
            Action::Start => {
                self.wants_public = false;
                self.run_job(ctx, "Start server", start_job);
            }
            Action::Stop => {
                self.run_job(ctx, "Stop server", |env, log, _| public::stop_for_players(env, log).map(drop))
            }
            Action::StopAndClose => self.run_job(ctx, "Stop server", |env, log, tx| {
                public::stop_for_players(env, log)?;
                let _ = tx.send(Message::Close);
                Ok(())
            }),
            Action::Restart => self.run_job(ctx, "Restart server", |env, log, _| {
                server::prepare_players(env, log);
                server::restart(env, log)?;
                // A public server stays public, also on another port.
                public::keep_open(env, log).map_err(Error::other)
            }),
            Action::RestartWithout(parts, why, cause) => {
                for part in parts {
                    let done = match &part {
                        // Its mistake does not go away by itself.
                        Part::ScriptMod(name) if cause == Cause::Mistake => {
                            self.settings.script_mods.retain(|n| n != name);
                            self.toast(format!("{name} is switched off"));
                            Ok(true)
                        }
                        part => left_out::add(&paths::data_dir(), part, &why, cause),
                    };
                    if let Err(e) = done {
                        self.dialog = Some(Dialog::notice("That did not work", e.to_string()));
                        return;
                    }
                }
                self.perform(ctx, Action::Restart);
            }
            Action::MendedRead => {
                self.mended = None;
                let env = Env::new(self.settings.clone(), paths::data_dir(), Vec::new());
                std::thread::spawn(move || drop(server::mended_is_read(&env)));
            }
            Action::UseAgain => match left_out::use_all_again(&paths::data_dir()) {
                Ok(()) if !self.running() => self.left_out.clear(),
                Ok(()) => self.perform(ctx, Action::Restart),
                Err(e) => self.dialog = Some(Dialog::notice("That did not work", e.to_string())),
            },
            Action::Resume => {
                self.run_job(ctx, "Start with Windows", |env, log, _| autostart::resume(env, log))
            }
            Action::StartWithWindows(on) => {
                let changed =
                    std::env::current_exe().map_err(Error::from).and_then(|exe| autostart::set(&exe, on));
                match changed {
                    Ok(()) => self.starts_with_windows = on,
                    Err(e) => self.dialog = Some(Dialog::notice("Start with Windows", e.to_string())),
                }
            }
            Action::GoOn => {
                let (public, wake) = (self.wants_public, ctx.clone());
                let title = if public { "Go public" } else { "Start server" };
                self.run_job(ctx, title, move |env, log, tx| {
                    if !ask(tx, &wake, "The server files are here", FILES_HERE.into(), title) {
                        log(&format!("The server files are here. \"{title}\" goes on from there."));
                        return Ok(());
                    }
                    if public {
                        go_public_job(env, log, tx, &wake, false)
                    } else {
                        start_job(env, log, tx)
                    }
                });
            }
            Action::CancelPublic => {
                self.wants_public = false;
                self.toast("Automatic public start cancelled. Steam downloads are managed in Steam.");
            }
            Action::HostPublic => {
                if self.busy.is_some() || self.pending_public.is_some() { return; }
                self.wants_public = false;
                if !self.running() && !self.discovery.server_files && self.discovery.game_dir.is_some()
                    && self.discovery.tool != steam::ServerTool::Installed && steam::has_client() {
                    self.pending_public = Some(crate::PendingPublic::new(self.settings.clone(), self.discovery.tool));
                    if self.discovery.tool == steam::ServerTool::NotThere {
                        self.perform(ctx, Action::SteamInstall);
                    }
                    return;
                }
                let wake = ctx.clone();
                self.run_job(ctx, "Go public", move |env, log, tx| go_public_job(env, log, tx, &wake, true));
            }
            Action::GoPublic => {
                self.wants_public = true;
                let wake = ctx.clone();
                self.run_job(ctx, "Go public", move |env, log, tx| go_public_job(env, log, tx, &wake, false));
            }
            Action::InviteFriends => self.run_job(ctx, "Invite my BOIII friends", |env, log, tx| {
                let text = match direct::invite_friends(env).map_err(Error::other)? {
                    0 => "Your BOIII has no friends in its list yet. Send your friends the invite instead: they add the \
                          server's friend code once."
                        .to_string(),
                    count => format!(
                        "Sent to your BOIII friends ({count}). Whoever is in the game now sees a message and has the \
                         server under Social > Friends from then on. For all others, use \"Copy a message for \
                         friends\"."
                    ),
                };
                log(&text);
                let _ = tx.send(Message::Info("Invite my BOIII friends".into(), text));
                Ok(())
            }),
            Action::GoPrivate => self.run_job(ctx, "Close to the internet", |env, log, tx| {
                if let Some(still_open) = public::make_private(env, log) {
                    log(&still_open);
                    let _ = tx.send(Message::Info("Still open".into(), still_open));
                }
                Ok(())
            }),
            Action::Kick(player) => self.kick(ctx, player),
            Action::Ban(player) => match rcon::ban(&paths::data_dir(), &player) {
                Ok(()) => {
                    self.banned = rcon::banned(&paths::data_dir());
                    self.kick(ctx, player);
                }
                Err(e) => self.dialog = Some(Dialog::notice("Ban", e.to_string())),
            },
            Action::Unban(id) => match rcon::unban(&paths::data_dir(), &id) {
                Ok(()) => self.banned = rcon::banned(&paths::data_dir()),
                Err(e) => self.dialog = Some(Dialog::notice("Allow again", e.to_string())),
            },
            Action::Say(text) => self.run_job(ctx, "Message to the players", move |env, log, _| {
                server::console(env)?.say(&text)?;
                log(&format!("Sent: {}", rcon::clean_message(&text)));
                Ok(())
            }),
            Action::Console(line) => self.console_command(ctx, line),
            Action::NewPassword => match rcon::easy_password() {
                Ok(password) => self.settings.password = password,
                Err(e) => self.toast(e.to_string()),
            },
            Action::Setup => self.run_job(ctx, "Setup", |env, log, tx| setup_job(env, log, tx, false)),
            Action::Repair => self.run_job(ctx, "Repair files", |env, log, tx| setup_job(env, log, tx, true)),
            Action::Refresh => self.refresh(ctx),
            Action::Play => {
                let wake = ctx.clone();
                self.run_job(ctx, "Play", move |env, log, tx| play_job(env, log, tx, &wake));
            }

            Action::CopyInvite => {
                let invite = self.invite();
                ctx.copy_text(invite.clone());
                self.log.push(format!("Copied: {invite}"));
                match self.limit_of_invite() {
                    Some(limit) => self.toast(format!("Invite copied. {limit}")),
                    None if self.friend_code().is_some() => {
                        self.toast("Invite copied. It has the friend code and what to do with it.");
                    }
                    None => self.toast("Invite copied. Friends paste it into the game console (the key below Esc, ~)."),
                }
                self.invite_was_copied();
            }
            Action::CopyMessage => {
                let s = &self.settings;
                let map = self.discovery.map_title(&s.map);
                let needed = self.needed_by_players();
                let address = self.invite_address();
                ctx.copy_text(net::message_for_friends(&s.server_name, &map, &address, &s.password, &needed));
                match self.limit_of_invite() {
                    Some(limit) => self.toast(format!("Message copied. {limit}")),
                    None => self.toast("Message copied. Paste it into your chat."),
                }
                self.invite_was_copied();
            }
            Action::Favorite => self.add_favorite(),
            Action::NetCheck => {
                self.net_check_running = true;
                self.run_job(ctx, "Network check", |env, log, tx| {
                    let report = netcheck::check(env, log);
                    log(&netcheck::format(&report));
                    let _ = tx.send(Message::NetFindings(netcheck::findings(&report)));
                    Ok(())
                });
            }
            Action::Report => {
                let lines = self.log.clone();
                self.run_job(ctx, "Problem report", move |env, _, tx| {
                    let _ = tx.send(Message::Clipboard(report::text(env, &lines)));
                    let _ = tx.send(Message::Info("Problem report".into(), REPORT_COPIED.into()));
                    Ok(())
                });
            }
            Action::Copy(text, label) => {
                ctx.copy_text(text);
                self.toast(tlf("{} copied", &[&tl(label)]));
            }

            Action::SteamInstall if !steam::has_client() => {
                self.dialog = Some(Dialog::notice("Steam is not on this PC", NO_STEAM));
            }
            Action::SteamInstall => {
                open_url(&format!("steam://install/{SERVER_APP_ID}"));
                self.log.push(
                    "Asked Steam to install \"Call of Duty: Black Ops III - Unranked Dedicated Server\" \
                     (free tool, about 5 GB). This window tells you when Steam has finished."
                        .into(),
                );
                self.toast("Steam asks where to put it. This window tells you when it is done");
            }
            Action::Steamcmd => self.download_with_steamcmd(ctx),
            Action::PickServerDir => {
                if let Some(dir) = rfd::FileDialog::new().set_title("Server folder").pick_folder() {
                    self.settings.server_dir = Some(dir);
                    self.refresh(ctx);
                }
            }
            Action::ImportGateway => {
                if let Some(file) = rfd::FileDialog::new().set_title("Import gateway")
                    .add_filter("BSM gateway", &["json"]).pick_file() {
                    match bsm_core::gateway::import(&paths::data_dir(), &file) {
                        Ok(_) => {
                            self.settings.use_gateway = true;
                            if let Err(e) = self.save_now() {
                                self.dialog = Some(Dialog::notice("Import gateway", e.to_string()));
                            }
                        }
                        Err(e) => self.dialog = Some(Dialog::notice("Import gateway", e.to_string())),
                    }
                }
            }
            Action::TestGateway => self.run_job(ctx, "Test gateway ping", |env, log, tx| {
                let text = bsm_core::gateway::check(&env.data_dir)?;
                log(&text);
                let _ = tx.send(Message::Info("Gateway ping".into(), text));
                Ok(())
            }),
            Action::PickGameDir => self.pick_game_dir(ctx),
            Action::AutoDirs => {
                self.settings.server_dir = None;
                self.settings.game_dir = None;
                self.refresh(ctx);
            }
            Action::Open(path) => open_in_explorer(&path),
            Action::OpenUrl(url) => open_url(&url),
            Action::LookForUpdate => self.run_job(ctx, "Looking for a newer version", |env, log, tx| {
                let found = update::look(&env.data_dir)?;
                if found.is_none() {
                    let newest = format!("Version {} is the newest.", bsm_core::VERSION);
                    log(&newest);
                    let _ = tx.send(Message::Info("No newer version".into(), newest));
                }
                let _ = tx.send(Message::Update(found));
                Ok(())
            }),
            // Ids come from files of other people: only digits get through.
            Action::OpenWorkshop(id) => {
                if !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                    open_url(&format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"));
                }
            }
            Action::GoTo(tab) => self.go_to(ctx, tab),

            Action::PickScriptFiles => {
                let picked = rfd::FileDialog::new()
                    .set_title("Script mods")
                    .add_filter("Script mods", &["gsc", "zip"])
                    .pick_files();
                self.add_script_mods(picked.unwrap_or_default());
            }
            Action::PickScriptFolder => {
                let picked = rfd::FileDialog::new().set_title("Folder of a script mod").pick_folder();
                self.add_script_mods(picked.into_iter().collect());
            }
            Action::AddScriptMods(files) => {
                self.tab = Tab::Mods;
                self.add_script_mods(files);
            }
            Action::RemoveScriptMod(name) => {
                match script_mods::remove(&paths::data_dir(), &name) {
                    Ok(()) => self.toast(format!("{name} was removed")),
                    Err(e) => self.dialog = Some(Dialog::notice("Script mods", e.to_string())),
                }
                self.settings.script_mods.retain(|n| *n != name);
                self.discovery.script_mods = script_mods::list(&paths::data_dir());
            }
            Action::CheckDiscord => self.run_job(ctx, "Check the Discord webhook", |env, log, tx| {
                let name = discord::check(&env.settings.discord_webhook)?;
                log(&format!("Discord knows the webhook. Its name there is \"{name}\"."));
                let text = format!(
                    "Discord knows this webhook. It is called \"{name}\" there.\n\nThe message appears in \
                     the channel a few seconds after the server is up."
                );
                let _ = tx.send(Message::Info("The webhook works".into(), text));
                Ok(())
            }),

            Action::SavePreset => {
                let name = self.preset_name.trim().to_string();
                if self.settings.save_preset(&name) {
                    self.preset_name.clear();
                    self.toast(tlf("Preset \"{}\" saved", &[&name]));
                } else {
                    self.toast(tl("Type a name for the preset first"));
                }
            }
            Action::LoadPreset(name) => {
                if let Some(preset) = self.settings.presets.get(&name).cloned() {
                    self.settings.apply_preset(&preset);
                    self.toast(tlf("Preset \"{}\" loaded", &[&name]));
                }
            }
            Action::DeletePreset(name) => {
                self.settings.presets.remove(&name);
                self.toast(tlf("Preset \"{}\" deleted", &[&name]));
            }
            Action::ResumeLocal(save) => {
                if self.resume_candidate() != Some(&save) {
                    self.toast("Saved games changed. Check the latest save.");
                    return;
                }
                match saves::backup_resume(&self.discovery.server_dir, &save) {
                    Ok(path) => self.log.push(format!("Resume backup: {}", path.display())),
                    Err(e) => {
                        self.dialog = Some(Dialog::notice("Continue last game", e.to_string()));
                        return;
                    }
                }
                self.settings.map = save.map;
                self.settings.continue_save = save.slot;
                self.perform(ctx, Action::Start);
            }
            Action::ContinueSave(slot) => self.continue_from_save(slot),
            Action::DeleteSave(slot) => self.delete_save(&slot),
            Action::Live(command) => self.send_live(ctx, command),
        }
    }

    /// Hands a command to the in-game script on a worker thread and reports
    /// in a toast whether the game confirmed it. Does not block other jobs.
    fn send_live(&mut self, ctx: &egui::Context, command: live::Command) {
        if self.live_pending {
            return;
        }
        let (what, what_ar) = match &command {
            live::Command::Say(_) => ("Message".to_string(), tl("Message")),
            live::Command::Save(slot) => {
                (format!("Save to slot {slot}"), tlf("Save to slot {}", &[&slot.to_string()]))
            }
            live::Command::Countdown(_) => ("Countdown".to_string(), tl("Countdown")),
        };
        self.live_pending = true;
        let server_dir = self.discovery.server_dir.clone();
        let tx = self.tx.clone();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let (text, toast) = match live::send_and_wait(&server_dir, command) {
                Ok(Some(true)) => {
                    (format!("{what}: done in the game"), tlf("{}: done in the game", &[&what_ar]))
                }
                Ok(Some(false)) => (
                    format!("{what}: the game reported a problem"),
                    tlf("{}: the game reported a problem", &[&what_ar]),
                ),
                Ok(None) => (
                    format!("{what}: not delivered. Is the game still running?"),
                    tlf("{}: not delivered. Is the game still running?", &[&what_ar]),
                ),
                Err(e) => (format!("{what}: {e}"), format!("{what_ar}: {e}")),
            };
            let _ = tx.send(Message::LiveDone(text, toast));
            wake.request_repaint();
        });
    }

    /// Takes scripts into the library and switches them on.
    fn add_script_mods(&mut self, files: Vec<PathBuf>) {
        let data = paths::data_dir();
        let (mut added, mut problems) = (Vec::new(), Vec::new());
        for file in files {
            match script_mods::import(&data, &file) {
                Ok(name) => added.push(name),
                Err(e) => problems.push(format!("{}: {e}", file.display())),
            }
        }
        for name in &added {
            if !self.settings.script_mods.contains(name) {
                self.settings.script_mods.push(name.clone());
            }
        }
        self.settings.script_mods.sort();
        self.discovery.script_mods = script_mods::list(&data);
        if !added.is_empty() {
            self.log.push(format!("Script mods added: {}", added.join(", ")));
            self.toast(format!("Added and switched on: {}", added.join(", ")));
        }
        if !problems.is_empty() {
            self.dialog = Some(Dialog::notice("Not added", problems.join("\n\n")));
        }
    }

    /// Runs a command on the server. The answer goes into the log.
    fn console_command(&mut self, ctx: &egui::Context, line: String) {
        if line.trim().eq_ignore_ascii_case("quit") {
            // To the server alone it would be a crash, and it would be back at once.
            return self.ask_or_perform(ctx, Action::Stop);
        }
        self.log.push(format!("> {line}"));
        // It is not in the server's own log.
        self.server_log.push(Line { text: format!("> {line}"), tone: Tone::Good });
        let (tx, ctx, settings) = (self.tx.clone(), ctx.clone(), self.saved.clone());
        std::thread::spawn(move || {
            let env = Env::new(settings, paths::data_dir(), Vec::new());
            let answer = server::console(&env).and_then(|console| console.send(&line));
            let answer = match answer {
                Ok(text) if text.trim().is_empty() => "(no answer, which is normal for many commands)".into(),
                Ok(text) => text.trim_end().to_string(),
                Err(e) => format!("ERROR: {e}"),
            };
            let _ = tx.send(Message::Answer(answer));
            ctx.request_repaint();
        });
    }

    fn add_favorite(&mut self) {
        let mut settings = self.settings.clone();
        settings.sanitize();
        let (title, log_line, text) = match game::add_favorite(&Env::discover(settings)) {
            Ok((true, endpoint)) => (
                "Added to Favorites",
                format!("{endpoint} is now in the game's Favorites."),
                tlf(
                    "{} is now in the game's Favorites.\n\nIn the game: open the server browser \
                     and choose Favorites. The server has to be running to show up. If you change the \
                     port, press the star again.",
                    &[&endpoint],
                ),
            ),
            Ok((false, endpoint)) => (
                "Already a favourite",
                format!("{endpoint} is already in the game's Favorites."),
                tlf("{} is already in the game's Favorites.", &[&endpoint]),
            ),
            Err(e) => ("Favorites", e.to_string(), e.to_string()),
        };
        self.log.push(format!("{title}: {log_line}"));
        self.dialog = Some(Dialog::notice(title, text));
    }

    fn pick_game_dir(&mut self, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new().set_title("Black Ops III folder").pick_folder() else {
            return;
        };
        if steam::is_game_dir(&dir) {
            self.settings.game_dir = Some(dir);
            self.refresh(ctx);
        } else {
            self.dialog = Some(Dialog::notice(
                "Not a game folder",
                tl("That folder has no \"zone\" folder, so it is not a Black Ops III install."),
            ));
        }
    }

    /// The next server start loads this save (and its map) instead of starting
    /// fresh. A rotation stays: the server begins it with this map.
    fn continue_from_save(&mut self, slot: String) {
        let Some(save) = self.saves.iter().find(|s| s.slot == slot).cloned() else { return };
        self.settings.continue_save = slot;
        if self.settings.rotation.is_empty() {
            self.settings.map = save.map.clone();
        }
        let round = save.round.to_string();
        self.toast(if self.running() {
            tlf("Restart the server to continue at round {} on {}", &[&round, &save.map])
        } else {
            tlf("Start the server to continue at round {} on {}", &[&round, &save.map])
        });
    }

    fn delete_save(&mut self, slot: &str) {
        let server_dir = self.discovery.server_dir.clone();
        match saves::delete(&server_dir, slot) {
            Ok(_) => {
                self.saves = saves::list(&server_dir);
                if self.settings.continue_save == slot {
                    self.settings.continue_save.clear();
                }
                self.toast(tlf("Save slot {} deleted", &[slot]));
            }
            Err(e) => self.toast(e.to_string()),
        }
    }

    fn download_with_steamcmd(&mut self, ctx: &egui::Context) {
        if !steamcmd::valid_user(self.settings.steam_user.trim()) {
            self.dialog = Some(Dialog::notice(
                "Steam login name needed",
                tl("Type your Steam login name into the box first.\n\nOnly the name is needed here. \
                    The password is typed later, in steamcmd's own window."),
            ));
            return;
        }
        if self.settings.server_dir.is_some() {
            self.dialog = Some(Dialog::notice(
                "steamcmd",
                tl("steamcmd downloads into the default server folder. Press \"Automatic folders\" first."),
            ));
            return;
        }
        let wake = ctx.clone();
        self.run_job(ctx, "Download server files with steamcmd", move |env, log, tx| {
            steamcmd_job(env, log, tx, &wake)
        });
    }
}

// ----------------------------------------------------------------------------
// Jobs: these run on a worker thread (see `App::run_job`).

/// Asks the user a yes/no question from a worker thread and waits for the answer.
pub(crate) fn ask(
    tx: &Sender<Message>,
    wake: &egui::Context,
    title: &str,
    text: String,
    yes: &'static str,
) -> bool {
    let (reply_tx, reply_rx) = channel();
    let question = Message::AskYesNo { title: title.to_string(), text, yes, no: "Cancel", reply: reply_tx };
    let _ = tx.send(question);
    wake.request_repaint();
    reply_rx.recv().unwrap_or(false)
}

/// Runs setup. When the server files are missing, sends the user to the Setup
/// page with instructions instead of failing; returns false in that case.
fn ensure_setup(
    env: &Env,
    options: SetupOptions,
    log: &dyn Fn(&str),
    tx: &Sender<Message>,
) -> Result<bool, Error> {
    Ok(or_get_server_files(server::run_setup(env, options, log), tx)?.is_some())
}

/// Turns "the server files are missing" into instructions on the Setup page (None).
fn or_get_server_files<T>(result: Result<T, Error>, tx: &Sender<Message>) -> Result<Option<T>, Error> {
    match result {
        Ok(done) => Ok(Some(done)),
        Err(Error::NeedServerFiles(why)) => {
            let _ = tx.send(Message::GoTo(Tab::Setup));
            let _ = tx.send(Message::Info(
                "Server files needed".into(),
                format!(
                    "{why}\n\nOn the Setup page use \"Install through Steam\" (easiest) and leave this window \
                     open: it tells you when Steam has finished, and goes on from there. Without the Steam \
                     client use \"Download with steamcmd\"."
                ),
            ));
            Ok(None)
        }
        Err(other) => Err(other),
    }
}

fn setup_job(env: &Env, log: &dyn Fn(&str), tx: &Sender<Message>, repair: bool) -> JobResult {
    let status = server::status(env);
    if repair && status.state != State::Running && (status.pid.is_some() || status.log.is_some()) {
        // It has no map, and it holds the files open. What went wrong is over
        // then, also if the server is gone already.
        server::stop(env, log)?;
    }
    let options = SetupOptions { repair, ..SetupOptions::default() };
    ensure_setup(env, options, log, tx).map(drop)
}

fn start_job(env: &Env, log: &dyn Fn(&str), tx: &Sender<Message>) -> JobResult {
    // Setup is quick when everything is in place, so Start always makes sure of it.
    if !ensure_setup(env, SetupOptions::default(), log, tx)? {
        return Ok(());
    }
    public::start_at_home(env, log)?;
    if env.settings.menu {
        log("Mod menu in the game: hold AIM and press MELEE. FIRE = down, AIM = up, USE = select, MELEE = back.");
    }
    log("If Windows asks whether boiii.exe may use the network, choose Allow.");
    log("You can close this window; the server keeps running until you press Stop.");
    Ok(())
}

fn go_public_job(
    env: &Env,
    log: &dyn Fn(&str),
    tx: &Sender<Message>,
    wake: &egui::Context,
    explicit_click: bool,
) -> JobResult {
    // First, because without them there is nothing to agree to.
    if or_get_server_files(server::server_files_at_hand(env), tx)?.is_none() {
        return Ok(());
    }
    let plan = if explicit_click { public::desktop_plan(env, log) } else { public::plan(env, true, log) };
    // Keep the full question for commands, advanced settings and replacing a block rule.
    let standard = explicit_click
        && !plan.approval_changed
        && env.settings.remember_public
        && !env.settings.menu
        && env.settings.listed
        && env.settings.tunnel_address().is_none()
        && !env.settings.port_forwarded
        && !matches!(plan.firewall, netcheck::Firewall::Blocked);
    if let Some(question) = plan.question().filter(|_| !standard) {
        if !ask(tx, wake, "Go public", question, "Go public") {
            log("Going public was cancelled. Nothing was changed.");
            return Ok(());
        }
    }
    let done = or_get_server_files(public::go(env, &plan, log), tx)?;
    let Some(report) = done else { return Ok(()) };

    log(report.title());
    log(&netcheck::format_findings(&report.findings));
    let mut text = String::new();
    if let Some(address) = &report.address {
        let invite = net::connect_to(address, &env.settings.password);
        let _ = tx.send(Message::Clipboard(invite.clone()));
        if standard
            && direct::code_in(address).is_none()
            && !report.findings.iter().any(|(level, _)| *level == netcheck::Level::Warn)
        {
            log("Checking BOIII's Internet list in the background. The invite is on the clipboard.");
            return Ok(());
        }
        text =
            format!("Send this to the people you want to play with. It is copied already:\n\n{invite}\n\n");
        text.push_str(if direct::code_in(address).is_some() {
            "The friend code stays the same, so they add it only once. \"Invite my BOIII friends\" on the Friends \
             page does that for friends you have in BOIII already.\n\n"
        } else {
            "They press the key below Esc (~) in the game's main menu, paste it with Ctrl+V and press Enter.\n\n"
        });
    } else {
        let _ = tx.send(Message::GoTo(Tab::Friends));
    }
    let findings: Vec<&str> = report.findings.iter().map(|(_, text)| text.as_str()).collect();
    text.push_str(&findings.join("\n\n"));
    let _ = tx.send(Message::Info(report.title().into(), text));
    Ok(())
}

fn play_job(env: &Env, log: &dyn Fn(&str), tx: &Sender<Message>, wake: &egui::Context) -> JobResult {
    let launched = match game::launch(env, false, log) {
        // boiii.exe is missing from the game folder: offer to copy it there.
        Err(Error::NeedClient(why)) => {
            let question = tlf(
                "{}\n\nCopy boiii.exe from the server folder into the game folder now? \
                 Nothing else in the game folder is changed.",
                &[&why.replace("\r\n", "\n")],
            );
            if !ask(tx, wake, "Play", question, "Copy it") {
                log("Play cancelled: boiii.exe is not in the game folder.");
                return Ok(());
            }
            game::launch(env, true, log)?
        }
        other => other?,
    };

    let connect = launched.plan.connect.clone();
    let _ = tx.send(Message::Clipboard(connect.clone()));
    let running = server::status(env).state != State::Stopped;
    log(&game::how_to_join(&launched, running));

    let not_running_yet = if running {
        String::new()
    } else {
        tl("The server is not running yet: press Start server and wait for RUNNING.\n\n")
    };
    let _ = tx.send(Message::Info(
        "Game started".into(),
        tlf(
            "{}When the game shows its main menu:\n\n\
             1. Press the key below Esc (~) to open the console\n2. Paste with Ctrl+V\n3. Press Enter\n\n\
             The join command is already on your clipboard:\n{}",
            &[&not_running_yet, &connect],
        ),
    ));
    Ok(())
}

fn steamcmd_job(env: &Env, log: &dyn Fn(&str), tx: &Sender<Message>, wake: &egui::Context) -> JobResult {
    let intro = tlf(
        "This downloads Valve's steamcmd, then the server files (Steam app {}) with your \
         Steam account \"{}\".\n\n{}",
        &[&SERVER_APP_ID.to_string(), &env.settings.steam_user, &steamcmd::LOGIN_HELP.replace("\r\n", "\n")],
    );
    if !ask(tx, wake, "Download with steamcmd", intro, "Start download") {
        return Ok(());
    }

    let exe = steamcmd::ensure(&env.data_dir, log)?;
    let root = env.data_dir.join("server");
    loop {
        log("steamcmd is running in its own window...");
        if let Some(dir) = steamcmd::run_once(&exe, &root, &env.settings.steam_user, true)? {
            log(&format!("Server files downloaded to {}.", dir.display()));
            let _ = tx.send(Message::FilesCame);
            return Ok(());
        }
        let retry = format!("The server files are not complete yet.\n\n{}", steamcmd::what_went_wrong(&root));
        if !ask(tx, wake, "steamcmd did not finish", retry, "Try again") {
            log("steamcmd download cancelled.");
            return Ok(());
        }
    }
}
