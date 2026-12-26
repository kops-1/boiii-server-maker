//! `bsm.exe`: the same actions as the window app, for a terminal or scripts.

use bsm_core::background;
use bsm_core::caretaker::{self, Caretaker};
use bsm_core::joining::{self, Reach};
use bsm_core::public::Opening;
use bsm_core::server::{self, Env, SetupOptions, State};
use bsm_core::settings::{self, Settings};
use bsm_core::{
    crash, fsutil, left_out, net, netcheck, newer, paths, public, rcon, rules, scores, script_mods,
    sent_invite, server_log, steamcmd, update, Error,
};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const HELP: &str = "\
Boiii Server Maker - command line

  bsm status                 Show what was found on this PC and whether the server runs
  bsm setup [options]        Prepare the server (files, BOIII client, Zombies files, config)
  bsm check-public           Check the running server in the BOIII list without opening any ports
  bsm resume [options]       Back up the newest playable save and start it locally
  bsm start [options]        Start the server (add --wait 180 to wait until it answers)
  bsm public [options]       Start the server and open it to the internet: firewall,
                             router port and the invite in one step. Asks first.
  bsm watch                  Look after the running server until it is stopped (Ctrl+C
                             ends this, not the server): start it again after a crash,
                             keep the router port open, change workshop maps, keep
                             banned players out, and do what the Automation page of
                             the window app says. The window app does the same.
                             --background: go on without this terminal
  bsm play                   Start the game on this PC (on its own port) and show the
                             command that joins your server
  bsm favorite               Add this server to the Favorites list of the game on this PC
  bsm stop [--now]           Stop the server and close the port on the router (with the
                             countdown and save-before-stop you set; --now stops at once)
  bsm save SLOT              Save the game now to slot 1, 2 or 3 (needs --live on)
  bsm players                Show who is in the game (and who is banned)
  bsm kick NUMBER            Remove a player (the number is shown by: bsm players)
  bsm ban NUMBER             Remove a player for good; the window app or bsm watch
                             keeps them out while it runs. Undo with: bsm unban NAME
  bsm say TEXT               Show a message to everybody in the game
  bsm maps                   List the maps this PC can host (official and workshop)
  bsm mods                   List the workshop mods found on this PC
  bsm rules [NAME=VALUE ...] Show or change the game rules: weapon sets, mystery box,
                             chat commands and others, e.g. bsm rules weapon_set=smg
  bsm scripts                List the script mods. All that are on run together, and
                             players need no download
  bsm scripts add FILE       Take in a .gsc file, a folder or a .zip, and switch it on
  bsm scripts on|off|remove NAME
  bsm scripts again          Use again what was left out because it ended the map
  bsm next                   Rotation with workshop maps: restart on the next map
  bsm scores                 Show the best finished games
  bsm saves                  Show the saved games
  bsm join                   Show the connect commands for friends, and what to do if one cannot get in
  bsm log [LINES]            Show the last lines the server wrote (default 40); with
                             --follow also the next ones, until Ctrl+C
  bsm update                 Look for a newer version of this program
  bsm report                 Show what a bug report needs, without passwords, account
                             names and internet addresses
  bsm fetch-server --steam-user NAME
                             Download the server files with steamcmd (you type the
                             password in steamcmd itself; this tool never sees it)
  bsm import-data FILE.zip   Unpack a BOIII data archive into %LOCALAPPDATA%\\boiii

Options (saved for next time):
  --port N           UDP port of the server (default 27017)
  --map NAME         Zombies map, e.g. zm_zod
  --name TEXT        Server name
  --password TEXT    Join password (--password \"\" for none)
  --players N        Maximum players, 1-8 (a script on the server makes room for more
                     than 4; players need no mod)
  --mod ID           Workshop mod to load (see: bsm mods); \"none\" for no mod
  --rotation A,B,C   Maps played one after another (none = stay on --map)
  --scoreboard on|off  Record finished games (see: bsm scores)
  --listed on|off      Show a public server in BOIII's server list
  --forwarded on|off   You opened the port in your router yourself
  --autosave on|off  Save the game at the start of every round (slot auto)
  --autosave-every N  Autosave every N rounds, 1-50 (with --autosave on)
  --save-announce on|off  Tell everyone in the game when it is saved
  --save-who all|menu  Who may save and load from the game chat: all players, or
                     only the names of --menu-players
  --chat-saves on|off  Players type !save 1 / !load 1 in the game chat
  --continue SLOT    (start) Continue from saved game 1, 2, 3, auto (the last autosave)
                       or before (the autosave from before the last start)
  --fog-off on|off   Turn the fog off for every player (BOIII 3.1 or newer on the
                     server and on each player's PC)
  --map-look NAME    Colour grade where the map has it: bw, negative, flare,
                     turned, or none
  --black-white on|off  The same as --map-look bw / none
  --dof-off on|off   No blur when aiming down sights (BOIII 3.1 or newer on the
                     server and on each player's PC)
  --hud-zombies on|off  Show the zombies left in the round
  --hud-health on|off  Show each player's own health
  --hud-timers on|off  Show the round time and the game time
  --hud-round on|off  Show a round number banner when a round starts
  --feed-joins on|off  Feed line when players join or leave
  --feed-downs on|off  Feed line when players go down, are revived or bleed out
  --feed-powerups on|off  Feed line when a power-up drops
  --hud-style NAME   Look of the in-game info and messages: classic, blood,
                     neon, gold, toxic or ghost
  --hud-position left|right  Where the on-screen info sits
  --hud-size small|normal|large  Text size of the on-screen info
  --hud-title TEXT   Line above the on-screen info, up to 32 characters
                     (\"none\" = no title)
  --welcome TEXT     Message for each player when they first spawn (\"none\" = off)
  --messages \"A|B|C\" Messages shown to everyone one after another, at most 6
                     (\"none\" = off)
  --messages-every N Minutes between two messages, 1-120
  --live on|off      Let this tool send commands to the running game (say, save,
                     countdown); needed by bsm save
  --countdown N      Seconds of \"restarting in N\" before bsm stop, 0-120 (0 = none)
                     (needs --live on)
  --save-on-stop on|off  Save the game (slot auto) before bsm stop
                     (needs --live on)
  --menu on|off      In-game mod menu (hold AIM and press MELEE)
  --menu-players L   Names allowed to open the menu, comma separated; \"all\" = everyone
  --god on|off       God mode for every player
  --ammo on|off      Infinite ammo for every player
  --start-points N   Points every player starts with (0 = normal)
  --start-perks on|off  Every player starts with all perks
  --server-dir DIR   Run the server from this folder (\"auto\" = default)
  --game-dir DIR     Black Ops III folder (\"auto\" = find through Steam)
  --mend             (start --wait N) If a script ends the map, start again without it
  --follow           (log) Go on with what the server writes from now on
  --yes              (public) Do not ask before going public
  --no-firewall      (public) Leave the Windows Firewall alone
  --no-download      Do not download boiii.exe if it is missing
  --repair           (setup) Compare every game file with its source and replace
                     damaged ones, for example after a power cut
  --now              (stop) Stop at once, without countdown or save
";

struct Args {
    command: String,
    positional: Vec<String>,
    wait: Option<u64>,
    mend: bool,
    follow: bool,
    background: bool,
    unseen: bool,
    steam_user: Option<String>,
    no_download: bool,
    repair: bool,
    install_client: bool,
    now: bool,
    /// `--port` was given: use it even when a VPN forwards another port.
    port_given: bool,
    yes: bool,
    no_firewall: bool,
    /// `--map`, applied once all options are read (see [`Settings::choose_map`]).
    map: Option<String>,
    rotation_given: bool,
}

/// A whole number from `min` to `max` for an option.
fn number(name: &str, v: &str, min: u32, max: u32) -> Result<u32, String> {
    v.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| format!("{name} must be a number from {min} to {max}"))
}

/// `it`: the words after the name of the program.
fn parse(mut it: impl Iterator<Item = String>, settings: &mut Settings) -> Result<Args, String> {
    let command = it.next().unwrap_or_else(|| "help".into());
    let mut a = Args {
        command,
        positional: Vec::new(),
        wait: None,
        mend: false,
        follow: false,
        background: false,
        unseen: false,
        steam_user: None,
        no_download: false,
        repair: false,
        install_client: false,
        now: false,
        port_given: false,
        yes: false,
        no_firewall: false,
        map: None,
        rotation_given: false,
    };
    while let Some(arg) = it.next() {
        // A value that looks like another option means the real value went missing
        // (some shells drop an empty ""), so say so instead of swallowing the next option.
        let mut value = |name: &str| match it.next() {
            Some(v) if v.starts_with("--") => {
                Err(format!("{name} needs a value, but the next word is the option {v}"))
            }
            Some(v) => Ok(v),
            None => Err(format!("{name} needs a value")),
        };
        match arg.as_str() {
            "--port" => {
                a.port_given = true;
                settings.port = value("--port")?
                    .parse()
                    .ok()
                    .filter(|p| *p >= 1024)
                    .ok_or("--port must be a number from 1024 to 65535")?
            }
            "--map" => a.map = Some(value("--map")?),
            "--name" => settings.server_name = value("--name")?,
            "--password" => settings.password = value("--password")?,
            "--players" => {
                settings.max_players = value("--players")?
                    .parse()
                    .ok()
                    .filter(|p| (1..=8).contains(p))
                    .ok_or("--players must be 1 to 8")?
            }
            "--mod" => {
                let v = value("--mod")?;
                settings.mod_id = if v.eq_ignore_ascii_case("none") { String::new() } else { v };
            }
            "--rotation" => {
                a.rotation_given = true;
                let v = value("--rotation")?;
                settings.rotation = if v.eq_ignore_ascii_case("none") {
                    Vec::new()
                } else {
                    v.split(',').map(|m| m.trim().to_string()).collect()
                };
            }
            "--autosave" => settings.autosave = on_off("--autosave", &value("--autosave")?)?,
            "--continue" => {
                let v = value("--continue")?;
                if !bsm_core::saves::valid_slot(&v) {
                    return Err("--continue takes 1, 2, 3, auto or before".into());
                }
                settings.continue_save = v;
            }
            "--forwarded" => settings.port_forwarded = on_off("--forwarded", &value("--forwarded")?)?,
            "--listed" => settings.listed = on_off("--listed", &value("--listed")?)?,
            "--scoreboard" => settings.scoreboard = on_off("--scoreboard", &value("--scoreboard")?)?,
            "--menu" => settings.menu = on_off("--menu", &value("--menu")?)?,
            "--menu-players" => {
                let v = value("--menu-players")?;
                settings.menu_players = if v.eq_ignore_ascii_case("all") || v.eq_ignore_ascii_case("everyone")
                {
                    String::new()
                } else {
                    v
                };
            }
            "--god" => settings.god_all = on_off("--god", &value("--god")?)?,
            "--ammo" => settings.ammo_all = on_off("--ammo", &value("--ammo")?)?,
            "--start-perks" => settings.start_perks = on_off("--start-perks", &value("--start-perks")?)?,
            "--start-points" => {
                settings.start_points =
                    value("--start-points")?.parse().map_err(|_| "--start-points needs a number")?
            }
            "--autosave-every" => {
                settings.autosave_every = number(
                    "--autosave-every",
                    &value("--autosave-every")?,
                    1,
                    bsm_core::settings::MAX_AUTOSAVE_EVERY,
                )?
            }
            "--save-announce" => {
                settings.save_announce = on_off("--save-announce", &value("--save-announce")?)?
            }
            "--save-who" => {
                settings.save_menu_players_only = match value("--save-who")?.to_lowercase().as_str() {
                    "all" => false,
                    "menu" => true,
                    _ => return Err("--save-who takes all or menu".into()),
                }
            }
            "--chat-saves" => settings.chat_saves = on_off("--chat-saves", &value("--chat-saves")?)?,
            "--fog-off" => settings.fog_off = on_off("--fog-off", &value("--fog-off")?)?,
            "--black-white" => {
                let on = on_off("--black-white", &value("--black-white")?)?;
                settings.map_look = if on { "bw".into() } else { String::new() };
            }
            "--map-look" => {
                let v = value("--map-look")?.to_lowercase();
                settings.map_look = if v == "none" {
                    String::new()
                } else if bsm_core::visuals::look(&v).is_some() {
                    v
                } else {
                    let names: Vec<&str> = bsm_core::visuals::LOOKS.iter().map(|l| l.name).collect();
                    return Err(format!("--map-look takes one of: {}, none", names.join(", ")));
                };
            }
            "--dof-off" => settings.dof_off = on_off("--dof-off", &value("--dof-off")?)?,
            "--hud-zombies" => settings.hud_zombies = on_off("--hud-zombies", &value("--hud-zombies")?)?,
            "--hud-health" => settings.hud_health = on_off("--hud-health", &value("--hud-health")?)?,
            "--hud-timers" => settings.hud_timers = on_off("--hud-timers", &value("--hud-timers")?)?,
            "--hud-round" => settings.hud_round = on_off("--hud-round", &value("--hud-round")?)?,
            "--feed-joins" => settings.feed_joins = on_off("--feed-joins", &value("--feed-joins")?)?,
            "--feed-downs" => settings.feed_downs = on_off("--feed-downs", &value("--feed-downs")?)?,
            "--feed-powerups" => {
                settings.feed_powerups = on_off("--feed-powerups", &value("--feed-powerups")?)?
            }
            "--hud-style" => {
                let v = value("--hud-style")?.to_lowercase();
                if !bsm_core::hud_style::valid_style(&v) {
                    let names: Vec<&str> = bsm_core::hud_style::STYLES.iter().map(|s| s.name).collect();
                    return Err(format!("--hud-style takes one of: {}", names.join(", ")));
                }
                settings.hud_style = v;
            }
            "--hud-position" => {
                let v = value("--hud-position")?.to_lowercase();
                if !bsm_core::hud_style::valid_position(&v) {
                    return Err("--hud-position takes left or right".into());
                }
                settings.hud_position = v;
            }
            "--hud-size" => {
                let v = value("--hud-size")?.to_lowercase();
                if !bsm_core::hud_style::valid_size(&v) {
                    return Err("--hud-size takes small, normal or large".into());
                }
                settings.hud_size = v;
            }
            "--hud-title" => {
                let v = value("--hud-title")?;
                settings.hud_title = if v.eq_ignore_ascii_case("none") { String::new() } else { v };
            }
            "--welcome" => {
                let v = value("--welcome")?;
                if v.trim().is_empty() || v.eq_ignore_ascii_case("none") {
                    settings.welcome_on = false;
                } else {
                    settings.welcome_text = v;
                    settings.welcome_on = true;
                }
            }
            "--messages" => {
                let v = value("--messages")?;
                if v.trim().is_empty() || v.eq_ignore_ascii_case("none") {
                    settings.messages_on = false;
                } else {
                    settings.messages = v.split('|').map(|m| m.trim().to_string()).collect();
                    settings.messages_on = true;
                }
            }
            "--messages-every" => {
                settings.messages_minutes = number(
                    "--messages-every",
                    &value("--messages-every")?,
                    1,
                    bsm_core::settings::MAX_MESSAGE_MINUTES,
                )?
            }
            "--live" => settings.live = on_off("--live", &value("--live")?)?,
            "--countdown" => {
                settings.stop_countdown =
                    number("--countdown", &value("--countdown")?, 0, bsm_core::settings::MAX_STOP_COUNTDOWN)?
            }
            "--save-on-stop" => settings.save_on_stop = on_off("--save-on-stop", &value("--save-on-stop")?)?,
            "--server-dir" => {
                let v = value("--server-dir")?;
                settings.server_dir = (v != "auto").then(|| PathBuf::from(v));
            }
            "--game-dir" => {
                let v = value("--game-dir")?;
                settings.game_dir = (v != "auto").then(|| PathBuf::from(v));
            }
            "--wait" => a.wait = Some(value("--wait")?.parse().map_err(|_| "--wait needs seconds")?),
            "--mend" => a.mend = true,
            "--follow" => a.follow = true,
            "--background" => a.background = true,
            background::UNSEEN => a.unseen = true,
            "--steam-user" => a.steam_user = Some(value("--steam-user")?),
            "--no-download" => a.no_download = true,
            "--repair" => a.repair = true,
            "--now" => a.now = true,
            "--install-client" => a.install_client = true,
            "--yes" => a.yes = true,
            "--no-firewall" => a.no_firewall = true,
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other => a.positional.push(other.to_string()),
        }
    }
    if let Some(map) = &a.map {
        if a.rotation_given {
            // Both given: --rotation says what is played; --map only matters without one.
            settings.map = map.clone();
        } else if settings.choose_map(map) {
            println!("Note: the saved map rotation was switched off, so {map} is played. Use --rotation to set one again.");
        }
    }
    Ok(a)
}

fn on_off(name: &str, v: &str) -> Result<bool, String> {
    match v.to_lowercase().as_str() {
        "on" | "1" | "true" | "yes" => Ok(true),
        "off" | "0" | "false" | "no" => Ok(false),
        _ => Err(format!("{name} needs on or off")),
    }
}

fn log(line: &str) {
    println!("{line}");
}

fn print_status(env: &Env) -> State {
    if let Some(version) = update::known(&env.data_dir) {
        println!("Note: version {version} of this program is out: {}", update::page());
    }
    println!("Data folder:   {}", env.data_dir.display());
    println!("Server folder: {}", env.server_dir.display());
    println!("{}", server::format_checks(&server::checks(env)));
    let st = server::status(env);
    for out in left_out::describe(&left_out::list(&env.data_dir, &env.settings)) {
        println!("{out}");
    }
    println!("{}", st.summary());
    if let Some(why) = st.trouble(Duration::ZERO) {
        println!("{why}");
    }
    if st.state == State::Running {
        for newer in newer::now(env) {
            println!("Note: {}", newer.explain());
        }
    }
    if st.state != State::Stopped && st.managed {
        if let Some(mended) = server::load_run(env).and_then(|run| run.mended) {
            println!("{}", mended.explain());
        }
        println!("{}", background::who(&env.data_dir));
    }
    if let Some(report) = st.stopped_by.as_ref().and_then(|culprit| culprit.report.as_ref()) {
        println!("BOIII's report about it: {}", report.display());
    }
    if let Some(open) = public::current(env).filter(|_| st.state != State::Stopped) {
        match open.friend_code() {
            Some(code) if !bsm_core::direct::is_known(&env.data_dir) => {
                println!("Friend code {code}: BOIII's master server does not know it yet, so friends cannot use it")
            }
            Some(code) if open.discover && env.settings.listed => {
                println!("Public discovery requested. Backup friend code: {code}")
            }
            Some(code) => println!("Unlisted. Friend code: {code}"),
            None => println!("Open to the internet at {}", open.address),
        }
        if let Some(old) = sent_invite::outdated(env, Some(&open)) {
            println!("Note: the last invite had {old}. Send friends the new one: bsm join");
        }
    }
    if let Some(l) = &st.log {
        // BOIII prints little when headless; only point at the file if it has content.
        if st.state != State::Stopped && std::fs::metadata(l).map(|m| m.len() > 0).unwrap_or(false) {
            println!("Output: {}", l.display());
        }
    }
    if st.state != State::Stopped {
        if let Some(l) = bsm_core::live::status(&env.server_dir).filter(|l| l.fresh()) {
            println!("In-game script: map {}, round {}, {} player(s)", l.map, l.round, l.players);
        }
    }
    println!("BOIII in server folder: {}", server::server_boiii_text(env));
    st.state
}

/// Sends `command` to the in-game script and reports the outcome; the exit code.
fn send_live(env: &Env, command: bsm_core::live::Command) -> Result<i32, Error> {
    use bsm_core::live;
    if !env.settings.live {
        println!("Live actions are off. Turn them on with: bsm start --live on (then restart the server).");
        return Ok(3);
    }
    if !live::script_running(&env.server_dir) {
        println!("The in-game script is not running. Start the server first (bsm start --live on).");
        return Ok(3);
    }
    match live::send_and_wait(&env.server_dir, command)? {
        Some(true) => {
            println!("Delivered.");
            Ok(0)
        }
        Some(false) => {
            println!("The game reported a problem.");
            Ok(3)
        }
        None => {
            println!("Not delivered: is the server running with Live actions on?");
            Ok(3)
        }
    }
}

/// "The server files are missing" with the ways to get them; other errors stay errors.
fn missing_files(e: Error) -> Result<i32, Error> {
    let Error::NeedServerFiles(why) = e else { return Err(e) };
    eprintln!("{why}");
    eprintln!("\nEither install it in Steam (steam://install/545990), or run:\n  bsm fetch-server --steam-user YOUR_STEAM_LOGIN");
    Ok(2)
}

/// Exit codes: 0 open to the internet, 2 cancelled or files missing, 3 running but not reachable.
fn go_public(env: &Env, yes: bool, change_firewall: bool) -> Result<i32, Error> {
    if env.settings.use_gateway {
        return Err(Error::other("Use Go public in the desktop app and keep BSM open for the gateway."));
    }
    if let Err(e) = server::server_files_at_hand(env) {
        return missing_files(e);
    }
    let plan = public::plan(env, change_firewall, &log);
    if let Some(question) = plan.question() {
        println!("\n{question}");
        if !yes {
            print!("Go public? [y/N] ");
            let _ = std::io::stdout().flush();
            let mut answer = String::new();
            let _ = std::io::stdin().lock().read_line(&mut answer);
            if !matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
                println!("Nothing was changed.");
                return Ok(2);
            }
        }
    }
    let report = match public::go(env, &plan, &log) {
        Ok(report) => report,
        Err(e) => return missing_files(e),
    };
    println!("\n{}\n{}", report.title(), netcheck::format_findings(&report.findings).replace("\r\n", "\n"));
    let Some(address) = &report.address else { return Ok(3) };
    println!("\nInvite:  {}", net::connect_to(address, &env.settings.password));
    println!("\nbsm stop ends it. After a crash or a router restart somebody has to look after it: leave the window app open, or run bsm watch --background.");
    Ok(0)
}

/// Looks after the server until it is stopped on purpose.
const NOTHING_TO_WATCH: &str = "The server is not running. Start it first: bsm start, or bsm public.";

fn watch(data: &Path) -> Result<i32, Error> {
    let mut settings = settings::Follower::default();
    let mut load = || settings.look(data).map(|now| Env::new(now, data.to_path_buf(), Vec::new()));
    let mut care = Caretaker::that_stays_up();
    if server::load_run(&load()?).is_none() {
        return Err(Error::other(NOTHING_TO_WATCH));
    }
    if !care.in_charge(data) && background::relieve(data) {
        println!("Taking over from the background...");
        let deadline = Instant::now() + background::HAND_OVER;
        while !care.in_charge(data) && background::is_on(data) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    if !care.in_charge(data) {
        println!("Another window of this program looks after the server already.");
        return Ok(0);
    }
    println!("Looking after the server. Ctrl+C ends this; the server keeps running.");
    let mut last = None;
    let mut game_log = scores::Follower::default();
    let mut stopped = background::StoppedForGood::default();
    caretaker::keep_looking(log, || {
        tell_of_damage(&log);
        let Ok(env) = load() else { return true };
        let status = server::status(&env);
        if last != Some(status.state) {
            log(&status.summary());
            last = Some(status.state);
        }
        care.look(&env, &status, public::current(&env).as_ref(), false, &log);
        if env.settings.scoreboard {
            let _ = game_log.import(&env.server_dir, &env.data_dir);
        }
        !stopped.look(&env)
    });
    println!("The server was stopped.");
    Ok(0)
}

/// The same after the window was closed: without a console, and until a window
/// opens again. What it does is written down for that one.
fn watch_unseen(data: &Path) -> Result<i32, Error> {
    let Some(duty) = background::on_duty(data) else { return Ok(1) };
    let note = |line: &str| background::note(data, line);
    let mut care = Caretaker::that_goes_on();
    let (mut last, mut stopped) = (None, background::StoppedForGood::default());
    let mut game_log = scores::Follower::default();
    let mut settings = settings::Follower::default();
    let mut waits = false;
    caretaker::keep_looking(note, || {
        if duty.is_touched() {
            return false;
        }
        tell_of_damage(&note);
        let env = match settings.look(data) {
            Ok(now) => Env::new(now, data.to_path_buf(), Vec::new()),
            Err(e) => {
                if !std::mem::replace(&mut waits, true) {
                    note(&format!("Waiting for the settings: {e}"));
                }
                return true;
            }
        };
        let status = server::status(&env);
        if last.replace(status.state).is_some_and(|last| last != status.state) {
            note(&status.summary());
        }
        care.look(&env, &status, public::current(&env).as_ref(), false, &note);
        if env.settings.scoreboard && care.in_charge(data) {
            let _ = game_log.import(&env.server_dir, &env.data_dir);
        }
        !stopped.look(&env)
    });
    Ok(0)
}

/// The last `most` lines the server wrote, and what it writes from now on.
/// An error: nobody reads this any more, as in `bsm log | more`.
fn server_output(logs: &Path, most: usize, follow: bool) -> std::io::Result<()> {
    let mut out = std::io::stdout();
    let mut follower = server_log::Follower::default();
    let lines = follower.look(logs);
    if lines.is_empty() {
        writeln!(out, "The server has not written anything yet.")?;
    }
    for line in &lines[lines.len().saturating_sub(most)..] {
        writeln!(out, "{}", line.text)?;
    }
    if !follow {
        return Ok(());
    }
    loop {
        std::thread::sleep(Duration::from_millis(250));
        for line in follower.look(logs) {
            writeln!(out, "{}", line.text)?;
        }
    }
}

/// `open`: the way in from the internet, while the server runs.
fn message_for_friends(env: &Env, port: u16, open: Option<&Opening>) -> String {
    let s = &env.settings;
    let open = open.map(|open| open.address.clone());
    let own = net::preferred(&net::addresses()).map(|a| format!("{}:{port}", a.ip));
    let address = s.tunnel_address().map(str::to_string).or(open).or(own);
    let address = address.unwrap_or_else(|| format!("127.0.0.1:{port}"));
    let content = env.content();
    let title = content.maps.iter().find(|m| m.name == s.map).map_or(s.map.clone(), |m| m.title.clone());
    net::message_for_friends(&s.server_name, &title, &address, &s.password, &content.needed_by_players(s))
}

fn names_of(choices: &[rules::Choice]) -> String {
    choices.iter().skip(1).map(|(id, ..)| *id).collect::<Vec<_>>().join(", ")
}

/// Files that turned out to be damaged since the last time.
fn tell_of_damage(log: &dyn Fn(&str)) {
    fsutil::damage_news().iter().for_each(|news| log(news));
}

fn run() -> Result<i32, Error> {
    let data = paths::data_dir();
    let read = Settings::read(&data);
    let mut settings = read.as_ref().map(|(settings, _)| settings.clone()).unwrap_or_default();
    let args = parse(std::env::args().skip(1), &mut settings).map_err(Error::other)?;
    let command = args.command.as_str();
    // The part in the background waits for them itself.
    let needs_settings =
        !args.unseen && !matches!(command, "help" | "--help" | "-h" | "/?" | "version" | "--version" | "log");
    let (before, damage) = match read {
        Ok(read) => read,
        Err(e) if needs_settings => {
            return Err(Error::Other(format!("Your settings could not be read, so nothing was done. {e}")))
        }
        Err(_) => Default::default(),
    };
    let damage_found = damage.is_some();
    if let Some(damage) = damage.filter(|_| needs_settings) {
        eprintln!("Note: {}", damage.explain());
        if command == "public" {
            // A lost password would let everybody in.
            return Err(Error::other(
                "The server was not opened to the internet. Look at the settings first. \"bsm setup\" with the \
                 options that are missing, such as --password, saves them again.",
            ));
        }
        fsutil::damage_news(); // told already
    }
    let damaged = damage_found && command != "setup";
    // Another program may have saved something since they were read.
    let save = |settings: &mut Settings| -> Result<(), Error> {
        if damaged {
            // The file would look whole again, with an empty password in it.
            return Err(Error::other(
                "Nothing was saved or started, because some of your settings are lost. Look through them in the \
                 window app, or use \"bsm setup\" with the options that are missing, such as --password.",
            ));
        }
        *settings = settings.save_changes(&before, &data)?.sanitized();
        Ok(())
    };
    settings.sanitize();
    if matches!(args.command.as_str(), "setup" | "start" | "resume") && !args.port_given {
        bsm_core::vpn::apply_forwarded_port(&mut settings, &log);
    }

    match args.command.as_str() {
        "help" | "--help" | "-h" | "/?" => {
            print!("{HELP}");
            Ok(0)
        }
        "version" | "--version" => {
            println!("{} {}", bsm_core::APP_TITLE, bsm_core::VERSION);
            Ok(0)
        }
        "check-public" => {
            let env = Env::discover(settings);
            let status = server::status(&env);
            if status.state != State::Running {
                return Err(Error::other("No running BOIII map to check."));
            }
            let open = public::current(&env)
                .filter(|o| o.port == status.port)
                .ok_or_else(|| Error::other("No current public session for this game port."))?;
            if !env.settings.listed || env.settings.tunnel_address().is_some() {
                return Err(Error::other("Internet listing is disabled for this session."));
            }
            let state = if open.discover {
                netcheck::mobile_listing(&env.data_dir, &status.info)
            } else if let Ok(address) = open.address.parse::<std::net::SocketAddrV4>() {
                let protocol = status.info.get("protocol").and_then(|s| s.parse().ok()).unwrap_or(8);
                netcheck::listing(address, protocol)
            } else {
                return Err(Error::other("This session only has a friend code."));
            };
            use netcheck::Listing;
            println!(
                "{}",
                match state {
                    Listing::Listed => "BOIII returned a matching listing.",
                    Listing::Missing => "BOIII did not return this endpoint.",
                    Listing::Unavailable => "The BOIII listing check was unavailable.",
                    Listing::Unverified => "No verified match for this server at the shared address.",
                    Listing::NoReply =>
                        "BOIII returned a candidate at the shared address. The host received no query reply.",
                }
            );
            println!("This host-side check cannot verify an external join.");
            Ok(if state == Listing::Listed { 0 } else { 3 })
        }
        "status" | "detect" => {
            let env = Env::discover(settings);
            print_status(&env);
            Ok(0)
        }
        "maps" => {
            let env = Env::discover(settings);
            let found = env.content();
            for m in &found.maps {
                println!("{}{}", m.label(), if m.name == env.settings.map { "   <- selected" } else { "" });
            }
            if found.maps.is_empty() {
                println!("No Zombies maps found. Is Black Ops III with Zombies installed?");
            }
            Ok(0)
        }
        "mods" => {
            let env = Env::discover(settings);
            let found = env.content();
            for m in &found.mods {
                println!(
                    "{:<11} {}{}",
                    m.id,
                    m.title,
                    if m.id == env.settings.mod_id { "   <- selected" } else { "" }
                );
            }
            if found.mods.is_empty() {
                println!("No workshop mods found. Subscribe to a mod in the Steam Workshop and let Steam download it.");
            }
            Ok(0)
        }
        "rules" => {
            for change in &args.positional {
                let (name, value) = change
                    .split_once('=')
                    .ok_or_else(|| Error::other("Write it like this: bsm rules counter=on start_round=10"))?;
                settings.rules.set(name.trim(), value)?;
            }
            if !args.positional.is_empty() {
                save(&mut settings)?;
            }
            for ((name, value), (_, help)) in settings.rules.values().iter().zip(rules::HELP) {
                let value = if value.is_empty() { "-" } else { value };
                println!("{:<15} {value:<10} {help}", name);
            }
            println!("\nweapon_set:   normal, {}", names_of(&rules::WEAPON_SETS));
            println!("box_contents: normal, {}", names_of(&rules::BOX_CONTENTS));
            if !args.positional.is_empty() {
                println!("\nSaved. A running server follows after a restart.");
            }
            Ok(0)
        }
        "scripts" => {
            let rest = args.positional.get(1..).unwrap_or_default().join(" ");
            match (args.positional.first().map(String::as_str), rest.as_str()) {
                (None, _) => {}
                (Some("again"), "") => {
                    left_out::use_all_again(&data)?;
                    println!("Everything is used again. A running server follows after a restart.\n");
                }
                (Some(_), "") => return Err(Error::other("Say which one: bsm scripts add FILE")),
                (Some("add"), file) => {
                    let name = script_mods::import(&data, Path::new(file))?;
                    println!("Taken in and switched on: {name}\n");
                    settings.script_mods.push(name);
                }
                (Some(what @ ("on" | "off" | "remove")), name) => {
                    let known = script_mods::list(&data);
                    let found = known.iter().find(|m| m.name.eq_ignore_ascii_case(name));
                    let found =
                        found.ok_or_else(|| Error::Other(format!("No script mod is called {name}.")))?;
                    settings.script_mods.retain(|n| *n != found.name);
                    match what {
                        "on" => {
                            left_out::forget_mods(&data, |name| name == found.name)?;
                            settings.script_mods.push(found.name.clone());
                        }
                        "remove" => script_mods::remove(&data, &found.name)?,
                        _ => {}
                    }
                }
                (Some(other), _) => return Err(Error::Other(format!("unknown: bsm scripts {other}"))),
            }
            if !args.positional.is_empty() {
                settings.sanitize();
                save(&mut settings)?;
            }
            let mods = script_mods::list(&data);
            for m in &mods {
                let on = if settings.script_mods.contains(&m.name) { "on" } else { "off" };
                println!("{on:<4} {}   ({} file(s))", m.name, m.files.len());
            }
            let server_dir = Env::discover(settings.clone()).server_dir;
            for m in mods.iter().filter(|m| settings.script_mods.contains(&m.name)) {
                for file in script_mods::missing(m, &mods, &settings, &server_dir) {
                    println!("Note: {}: {file}", m.name);
                }
            }
            if mods.is_empty() {
                println!("No script mods yet. Add one with: bsm scripts add FILE.gsc");
            }
            for out in left_out::describe(&left_out::list(&data, &settings)) {
                println!("Note: {out} Use it again: bsm scripts again");
            }
            for conflict in script_mods::conflicts(&mods, &settings) {
                println!("Note: {conflict}");
            }
            for file in script_mods::placed_by_hand(&server_dir) {
                println!("Note: {file} was put into the server folder by hand and always runs.");
            }
            Ok(0)
        }
        "setup" => {
            server::validate_settings(&settings)?;
            save(&mut settings)?;
            let env = Env::discover(settings);
            match server::run_setup(
                &env,
                SetupOptions { download_client: !args.no_download, repair: args.repair },
                &log,
            ) {
                Ok(()) => Ok(0),
                Err(e) => missing_files(e),
            }
        }
        "public" => {
            server::validate_settings(&settings)?;
            save(&mut settings)?;
            go_public(&Env::discover(settings), args.yes, !args.no_firewall)
        }
        "start" | "resume" => {
            if args.command == "resume" {
                use bsm_core::saves;
                let env = Env::discover(settings.clone());
                if server::status(&env).state != State::Stopped || public::current(&env).is_some() {
                    return Err(Error::other("Stop the server before resuming locally."));
                }
                if left_out::list(&data, &settings).iter().any(|o| o.part == left_out::Part::Menu) {
                    return Err(Error::other("The save script is disabled. Check the server setup."));
                }
                let maps = env.content();
                let slots = saves::list_all(&env.server_dir)?;
                let save = saves::latest(&slots, |map| maps.map(map).is_some())
                    .ok_or_else(|| Error::other("No playable saved game found."))?;
                if !saves::compatible(&settings, save) {
                    return Err(Error::other(
                        "The latest save conflicts with the selected rotation or save.",
                    ));
                }
                let backup = saves::backup_resume(&env.server_dir, save)?;
                println!(
                    "Resuming {} at round {} from slot {}. Backup: {}",
                    save.map,
                    save.round,
                    save.slot,
                    backup.display()
                );
                settings.map.clone_from(&save.map);
                settings.continue_save.clone_from(&save.slot);
            }
            server::validate_settings(&settings)?;
            save(&mut settings)?;
            let mut env = Env::discover(settings);
            if !env.has_server_files() {
                if let Err(e) = server::server_files_at_hand(&env) {
                    return missing_files(e);
                }
            }
            // Another one if that was taken.
            env.settings.port = public::start_at_home(&env, &log)?.port;
            if let Some(secs) = args.wait {
                let time = Duration::from_secs(secs);
                let st = if args.mend {
                    server::wait_and_mend(&env, time, &log)?
                } else {
                    server::wait_until_running(&env, time)
                };
                println!("{}", st.summary());
                if let Some(why) = st.trouble(time).or(st.closed(true)) {
                    println!("{why}");
                }
                let out = left_out::list(&env.data_dir, &env.settings);
                let parts = st.stopped_by.as_ref().map(|culprit| culprit.way_out(&out, &env.settings));
                if let Some(parts) = parts.filter(|parts| !parts.is_empty() && !args.mend) {
                    let without = left_out::names(&parts);
                    println!("Start without {without}: bsm start --wait {secs} --mend");
                }
                return Ok(if st.state == State::Running { 0 } else { 3 });
            }
            Ok(0)
        }
        "watch" if args.unseen => watch_unseen(&data),
        "watch" if args.background => {
            if server::load_run(&Env::new(settings, data.clone(), Vec::new())).is_none() {
                return Err(Error::other(NOTHING_TO_WATCH));
            }
            background::start(&paths::exe_dir(), &data)?;
            println!("The server is looked after in the background until it is stopped. The window app takes over when you open it.");
            Ok(0)
        }
        "watch" => watch(&data),
        "log" => {
            let most = match args.positional.first() {
                Some(n) => n.parse().map_err(|_| Error::other("usage: bsm log [LINES] [--follow]"))?,
                None => 40,
            };
            let _ = server_output(&Env::new(settings, data, Vec::new()).logs_dir(), most, args.follow);
            Ok(0)
        }
        "stop" => {
            let env = Env::discover(settings);
            if args.now {
                public::stop(&env, &log)?;
            } else {
                public::stop_for_players(&env, &log)?;
            }
            Ok(0)
        }
        "players" => {
            let env = Env::discover(settings);
            let players = server::console(&env)?.players()?;
            for p in &players {
                let ping = p.ping.map_or("connecting".into(), |ping| format!("{ping} ms"));
                println!("{:>3}  {:<20} {}", p.slot, p.name, if p.is_bot() { "bot".into() } else { ping });
            }
            if players.is_empty() {
                println!("Nobody is in the game.");
            }
            for b in rcon::banned(&data) {
                println!("Banned: {}   ({})", b.name, b.id);
            }
            Ok(0)
        }
        "kick" | "ban" => {
            let slot = args.positional.first().and_then(|n| n.parse::<u8>().ok());
            let slot = slot.ok_or_else(|| Error::other(format!("usage: bsm {} NUMBER", args.command)))?;
            let console = server::console(&Env::discover(settings))?;
            let player = console.players()?.into_iter().find(|p| p.slot == slot);
            let player = player.ok_or_else(|| Error::other(format!("There is no player number {slot}.")))?;
            if args.command == "ban" {
                rcon::ban(&data, &player)?;
            }
            console.kick(&player)?;
            println!("{} was removed from the game.", player.name);
            Ok(0)
        }
        "unban" => {
            let name = args.positional.join(" ");
            let found =
                rcon::banned(&data).into_iter().find(|b| b.name.eq_ignore_ascii_case(&name) || b.id == name);
            let found = found.ok_or_else(|| Error::other(format!("\"{name}\" is not banned.")))?;
            rcon::unban(&data, &found.id)?;
            println!("{} may join again.", found.name);
            Ok(0)
        }
        "say" => {
            let text = args.positional.join(" ");
            if text.trim().is_empty() {
                return Err(Error::other("usage: bsm say TEXT"));
            }
            let env = Env::discover(settings);
            // In the middle of the screen while live actions run, else in the chat.
            if env.settings.live && bsm_core::live::script_running(&env.server_dir) {
                return send_live(&env, bsm_core::live::Command::Say(text));
            }
            server::console(&env)?.say(&text)?;
            println!("Sent.");
            Ok(0)
        }
        "save" => {
            let slot = match args.positional.as_slice() {
                [s] if matches!(s.as_str(), "1" | "2" | "3") => s.clone(),
                _ => return Err(Error::other("usage: bsm save SLOT   (SLOT is 1, 2 or 3)")),
            };
            let env = Env::discover(settings);
            send_live(&env, bsm_core::live::Command::Save(slot))
        }
        "favorite" => {
            let env = Env::discover(settings);
            let (added, endpoint) = bsm_core::game::add_favorite(&env)?;
            println!(
                "{endpoint} {} the game's Favorites.",
                if added { "was added to" } else { "is already in" }
            );
            Ok(0)
        }
        "next" => {
            let env = Env::discover(settings);
            if !server::next_map(&env, &log)? {
                println!("There is no rotation that this tool switches (none set, or official maps only: the game changes those itself).");
            }
            Ok(0)
        }
        "update" => {
            match update::look(&data)? {
                Some(version) => println!("Version {version} is out. {}\n{}", update::HOW, update::page()),
                None => println!("Version {} is the newest.", bsm_core::VERSION),
            }
            Ok(0)
        }
        "report" => {
            println!("{}", bsm_core::report::text(&Env::discover(settings), &[]));
            Ok(0)
        }
        "saves" => {
            let env = Env::discover(settings);
            let saves = bsm_core::saves::list(&env.server_dir);
            if saves.is_empty() {
                println!(
                    "No saved games. Save from the mod menu in the game (Save / Load), or use --autosave on."
                );
            }
            for s in &saves {
                println!(
                    "slot {:<5} round {:<3} {:<22} {}{}",
                    s.slot,
                    s.round,
                    s.map,
                    bsm_core::saves::age_text(s.when),
                    if s.power { "   power on" } else { "" }
                );
                for p in &s.players {
                    println!(
                        "      {:<20} {} points, {} weapons, {} perks",
                        p.name,
                        p.points,
                        p.weapons.len(),
                        p.perks
                    );
                }
            }
            Ok(0)
        }
        "scores" => {
            let env = Env::discover(settings);
            let added = bsm_core::scores::import(&env.server_dir, &env.data_dir)?;
            if added > 0 {
                println!("{added} new game(s) added.");
            }
            let games = bsm_core::scores::best(bsm_core::scores::load(&env.data_dir));
            if games.is_empty() {
                println!("No finished games yet.");
            }
            for (i, g) in games.iter().take(20).enumerate() {
                println!(
                    "#{:<2} round {:<3} {:<22} {}",
                    i + 1,
                    g.round,
                    g.map,
                    bsm_core::scores::date_text(g.when)
                );
                for p in &g.players {
                    println!(
                        "      {:<20} {} kills, {} points, {} downs",
                        p.name, p.kills, p.points, p.downs
                    );
                }
            }
            Ok(0)
        }
        "play" => {
            let env = Env::discover(settings);
            let launched = match bsm_core::game::launch(&env, args.install_client, &log) {
                Err(Error::NeedClient(m)) => {
                    eprintln!(
                        "{}\n\nTo let this tool copy it there, run:  bsm play --install-client",
                        m.replace("\r\n", "\n")
                    );
                    return Ok(2);
                }
                other => other?,
            };
            let running = server::status(&env).state != State::Stopped;
            println!("{}", bsm_core::game::how_to_join(&launched, running).replace("\r\n", "\n"));
            Ok(0)
        }
        "join" => {
            let env = Env::discover(settings);
            let status = server::status(&env);
            let port = status.port;
            // A friend code is of use once BOIII's master server knows it.
            let works =
                |o: &public::Opening| o.friend_code().is_none() || bsm_core::direct::is_known(&env.data_dir);
            let open = public::current(&env).filter(|o| status.state != State::Stopped && works(o));
            if let Some(open) = &open {
                let title = if open.friend_code().is_some() { "FRIEND CODE" } else { "SERVER ADDRESS" };
                println!("{title}\n\n  {}\n", net::connect_to(&open.address, &env.settings.password));
                sent_invite::note(&env.data_dir, &open.address);
            }
            println!(
                "{}",
                net::join_help(port, &env.settings.password, &net::addresses()).replace("\r\n", "\n")
            );
            println!(
                "TO SEND TO FRIENDS\n\n{}",
                message_for_friends(&env, port, open.as_ref()).replace("\r\n", "\n")
            );
            let running = status.state != State::Stopped;
            let reach = Reach::of(&env.settings, running, open.as_ref().map(|open| open.address.as_str()));
            if !matches!(reach, Reach::Internet | Reach::Friends | Reach::Tunnel) {
                let addresses = net::addresses();
                if let Some(limit) = net::preferred(&addresses).and_then(|a| net::limit_of_invite(a.kind)) {
                    println!("Note: {} (bsm public)\n", limit);
                }
            }
            let needed = env.content().needed_by_players(&env.settings);
            println!("{}", joining::text(&joining::obstacles(&env.settings, port, reach, &needed)));
            Ok(0)
        }
        "fetch-server" => {
            if let Some(u) = args.steam_user {
                settings.steam_user = u;
            }
            save(&mut settings)?;
            let env = Env::discover(settings);
            if env.settings.server_dir.is_some() {
                return Err(Error::other(
                    "fetch-server installs into the default server folder. Run with --server-dir auto.",
                ));
            }
            let exe = steamcmd::ensure(&env.data_dir, &log)?;
            let root = env.data_dir.join("server");
            println!("\n{}\n", steamcmd::LOGIN_HELP.replace("\r\n", "\n"));
            loop {
                if let Some(dir) = steamcmd::run_once(&exe, &root, &env.settings.steam_user, false)? {
                    println!("\nServer files downloaded to {}. Now run: bsm setup", dir.display());
                    return Ok(0);
                }
                println!("\nThe server files are not complete yet. {}", steamcmd::what_went_wrong(&root));
                print!("Try again? [Y/n] ");
                let _ = std::io::stdout().flush();
                let mut answer = String::new();
                if std::io::stdin().lock().read_line(&mut answer).is_err()
                    || answer.trim().eq_ignore_ascii_case("n")
                {
                    return Ok(2);
                }
            }
        }
        "debug-proc" => {
            let env = Env::discover(settings);
            println!("client exe: {}", env.client_exe().display());
            for pid in bsm_core::proc::pids_by_name("boiii.exe") {
                println!("pid {pid}: {:?}", bsm_core::proc::info(pid));
            }
            println!("running_from: {:?}", bsm_core::proc::running_from(&env.client_exe()));
            Ok(0)
        }
        "import-data" => {
            let zip =
                args.positional.first().ok_or_else(|| Error::other("usage: bsm import-data FILE.zip"))?;
            let n = server::import_boiii_data(
                std::path::Path::new(zip),
                &paths::boiii_data_dir(),
                &data.join("tmp"),
            )?;
            println!("{n} files unpacked into {}", paths::boiii_data_dir().display());
            Ok(0)
        }
        other => Err(Error::other(format!("unknown command \"{other}\". Run: bsm help"))),
    }
}

/// For somebody who double-clicked this program: without a word, its console
/// would only flash up.
fn show_the_way() {
    let window = paths::exe_dir().join("BoiiiServerMaker.exe");
    println!("This is the command-line tool of {}.\n", bsm_core::APP_TITLE);
    println!("For its commands, open PowerShell or a terminal in this folder and type:  .\\bsm help\n");
    match window.is_file() {
        true => println!("The app with a window is BoiiiServerMaker.exe. Press Enter to open it."),
        false => println!("Press Enter to close this."),
    }
    // Closing the console ends this program here.
    if std::io::stdin().read_line(&mut String::new()).is_ok_and(|n| n > 0) && window.is_file() {
        if let Err(e) = std::process::Command::new(&window).current_dir(paths::exe_dir()).spawn() {
            eprintln!("error: {e}");
        }
    }
}

/// In `bsm status | findstr /m Running` nobody reads on after the first match.
/// Then there is nothing left to do, and no mistake to write down.
fn end_when_nobody_reads() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |error| {
        let text = error.payload().downcast_ref::<String>();
        if text.is_some_and(|text| text.starts_with("failed printing to std")) {
            std::process::exit(1);
        }
        before(error);
    }));
}

fn main() {
    server::keep_output_if_asked();
    crash::write_down(paths::data_dir());
    end_when_nobody_reads();
    if std::env::args_os().len() == 1 && bsm_core::proc::has_own_console() {
        return show_the_way();
    }
    let result = run();
    tell_of_damage(&|news| eprintln!("Note: {news}"));
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {}", e.to_string().replace("\r\n", "\n"));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/COMPATIBILITY.md promises all options that the help lists.
    #[test]
    fn every_option_in_the_help_is_known() {
        let listed: Vec<&str> = HELP
            .split(|c: char| !(c.is_ascii_lowercase() || c == '-'))
            .filter(|word| word.len() > 2 && word.starts_with("--"))
            .collect();
        assert!(listed.contains(&"--port") && listed.contains(&"--steam-user"), "{listed:?}");
        let parse = |option: &str| {
            let words = ["start", option].map(String::from).into_iter();
            parse(words, &mut Settings::default()).map(drop)
        };
        for option in listed {
            if let Err(why) = parse(option) {
                assert_eq!(why, format!("{option} needs a value"));
            }
        }
        assert_eq!(parse("--dance"), Err("unknown option --dance".into()));
    }
}
