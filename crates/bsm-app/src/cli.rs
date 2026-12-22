//! `bsm.exe`: the same actions as the window app, for a terminal or scripts.

use bsm_core::server::{self, Env, SetupOptions, State};
use bsm_core::settings::Settings;
use bsm_core::{net, paths, steamcmd, Error};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::Duration;

const HELP: &str = "\
Boiii Server Maker - command line

  bsm status                 Show what was found on this PC and whether the server runs
  bsm setup [options]        Prepare the server (files, BOIII client, Zombies files, config)
  bsm start [options]        Start the server (add --wait 180 to wait until it answers)
  bsm play                   Start the game on this PC (on its own port) and show the
                             command that joins your server
  bsm favorite               Add this server to the Favorites list of the game on this PC
  bsm stop [--now]           Stop the server (with the countdown and save-before-stop
                             you set; --now stops at once)
  bsm say \"text\"             Show a message to every player (needs --live on)
  bsm save SLOT              Save the game now to slot 1, 2 or 3 (needs --live on)
  bsm maps                   List the maps this PC can host (official and workshop)
  bsm mods                   List the workshop mods found on this PC
  bsm next                   Rotation with workshop maps: restart on the next map
  bsm scores                 Show the best finished games
  bsm saves                  Show the saved games
  bsm join                   Show the connect commands for friends and network advice
  bsm fetch-server --steam-user NAME
                             Download the server files with steamcmd (you type the
                             password in steamcmd itself; this tool never sees it)
  bsm import-data FILE.zip   Unpack a BOIII data archive into %LOCALAPPDATA%\\boiii

Options (saved for next time):
  --port N           UDP port of the server (default 27017)
  --map NAME         Zombies map, e.g. zm_zod
  --name TEXT        Server name
  --password TEXT    Join password (--password \"\" for none)
  --players N        Maximum players, 1-8
  --mod ID           Workshop mod to load (see: bsm mods); \"none\" for no mod
  --rotation A,B,C   Maps played one after another (none = stay on --map)
  --scoreboard on|off  Record finished games (see: bsm scores)
  --autosave on|off  Save the game at the start of every round (slot auto)
  --autosave-every N  Autosave every N rounds, 1-50 (with --autosave on)
  --save-announce on|off  Tell everyone in the game when it is saved
  --save-who all|menu  Who may save and load from the game chat: all players, or
                     only the names of --menu-players
  --chat-saves on|off  Players type !save 1 / !load 1 in the game chat
  --continue SLOT    (start) Continue from saved game 1, 2, 3 or auto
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
                     countdown); needed by bsm say and bsm save
  --countdown N      Seconds of \"restarting in N\" before bsm stop, 0-120 (0 = none)
  --save-on-stop on|off  Save the game (slot auto) before bsm stop
  --menu on|off      In-game mod menu (hold AIM and press MELEE)
  --menu-players L   Names allowed to open the menu, comma separated; \"all\" = everyone
  --god on|off       God mode for every player
  --ammo on|off      Infinite ammo for every player
  --start-points N   Points every player starts with (0 = normal)
  --start-perks on|off  Every player starts with all perks
  --server-dir DIR   Run the server from this folder (\"auto\" = default)
  --game-dir DIR     Black Ops III folder (\"auto\" = find through Steam)
  --no-download      Do not download boiii.exe if it is missing
  --repair           (setup) Compare every game file with its source and replace
                     damaged ones, for example after a power cut
  --now              (stop) Stop at once, without countdown or save
";

struct Args {
    command: String,
    positional: Vec<String>,
    wait: Option<u64>,
    steam_user: Option<String>,
    no_download: bool,
    repair: bool,
    install_client: bool,
    now: bool,
    /// `--port` was given: use it even when a VPN forwards another port.
    port_given: bool,
}

/// A whole number from `min` to `max` for an option.
fn number(name: &str, v: &str, min: u32, max: u32) -> Result<u32, String> {
    v.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| format!("{name} must be a number from {min} to {max}"))
}

fn parse(settings: &mut Settings) -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let command = it.next().unwrap_or_else(|| "help".into());
    let mut a = Args {
        command,
        positional: Vec::new(),
        wait: None,
        steam_user: None,
        no_download: false,
        repair: false,
        install_client: false,
        now: false,
        port_given: false,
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
            "--map" => settings.map = value("--map")?,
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
                    return Err("--continue takes 1, 2, 3 or auto".into());
                }
                settings.continue_save = v;
            }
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
            "--steam-user" => a.steam_user = Some(value("--steam-user")?),
            "--no-download" => a.no_download = true,
            "--repair" => a.repair = true,
            "--now" => a.now = true,
            "--install-client" => a.install_client = true,
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            other => a.positional.push(other.to_string()),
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
    println!("Data folder:   {}", env.data_dir.display());
    println!("Server folder: {}", env.server_dir.display());
    println!("{}", server::format_checks(&server::checks(env)));
    let st = server::status(env);
    println!("{}", st.summary());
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

fn run() -> Result<i32, Error> {
    let data = paths::data_dir();
    let mut settings = Settings::load(&data);
    let args = parse(&mut settings).map_err(Error::other)?;
    settings.sanitize();
    if matches!(args.command.as_str(), "setup" | "start") && !args.port_given {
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
        "setup" => {
            server::validate_settings(&settings)?;
            settings.save(&data)?;
            let env = Env::discover(settings);
            match server::run_setup(
                &env,
                SetupOptions { download_client: !args.no_download, repair: args.repair },
                &log,
            ) {
                Ok(()) => Ok(0),
                Err(e @ Error::NeedServerFiles(_)) => {
                    eprintln!("{e}");
                    eprintln!("\nEither install it in Steam (steam://install/545990), or run:\n  bsm fetch-server --steam-user YOUR_STEAM_LOGIN");
                    Ok(2)
                }
                Err(e) => Err(e),
            }
        }
        "start" => {
            server::validate_settings(&settings)?;
            settings.save(&data)?;
            let env = Env::discover(settings);
            server::start(&env, &log)?;
            if let Some(secs) = args.wait {
                let st = server::wait_until_running(&env, Duration::from_secs(secs));
                println!("{}", st.summary());
                return Ok(if st.state == State::Running { 0 } else { 3 });
            }
            Ok(0)
        }
        "stop" => {
            let env = Env::discover(settings);
            if args.now {
                server::stop(&env, &log)?;
            } else {
                server::stop_for_players(&env, &log)?;
            }
            Ok(0)
        }
        "say" => {
            let text = args.positional.join(" ");
            if text.trim().is_empty() {
                return Err(Error::other("usage: bsm say \"text\""));
            }
            let env = Env::discover(settings);
            send_live(&env, bsm_core::live::Command::Say(text))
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
            let port = server::status(&env).port;
            println!(
                "{}",
                net::join_help(port, &env.settings.password, &net::addresses()).replace("\r\n", "\n")
            );
            Ok(0)
        }
        "fetch-server" => {
            if let Some(u) = args.steam_user {
                settings.steam_user = u;
            }
            settings.save(&data)?;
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
                print!("\nThe server files are not complete yet (sign-in timed out or was refused?). Try again? [Y/n] ");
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

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {}", e.to_string().replace("\r\n", "\n"));
            std::process::exit(1);
        }
    }
}
