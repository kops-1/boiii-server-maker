//! The generated server config and the scripts placed next to it.

use super::*;

/// Puts a value in quotes for a config line; refuses characters that would
/// end the line or start another command.
pub fn cfg_quote(value: &str, what: &str) -> Result<String> {
    if value.chars().any(|c| c.is_control() || c == '"' || c == '\\' || c == ';') {
        return Err(Error::Other(format!(
            "{what} must not contain quotes, backslashes, semicolons or line breaks."
        )));
    }
    Ok(format!("\"{value}\""))
}

/// Longest announcement or live message, in characters.
pub const MESSAGE_MAX: usize = 100;
/// Most rotating messages.
pub const MAX_MESSAGES: usize = 6;
/// Separates rotating messages in their config value.
pub const MESSAGE_SEPARATOR: char = '|';

/// Checks a message shown to players (welcome, rotating or live message) and
/// returns it trimmed. Plain ASCII only: the game's fonts do not show every
/// character, and quotes, backslashes, semicolons and `|` would break the
/// config line or the list of messages.
pub fn message_text(text: &str, what: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::Other(format!("{what} is empty.")));
    }
    if text.chars().count() > MESSAGE_MAX {
        return Err(Error::Other(format!("{what} is longer than {MESSAGE_MAX} characters.")));
    }
    if text.chars().any(|c| c.is_control()) {
        return Err(Error::Other(format!("{what} must fit on one line.")));
    }
    if let Some(c) =
        text.chars().find(|&c| !c.is_ascii() || matches!(c, '"' | '\\' | ';' | MESSAGE_SEPARATOR))
    {
        return Err(Error::Other(format!(
            "{what} contains {c}. Use plain letters, digits and punctuation, without quotes, backslashes, \
             semicolons, | or accented letters."
        )));
    }
    Ok(text.to_string())
}

/// Checks the title line above the on-screen info (may be empty).
pub fn hud_title_text(title: &str) -> Result<String> {
    if title.trim().is_empty() {
        return Ok(String::new());
    }
    let max = crate::hud_style::TITLE_MAX;
    if title.trim().chars().count() > max {
        return Err(Error::Other(format!("The title line is longer than {max} characters.")));
    }
    message_text(title, "The title line")
}

/// The config value of the rotating messages: checked and joined with `|`.
pub fn messages_value(messages: &[String]) -> Result<String> {
    let messages: Vec<&String> = messages.iter().filter(|m| !m.trim().is_empty()).collect();
    if messages.len() > MAX_MESSAGES {
        return Err(Error::Other(format!("At most {MAX_MESSAGES} rotating messages, please.")));
    }
    let checked = messages
        .iter()
        .enumerate()
        .map(|(i, m)| message_text(m, &format!("Rotating message {}", i + 1)))
        .collect::<Result<Vec<_>>>()?;
    Ok(checked.join(&MESSAGE_SEPARATOR.to_string()))
}

pub fn valid_map(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Checks the settings a person can type (names, password, map name).
pub fn validate_settings(s: &Settings) -> Result<()> {
    let official = Selection {
        map: content::Item {
            kind: content::Kind::OfficialMap,
            id: String::new(),
            name: s.map.clone(),
            title: String::new(),
            path: PathBuf::new(),
        },
        mod_item: None,
        more: Vec::new(),
        missing: Vec::new(),
    };
    if let Some(bad) = s.rotation.iter().find(|m| !valid_map(m)) {
        return Err(Error::Other(format!("\"{bad}\" in the rotation is not a valid map name.")));
    }
    if !s.mod_id.is_empty() && !s.mod_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::Other("The mod id must be a Steam Workshop number.".into()));
    }
    config_text(s, &official, "checking only", false).map(|_| ())
}

/// The line of the config that decides whether BOIII's server list is told.
pub(super) fn announced_line(announced: bool) -> String {
    format!("set sv_lanonly \"{}\"", u8::from(!announced))
}

/// Text of the generated config. `console_password` opens the server's remote
/// console and must never be empty (see [`crate::rcon`]). `announced`: BOIII's
/// server list is told about the server.
pub fn config_text(s: &Settings, sel: &Selection, console_password: &str, announced: bool) -> Result<String> {
    if console_password.is_empty() {
        return Err(Error::other("The remote console needs a password."));
    }
    let console_password = cfg_quote(console_password, "The remote console password")?;
    let menu_players =
        cfg_quote(&crate::settings::normalize_players(&s.menu_players), "The list of menu players")?;
    let on = |b: bool| if b { 1 } else { 0 };
    let workshop_id = sel.workshop_id();
    // Texts are only checked (and written) while their switch is on.
    let welcome = if s.welcome_active() {
        message_text(&s.welcome_text, "The welcome message")?
    } else {
        String::new()
    };
    let messages = if s.messages_on { messages_value(&s.messages)? } else { String::new() };
    let hud_title = hud_title_text(&s.hud_title)?;
    let map_look = crate::visuals::look(&s.map_look).map(|l| l.name).unwrap_or("");
    let hud_style = crate::hud_style::style(&s.hud_style).name;
    let hud_position =
        if crate::hud_style::valid_position(&s.hud_position) { &s.hud_position } else { "left" };
    let hud_size = if crate::hud_style::valid_size(&s.hud_size) { &s.hud_size } else { "normal" };
    let rules = s.rules.config_lines()?;
    let script_options = format!(
        "set bsm_menu \"{}\"\n\
         set bsm_menu_players {menu_players}\n\
         set bsm_god \"{}\"\n\
         set bsm_ammo \"{}\"\n\
         set bsm_start_points \"{}\"\n\
         set bsm_start_perks \"{}\"\n\
         set bsm_instakill \"{}\"\n\
         set bsm_double_points \"{}\"\n\
         set bsm_keep_perks \"{}\"\n\
         set bsm_scoreboard \"{}\"\n\
         set bsm_autosave \"{}\"\n\
         set bsm_autosave_every \"{}\"\n\
         set bsm_autoload \"{}\"\n\
         set bsm_save_announce \"{}\"\n\
         set bsm_save_menu_only \"{}\"\n\
         set bsm_chat_saves \"{}\"\n\
         set bsm_live \"{}\"\n\
         set bsm_hud_zombies \"{}\"\n\
         set bsm_hud_health \"{}\"\n\
         set bsm_hud_timers \"{}\"\n\
         set bsm_hud_round \"{}\"\n\
         set bsm_feed_joins \"{}\"\n\
         set bsm_feed_downs \"{}\"\n\
         set bsm_feed_powerups \"{}\"\n\
         set bsm_hud_style \"{hud_style}\"\n\
         set bsm_hud_position \"{hud_position}\"\n\
         set bsm_hud_size \"{hud_size}\"\n\
         set bsm_hud_title \"{hud_title}\"\n\
         set bsm_welcome \"{welcome}\"\n\
         set bsm_messages \"{messages}\"\n\
         set bsm_messages_minutes \"{}\"\n\
         set bsm_map_look \"{map_look}\"\n\
         set bsm_fog_off \"{}\"\n\
         set bsm_dof_off \"{}\"\n",
        on(s.menu),
        on(s.god_all),
        on(s.ammo_all),
        s.start_points,
        on(s.start_perks),
        on(s.instakill_all),
        on(s.double_points),
        on(s.keep_perks),
        on(s.reports_finished_games()),
        on(s.autosave),
        s.autosave_every.clamp(1, crate::settings::MAX_AUTOSAVE_EVERY),
        if crate::saves::valid_slot(&s.continue_save) { s.continue_save.as_str() } else { "" },
        on(s.save_announce),
        on(s.save_menu_players_only),
        on(s.chat_saves),
        on(s.live),
        on(s.hud_zombies),
        on(s.hud_health),
        on(s.hud_timers),
        on(s.hud_round),
        on(s.feed_joins),
        on(s.feed_downs),
        on(s.feed_powerups),
        s.messages_minutes.clamp(1, crate::settings::MAX_MESSAGE_MINUTES),
        on(s.fog_off),
        on(s.dof_off),
    );
    if !valid_map(&s.map) {
        return Err(Error::Other(format!("\"{}\" is not a valid map name (example: zm_zod).", s.map)));
    }
    if s.server_name.trim().is_empty() {
        return Err(Error::Other("The server name is empty.".into()));
    }
    let name = cfg_quote(s.server_name.trim(), "The server name")?;
    let password = cfg_quote(&s.password, "The password")?;
    if s.password.contains(' ') {
        return Err(Error::Other("The password must not contain spaces.".into()));
    }
    let players = s.max_players.clamp(1, 8);
    let description = if s.password.is_empty() { "Zombies" } else { "Zombies (password protected)" };
    Ok(format!(
        "// Generated by Boiii Server Maker. This file is rewritten on every setup and start.\n\
         // Put your own extra settings in {CUSTOM_CFG_NAME} (same folder). It is never overwritten.\n\
         \n\
         set live_steam_server_name {name}\n\
         set live_steam_server_description \"{description}\"\n\
         \n\
         set com_maxclients \"{players}\"\n\
         set lobby_min_players \"1\"\n\
         set g_password {password}\n\
         set sv_privateClients \"0\"\n\
         set sv_timeout \"30\"\n\
         set sv_reconnectlimit \"3\"\n\
         set sv_pure \"0\"\n\
         set sv_floodProtect \"1\"\n\
         set g_log \"boiii/games_zm.log\"\n\
         set g_logsync \"1\"\n\
         set sv_lobby_mode \"zm\"\n\
         set sv_skip_lobby \"1\"\n\
         // 1: BOIII's server list is not told about this server.\n\
         {announced}\n\
         \n\
         exec \"gamedata/gamesettings/zm/gamesettings_default.cfg\"\n\
         exec \"gamedata/configs/common/default_xboxlive.cfg\"\n\
         exec \"gamedata/gamesettings/zm/gamesettings_zclassic.cfg\"\n\
         \n\
         set cg_thirdPerson \"0\"\n\
         set g_deadChat \"0\"\n\
         set scr_firstGumFree \"1\"\n\
         \n\
         // In-game options (read by {menu_script} and the other servermaker_*.gsc scripts)\n\
         {script_options}\
         \n\
         // House rules (read by {rules_script})\n\
         {rules}\
         \n\
         exec {CUSTOM_CFG_NAME}\n\
         \n\
         // Remote console. Never leave this empty.\n\
         set rcon_password {console_password}\n\
         \n\
         set workshop_id \"{workshop_id}\"\n\
         set sv_maprotation \"{rotation}\"\n\
         {rest}",
        announced = announced_line(announced),
        rotation = sel.rotation_text(),
        rest =
            sel.rotation_rest().map(|r| format!("set sv_maprotationcurrent \"{r}\"\n")).unwrap_or_default(),
        menu_script = MENU_SCRIPT_REL.replace('\\', "/"),
        rules_script = RULES_SCRIPT_REL.replace('\\', "/")
    ))
}

pub(super) fn is_out(left_out: &[LeftOut], part: &Part) -> bool {
    left_out.iter().any(|out| out.part == *part)
}

/// A script that this program brings, and whether an option needs it.
pub(crate) struct OwnScript {
    pub name: &'static str,
    pub rel: &'static str,
    pub text: &'static str,
    pub part: Part,
    pub wanted: bool,
}

pub(crate) fn own_scripts(s: &Settings) -> [OwnScript; 8] {
    let script = |name, rel, text, part: Part| OwnScript { name, rel, text, wanted: part.wanted(s), part };
    [
        script("Mod menu script", MENU_SCRIPT_REL, MENU_SCRIPT, Part::Menu),
        script("In-game info script", HUD_SCRIPT_REL, HUD_SCRIPT, Part::Hud),
        script("Map look script", VISUALS_SCRIPT_REL, VISUALS_SCRIPT, Part::Visuals),
        script("Player display script", DISPLAY_SCRIPT_REL, DISPLAY_SCRIPT, Part::Display),
        script("House rules script", RULES_SCRIPT_REL, RULES_SCRIPT, Part::Rules),
        script("Script for more than 4 players", PLAYERS_SCRIPT_REL, PLAYERS_SCRIPT, Part::Players),
        script("The same for single maps", PLAYERS_MAPS_SCRIPT_REL, PLAYERS_MAPS_SCRIPT, Part::Players),
        script("The same for Shangri-La", PLAYERS_TEMPLE_SCRIPT_REL, PLAYERS_TEMPLE_SCRIPT, Part::Players),
    ]
}

/// Writes or removes this tool's scripts in the server folder.
///
/// * The lobby script is written only when the folder has none.
/// * Each of our own scripts is there exactly while one of its options is on,
///   so with everything off a normal game runs without any extra script.
/// * The display script needs BOIII 3.1 in the server folder; with an older
///   `boiii.exe` it would not compile, so it is not put there.
/// * The script mods that are switched on are put next to them.
/// * Nothing of what is left out for now, because it ended a map.
pub fn install_scripts(env: &Env, log: &dyn Fn(&str)) -> Result<()> {
    let lobby = env.server_dir.join(LOBBY_SCRIPT_REL);
    if !lobby.exists() || wiped_text(&lobby) {
        if let Some(parent) = lobby.parent() {
            io_ctx(fs::create_dir_all(parent), "create", parent)?;
        }
        io_ctx(fs::write(&lobby, LOBBY_SCRIPT), "write", &lobby)?;
        log("Lobby script added (lets the server load the chosen map directly).");
    }
    // An earlier name of the display script.
    let old = env.server_dir.join(r"boiii\custom_scripts\zm\servermaker_fog.gsc");
    if old.exists() {
        io_ctx(fs::remove_file(&old), "remove", &old)?;
    }
    left_out::forget_mods(&env.data_dir, |name| !env.settings.script_mods.iter().any(|on| on == name))?;
    let left_out = left_out::list(&env.data_dir, &env.settings);
    for out in left_out::describe(&left_out) {
        log(&out);
    }
    for OwnScript { name, rel, text, part, wanted } in own_scripts(&env.settings) {
        let path = env.server_dir.join(rel);
        let too_old = part == Part::Display && wanted && !player_dvars_supported(env);
        if too_old {
            log(&format!(
                "Fog off and no aiming blur need BOIII {} or newer in the server folder (found {}); left out.",
                crate::boiii::CLIENT_DVARS,
                server_boiii_text(env)
            ));
        }
        if wanted && !too_old && !is_out(&left_out, &part) {
            if fs::read_to_string(&path).unwrap_or_default() != text {
                if let Some(parent) = path.parent() {
                    io_ctx(fs::create_dir_all(parent), "create", parent)?;
                }
                io_ctx(fs::write(&path, text), "write", &path)?;
            }
            log(&format!("{name} in place: {}", path.display()));
        } else if path.exists() {
            io_ctx(fs::remove_file(&path), "remove", &path)?;
            // The folder of the map, if nothing else is in it.
            if let Some(parent) = path.parent() {
                let _ = fs::remove_dir(parent);
            }
            log(&format!("{name} removed ({}).", if wanted { "left out" } else { "nothing needs it" }));
        }
    }
    crate::script_mods::install(env, log)
}

/// True if the server's `boiii.exe` can set dvars on players' games (fog off, aiming blur).
pub fn player_dvars_supported(env: &Env) -> bool {
    crate::boiii::version_of(&env.client_exe()).is_some_and(|v| v >= crate::boiii::CLIENT_DVARS)
}

/// "3.0.0", or "an unknown version" when the server's `boiii.exe` does not say.
pub fn server_boiii_text(env: &Env) -> String {
    crate::boiii::version_of(&env.client_exe())
        .map(|v| v.to_string())
        .unwrap_or_else(|| "an unknown version".into())
}
