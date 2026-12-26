use crate::error::{io_ctx, Result};
use crate::fsutil::{self, Damage};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Written into the file, so that a later version can tell how the values in
/// it are meant. It is the one of the program that saved last.
pub const FORMAT: u32 = 1;

/// What the running server was started with, in the data folder.
pub(crate) const STARTED_WITH: &str = "started-with.json";

/// Values in the file that this version does not know. A later version has
/// written them, and finds them again after this one has saved. Nothing here
/// depends on them, so they never make two settings different.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Unknown(Map<String, Value>);

impl PartialEq for Unknown {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Unknown {}

/// The most maps in a rotation.
pub const MAX_ROTATION: usize = 30;

/// User choices. Folders are only stored when the user picked one by hand;
/// otherwise they are discovered again on every run, so the settings file
/// stays valid when Steam or the tool is moved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// See [`FORMAT`].
    pub format: u32,
    /// Black Ops III folder chosen by the user (None = find it through Steam).
    pub game_dir: Option<PathBuf>,
    /// Server folder chosen by the user (None = `<data>\server\UnrankedServer`).
    pub server_dir: Option<PathBuf>,
    /// UDP port of the server. A game client on the same PC needs a different one.
    pub port: u16,
    pub map: String,
    pub server_name: String,
    /// Empty = anyone with the address can join.
    pub password: String,
    pub max_players: u8,
    /// Steam account name for the steamcmd fallback. The password is never stored.
    pub steam_user: String,
    /// Workshop id of the mod to load. Empty = no mod.
    pub mod_id: String,
    /// In-game mod menu (hold AIM and press MELEE).
    pub menu: bool,
    /// Player names allowed to open the menu, separated by commas. Empty = everyone.
    pub menu_players: String,
    /// God mode for every player.
    pub god_all: bool,
    /// Infinite ammo for every player.
    pub ammo_all: bool,
    /// Points every player has at least on first spawn. 0 = normal start.
    pub start_points: u32,
    /// Every player starts with all perks of the map.
    pub start_perks: bool,
    /// Every zombie dies in one hit, for the whole game.
    pub instakill_all: bool,
    /// Every player earns double points, for the whole game.
    pub double_points: bool,
    /// Players keep their perks when they go down.
    pub keep_perks: bool,
    /// Public address of a Playit (or other) UDP tunnel, `host:port`. Empty = none.
    pub playit_address: String,
    /// Hand out the tunnel address in invites instead of this PC's address.
    pub use_playit: bool,
    /// Saved combinations of map, mod and cheats, by name.
    pub presets: BTreeMap<String, Preset>,
    /// Maps played one after another. Empty = only `map`. When a game ends
    /// the server loads the next one and starts again at the top after the last.
    pub rotation: Vec<String>,
    /// The user has forwarded the port in the router. Often this PC cannot see
    /// that, and the router is not asked.
    pub port_forwarded: bool,
    /// Show the server in BOIII's server list while it is public.
    pub listed: bool,
    /// Use an explicitly paired public UDP gateway for Go public.
    pub use_gateway: bool,
    /// Permit built-in community routes on explicit desktop public starts.
    pub allow_community_gateway: bool,
    /// Remember BSM's own confirmation for repeat public starts.
    pub remember_public: bool,
    /// Write each finished game (round, kills, points per player) to the scoreboard.
    pub scoreboard: bool,
    /// Save the game to the slot "auto" at the start of every round.
    pub autosave: bool,
    /// Slot to continue from at the next server start (1, 2, 3 or auto). Empty = new game.
    /// Used once: the server start clears it.
    pub continue_save: String,
    /// Autosave every this many rounds (1 = every round).
    pub autosave_every: u32,
    /// Tell everyone when the game is saved (loads are always announced).
    pub save_announce: bool,
    /// Only the players on the mod menu list may save and load from the game chat.
    pub save_menu_players_only: bool,
    /// `!save 1` / `!load 1` in the game chat.
    pub chat_saves: bool,

    // Graphics tab (see `crate::visuals`).
    /// Ask each player's game to turn the fog off (BOIII 3.1 on server and player).
    pub fog_off: bool,
    /// Ask each player's game not to blur the view when aiming (BOIII 3.1 as above).
    pub dof_off: bool,
    /// A colour grade the map has (`crate::visuals::LOOKS`). Empty = the map's normal look.
    pub map_look: String,

    // In-game tab: on-screen info and feed lines.
    /// Zombies left this round.
    pub hud_zombies: bool,
    /// The player's own health.
    pub hud_health: bool,
    /// Time of this round and of the whole game.
    pub hud_timers: bool,
    /// A banner with the round number when a round starts.
    pub hud_round: bool,
    /// Feed lines when players join or leave.
    pub feed_joins: bool,
    /// Feed lines when players go down, are revived or bleed out.
    pub feed_downs: bool,
    /// Feed lines when a power-up drops.
    pub feed_powerups: bool,
    /// Look of everything shown in the game (see `crate::hud_style`).
    pub hud_style: String,
    /// Where the on-screen info sits: left or right.
    pub hud_position: String,
    /// Text size of the on-screen info: small, normal or large.
    pub hud_size: String,
    /// A line above the on-screen info, such as the server's name. Empty = none.
    pub hud_title: String,

    // In-game tab: announcements.
    pub welcome_on: bool,
    /// Shown to each player when they first spawn.
    pub welcome_text: String,
    pub messages_on: bool,
    /// Shown to everyone, one after another.
    pub messages: Vec<String>,
    /// Minutes between two messages.
    pub messages_minutes: u32,

    // In-game tab: live actions from this app (see `crate::live`).
    /// The script reads commands from this app (Save now, messages, countdown).
    pub live: bool,
    /// Seconds of "restarting in N" before this app stops or restarts the server. 0 = none.
    pub stop_countdown: u32,
    /// Save to the slot "auto" before this app stops or restarts the server.
    pub save_on_stop: bool,
    /// Language of the window: "en" or "ar".
    pub language: String,
    /// Address of a Discord webhook that shows the server's state. Whoever
    /// knows it can write into that channel, so it is private like a password.
    pub discord_webhook: String,
    /// Also show how to join there: the address and the server password.
    pub discord_invite: bool,
    /// Ask GitHub once a day whether there is a newer version of this program.
    pub look_for_updates: bool,
    /// Restart the server once a day, at `restart_hour`, when nobody plays.
    pub daily_restart: bool,
    /// Hour of the day on this PC's clock, 0 to 23.
    pub restart_hour: u8,
    /// Stop the server after this many minutes without players. 0 = never.
    pub stop_when_empty: u16,
    /// Messages shown to the players in turn, one per line.
    pub announcements: String,
    /// Minutes between two of them. 0 = none.
    pub announce_minutes: u16,
    /// Weapon sets, mystery box and comforts for the players.
    pub rules: crate::rules::Rules,
    /// Script mods that are switched on, by the name of their folder (see
    /// [`crate::script_mods`]). All of them run together.
    pub script_mods: Vec<String>,
    /// The first steps on the Host page are not needed any more.
    pub guide_done: bool,
    /// Show the full desktop navigation and advanced host controls.
    pub show_all_tools: bool,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// What a preset remembers: the game to host, not the server's identity
/// (name, password, port stay as they are).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preset {
    pub map: String,
    pub mod_id: String,
    pub menu: bool,
    pub menu_players: String,
    pub god_all: bool,
    pub ammo_all: bool,
    pub start_points: u32,
    pub start_perks: bool,
    pub instakill_all: bool,
    pub double_points: bool,
    pub keep_perks: bool,
    pub rotation: Vec<String>,
    pub fog_off: bool,
    pub dof_off: bool,
    pub map_look: String,
    pub hud_zombies: bool,
    pub hud_health: bool,
    pub hud_timers: bool,
    pub hud_round: bool,
    pub feed_joins: bool,
    pub feed_downs: bool,
    pub feed_powerups: bool,
    pub hud_style: String,
    pub hud_position: String,
    pub hud_size: String,
    pub rules: crate::rules::Rules,
    pub script_mods: Vec<String>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Settings {
    /// The maps the server plays, in order: the rotation, or just the chosen map.
    pub fn play_list(&self) -> Vec<String> {
        if self.rotation.is_empty() {
            vec![self.map.clone()]
        } else {
            self.rotation.clone()
        }
    }

    /// Makes `map` the map to host. A rotation always starts on its first map,
    /// so a rotation that starts on another one is dropped: picking a map
    /// means playing that map. Returns true if a rotation was dropped.
    pub fn choose_map(&mut self, map: &str) -> bool {
        let map = map.trim().to_lowercase();
        let dropped = self.rotation.first().is_some_and(|first| first.trim().to_lowercase() != map);
        if dropped {
            self.rotation.clear();
        }
        self.map = map;
        dropped
    }

    /// Only what a server reads when it starts. If this is not the same any
    /// more, a running server needs a restart to follow.
    pub fn at_start(&self) -> Settings {
        let mut s = self.clone();
        s.sanitize();
        let d = Settings::default();
        Settings {
            game_dir: None,
            server_dir: None,
            steam_user: d.steam_user,
            playit_address: d.playit_address,
            use_playit: d.use_playit,
            port_forwarded: d.port_forwarded,
            // The running server is told at once.
            listed: d.listed,
            use_gateway: d.use_gateway,
            allow_community_gateway: d.allow_community_gateway,
            remember_public: d.remember_public,
            presets: d.presets,
            continue_save: d.continue_save,
            discord_webhook: d.discord_webhook,
            discord_invite: d.discord_invite,
            look_for_updates: d.look_for_updates,
            daily_restart: d.daily_restart,
            restart_hour: d.restart_hour,
            stop_when_empty: d.stop_when_empty,
            announcements: d.announcements,
            announce_minutes: d.announce_minutes,
            guide_done: d.guide_done,
            show_all_tools: d.show_all_tools,
            // Only this program reads these, when it stops the server or draws itself.
            stop_countdown: d.stop_countdown,
            save_on_stop: d.save_on_stop,
            language: d.language,
            unknown: d.unknown,
            ..s
        }
    }

    /// The current game choices as a preset.
    pub fn to_preset(&self) -> Preset {
        Preset {
            map: self.map.clone(),
            mod_id: self.mod_id.clone(),
            menu: self.menu,
            menu_players: self.menu_players.clone(),
            god_all: self.god_all,
            ammo_all: self.ammo_all,
            start_points: self.start_points,
            start_perks: self.start_perks,
            instakill_all: self.instakill_all,
            double_points: self.double_points,
            keep_perks: self.keep_perks,
            rotation: self.rotation.clone(),
            fog_off: self.fog_off,
            dof_off: self.dof_off,
            map_look: self.map_look.clone(),
            hud_zombies: self.hud_zombies,
            hud_health: self.hud_health,
            hud_timers: self.hud_timers,
            hud_round: self.hud_round,
            feed_joins: self.feed_joins,
            feed_downs: self.feed_downs,
            feed_powerups: self.feed_powerups,
            hud_style: self.hud_style.clone(),
            hud_position: self.hud_position.clone(),
            hud_size: self.hud_size.clone(),
            rules: self.rules.clone(),
            script_mods: self.script_mods.clone(),
            unknown: Unknown::default(),
        }
    }

    pub fn apply_preset(&mut self, p: &Preset) {
        self.map = p.map.clone();
        self.mod_id = p.mod_id.clone();
        self.menu = p.menu;
        self.menu_players = p.menu_players.clone();
        self.god_all = p.god_all;
        self.ammo_all = p.ammo_all;
        self.start_points = p.start_points;
        self.start_perks = p.start_perks;
        self.instakill_all = p.instakill_all;
        self.double_points = p.double_points;
        self.keep_perks = p.keep_perks;
        self.rotation = p.rotation.clone();
        self.fog_off = p.fog_off;
        self.dof_off = p.dof_off;
        self.map_look = p.map_look.clone();
        self.hud_zombies = p.hud_zombies;
        self.hud_health = p.hud_health;
        self.hud_timers = p.hud_timers;
        self.hud_round = p.hud_round;
        self.feed_joins = p.feed_joins;
        self.feed_downs = p.feed_downs;
        self.feed_powerups = p.feed_powerups;
        // Presets saved before styles existed keep the current look.
        if !p.hud_style.is_empty() {
            self.hud_style = p.hud_style.clone();
            self.hud_position = p.hud_position.clone();
            self.hud_size = p.hud_size.clone();
        }
        self.rules = p.rules.clone();
        self.script_mods = p.script_mods.clone();
        self.sanitize();
    }

    /// Saves the current game choices under `name`. Returns false for an empty name.
    pub fn save_preset(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || name.len() > 60 {
            return false;
        }
        let preset = self.to_preset();
        self.presets.insert(name.to_string(), preset);
        true
    }
}

/// Largest "autosave every N rounds".
pub const MAX_AUTOSAVE_EVERY: u32 = 50;
/// Longest pause between two rotating messages, in minutes.
pub const MAX_MESSAGE_MINUTES: u32 = 120;
/// Longest "restarting in N seconds" countdown.
pub const MAX_STOP_COUNTDOWN: u32 = 120;

/// `" Ali , BOB,, "` becomes `"ali,bob"`: the form the menu script compares names with.
pub fn normalize_players(list: &str) -> String {
    list.split(',').map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(",")
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            format: FORMAT,
            game_dir: None,
            server_dir: None,
            port: 27017,
            map: "zm_zod".into(),
            server_name: "BOIII Zombies Server".into(),
            password: String::new(),
            max_players: 4,
            steam_user: String::new(),
            mod_id: String::new(),
            menu: false,
            menu_players: String::new(),
            god_all: false,
            ammo_all: false,
            start_points: 0,
            start_perks: false,
            instakill_all: false,
            double_points: false,
            keep_perks: false,
            playit_address: String::new(),
            use_playit: false,
            presets: BTreeMap::new(),
            rotation: Vec::new(),
            port_forwarded: false,
            listed: true,
            use_gateway: false,
            allow_community_gateway: true,
            remember_public: true,
            scoreboard: true,
            autosave: false,
            continue_save: String::new(),
            autosave_every: 1,
            save_announce: false,
            save_menu_players_only: false,
            chat_saves: false,
            fog_off: false,
            dof_off: false,
            map_look: String::new(),
            hud_zombies: false,
            hud_health: false,
            hud_timers: false,
            hud_round: false,
            feed_joins: false,
            feed_downs: false,
            feed_powerups: false,
            hud_style: crate::hud_style::DEFAULT_STYLE.into(),
            hud_position: "left".into(),
            hud_size: "normal".into(),
            hud_title: String::new(),
            welcome_on: false,
            welcome_text: String::new(),
            messages_on: false,
            messages: Vec::new(),
            messages_minutes: 5,
            live: false,
            stop_countdown: 0,
            save_on_stop: false,
            language: "en".into(),
            discord_webhook: String::new(),
            discord_invite: false,
            look_for_updates: true,
            daily_restart: false,
            restart_hour: 5,
            stop_when_empty: 0,
            announcements: String::new(),
            announce_minutes: 0,
            rules: crate::rules::Rules::default(),
            script_mods: Vec::new(),
            guide_done: false,
            show_all_tools: false,
            unknown: Unknown::default(),
        }
    }
}

impl Settings {
    pub fn file(data_dir: &Path) -> PathBuf {
        data_dir.join("settings.json")
    }

    /// The settings, and what of the file could not be used. A missing file
    /// gives the defaults. An error: the file is there and cannot be read
    /// now. Then nothing may be saved, and no server started.
    pub fn read(data_dir: &Path) -> Result<(Settings, Option<Damage>)> {
        OnDisk::read(data_dir).map(|disk| (disk.settings(), disk.damage))
    }

    /// For somebody who only looks: a file that cannot be read now gives the
    /// defaults too. Never save them, and never start a server with them.
    pub fn load(data_dir: &Path) -> Settings {
        Self::read(data_dir).map(|(settings, _)| settings).unwrap_or_default()
    }

    /// Writes all of the settings, whatever is in the file. To save what
    /// somebody changed, there is [`Self::save_changes`].
    pub fn save(&self, data_dir: &Path) -> Result<()> {
        io_ctx(fs::create_dir_all(data_dir), "create", data_dir)?;
        let path = Self::file(data_dir);
        let text = serde_json::to_string_pretty(self)?;
        fsutil::write_whole(&path, &text)
    }

    /// Saves what was changed here since `saved`. What another program of this
    /// app has changed in the file meanwhile stays (see [`merged`]). Returns
    /// the settings with both. Writes only if the file is not like that yet.
    pub fn save_changes(&self, saved: &Settings, data_dir: &Path) -> Result<Settings> {
        let _turn = fsutil::turn_to_change();
        let disk = OnDisk::read(data_dir)?;
        let all = merged(self, saved, &disk);
        let clean = all.sanitized();
        if disk.damage.is_some() || disk.values != values_of(&clean) {
            clean.save(data_dir)?;
        }
        Ok(all)
    }

    /// Changes single values in the file. `known`: what counts where the file
    /// is damaged.
    pub fn change(known: &Settings, data_dir: &Path, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let _turn = fsutil::turn_to_change();
        let mut settings = OnDisk::read(data_dir)?.over(known);
        change(&mut settings);
        settings.save(data_dir)
    }

    pub fn sanitized(&self) -> Settings {
        let mut clean = self.clone();
        clean.sanitize();
        clean
    }

    pub fn sanitize(&mut self) {
        self.format = FORMAT;
        if self.port < 1024 {
            self.port = 27017;
        }
        if self.max_players == 0 || self.max_players > 8 {
            self.max_players = 4;
        }
        if self.map.trim().is_empty() {
            self.map = "zm_zod".into();
        }
        if self.server_name.trim().is_empty() {
            self.server_name = "BOIII Zombies Server".into();
        }
        self.restart_hour = self.restart_hour.min(23);
        self.stop_when_empty = self.stop_when_empty.min(24 * 60);
        self.announce_minutes = self.announce_minutes.min(24 * 60);
        // Anything else is dropped, so that nothing is ever sent elsewhere.
        self.discord_webhook = crate::discord::normalize(&self.discord_webhook).unwrap_or_default();
        self.rules.sanitize();
        self.script_mods.retain(|name| crate::script_mods::valid_name(name));
        self.script_mods.sort();
        self.script_mods.dedup();
        self.map = self.map.trim().to_lowercase();
        self.mod_id = self.mod_id.trim().to_string();
        self.menu_players = normalize_players(&self.menu_players);
        self.start_points = self.start_points.min(10_000_000);
        if !crate::saves::valid_slot(self.continue_save.trim()) {
            self.continue_save.clear();
        }
        self.autosave_every = self.autosave_every.clamp(1, MAX_AUTOSAVE_EVERY);
        self.messages_minutes = self.messages_minutes.clamp(1, MAX_MESSAGE_MINUTES);
        self.stop_countdown = self.stop_countdown.min(MAX_STOP_COUNTDOWN);
        self.welcome_text = self.welcome_text.trim().to_string();
        self.hud_title = self.hud_title.trim().to_string();
        if self.language != "ar" {
            self.language = "en".into();
        }
        if !self.map_look.is_empty() && crate::visuals::look(&self.map_look).is_none() {
            self.map_look.clear();
        }
        if !crate::hud_style::valid_style(&self.hud_style) {
            self.hud_style = crate::hud_style::DEFAULT_STYLE.into();
        }
        if !crate::hud_style::valid_position(&self.hud_position) {
            self.hud_position = "left".into();
        }
        if !crate::hud_style::valid_size(&self.hud_size) {
            self.hud_size = "normal".into();
        }
        self.messages =
            self.messages.iter().map(|m| m.trim().to_string()).filter(|m| !m.is_empty()).collect();
        self.rotation = self
            .rotation
            .iter()
            .map(|m| m.trim().to_lowercase())
            .filter(|m| !m.is_empty())
            .take(MAX_ROTATION)
            .collect();
        // With a rotation, the first map is the one the server starts on.
        if let Some(first) = self.rotation.first() {
            self.map = first.clone();
        }
        // A tunnel address that is not host:port is dropped rather than handed to friends.
        self.playit_address = crate::netcheck::normalize_tunnel(&self.playit_address).unwrap_or_default();
        if self.playit_address.is_empty() {
            self.use_playit = false;
        }
    }

    /// True if any in-game script has something to do. With everything off
    /// the server runs a normal game with no script of this tool.
    pub fn any_script_option(&self) -> bool {
        self.menu_script_needed()
            || self.hud_script_needed()
            || self.visuals_script_needed()
            || self.display_script_needed()
    }

    /// The mod menu script: menu, start options, scoreboard, saves and live commands.
    pub fn menu_script_needed(&self) -> bool {
        self.menu
            || self.god_all
            || self.ammo_all
            || self.start_perks
            || self.start_points > 0
            || self.instakill_all
            || self.double_points
            || self.keep_perks
            || self.reports_finished_games()
            || self.autosave
            || !self.continue_save.is_empty()
            || self.chat_saves
            || self.live
    }

    /// The HUD script: on-screen info, feed lines and announcements.
    pub fn hud_script_needed(&self) -> bool {
        self.hud_zombies
            || self.hud_health
            || self.hud_timers
            || self.hud_round
            || self.feed_joins
            || self.feed_downs
            || self.feed_powerups
            || !self.hud_title.trim().is_empty()
            || self.welcome_active()
            || self.messages_active()
    }

    /// The map-look script (a colour grade where the map has it).
    pub fn visuals_script_needed(&self) -> bool {
        !self.map_look.is_empty()
    }

    /// The player display script (fog, aiming blur). It only works with
    /// BOIII 3.1 or newer (see `crate::visuals`).
    pub fn display_script_needed(&self) -> bool {
        self.fog_off || self.dof_off
    }

    /// The welcome message is switched on and has text.
    pub fn welcome_active(&self) -> bool {
        self.welcome_on && !self.welcome_text.trim().is_empty()
    }

    /// Rotating messages are switched on and there is at least one.
    pub fn messages_active(&self) -> bool {
        self.messages_on && self.messages.iter().any(|m| !m.trim().is_empty())
    }

    /// True if the menu script must write each finished game into the server's
    /// log: for the scoreboard, or because the rotation has a Workshop map and
    /// this program changes the map itself when a game ends (see
    /// `server::tool_rotates`). Official map names are never Workshop maps.
    pub fn reports_finished_games(&self) -> bool {
        let workshop_rotation = self.rotation.len() > 1
            && self.rotation.iter().any(|m| !crate::content::OFFICIAL_MAPS.iter().any(|(name, _)| name == m));
        self.scoreboard || workshop_rotation
    }

    /// What brings players to one UDP port only, so that the server cannot
    /// simply use another one.
    pub fn leads_to_the_port(&self) -> Option<&'static str> {
        match self.tunnel_address() {
            Some(_) => Some("your tunnel"),
            None => self.port_forwarded.then_some("your router"),
        }
    }

    /// Address to hand to friends through the tunnel, if one is set and switched on.
    pub fn tunnel_address(&self) -> Option<&str> {
        (self.use_playit && !self.playit_address.is_empty()).then_some(self.playit_address.as_str())
    }
}

fn values_of(settings: &Settings) -> Map<String, Value> {
    match serde_json::to_value(settings) {
        Ok(Value::Object(all)) => all,
        _ => Map::new(),
    }
}

/// The settings file as it is, value by value.
#[derive(Debug, Clone, Default)]
pub struct OnDisk {
    /// Only what can be used. Empty without a file.
    values: Map<String, Value>,
    pub damage: Option<Damage>,
}

impl OnDisk {
    /// An error: the file is there and cannot be read now.
    pub fn read(data_dir: &Path) -> Result<OnDisk> {
        let fits = |value: Value| value.is_object() && serde_json::from_value::<Settings>(value).is_ok();
        Ok(match fsutil::read_json(&Settings::file(data_dir), &fits)? {
            Some((Value::Object(values), damage)) => OnDisk { values, damage },
            Some((_, damage)) => OnDisk { damage, ..OnDisk::default() },
            None => OnDisk::default(),
        })
    }

    /// The file as it is after these were saved.
    pub fn with(settings: &Settings) -> OnDisk {
        OnDisk { values: values_of(&settings.sanitized()), damage: None }
    }

    /// With the defaults for all that is not in the file.
    pub fn settings(&self) -> Settings {
        let settings: Settings =
            serde_json::from_value(Value::Object(self.values.clone())).unwrap_or_default();
        // Whoever comes from a version without the simple view knows all the pages.
        let from_before = !self.values.is_empty() && !self.values.contains_key("show_all_tools");
        Settings { show_all_tools: settings.show_all_tools || from_before, ..settings }.sanitized()
    }

    /// With what is `known` for all that is not in the file, or damaged there.
    fn over(&self, known: &Settings) -> Settings {
        let mut all = values_of(known);
        for (name, value) in &self.values {
            match (all.get_mut(name), value) {
                // One by one: an older version does not write all of them.
                (Some(Value::Object(rules)), Value::Object(there)) if name == "rules" => {
                    rules.extend(there.clone());
                }
                _ if self.damage.as_ref().is_some_and(|damage| damage.is_in(name)) => {}
                _ => drop(all.insert(name.clone(), value.clone())),
            }
        }
        serde_json::from_value(Value::Object(all)).unwrap_or_else(|_| known.clone()).sanitized()
    }
}

/// What a window shows after a look at the file: what somebody else changed
/// there is taken over, and what the user has changed and not saved yet stays.
///
/// `shown`: in the window now. `saved`: the same when it was last in line with
/// the file. The file never holds that word for word, because half a name that
/// is being typed is put in order before it is saved. So a value has changed
/// there only if it is not what saving `saved` had written.
pub fn merged(shown: &Settings, saved: &Settings, disk: &OnDisk) -> Settings {
    let written = saved.sanitized();
    let there = values_of(&disk.over(&written));
    let (shown_all, saved, written) = (values_of(shown), values_of(saved), values_of(&written));
    let mut all = shown_all.clone();
    for name in there.keys() {
        let of = |all: &Map<String, Value>| all.get(name).cloned();
        let [shown, saved, written, there] = [of(&shown_all), of(&saved), of(&written), of(&there)];
        let value = match (shown, saved, written, there) {
            (
                Some(Value::Object(mut shown)),
                Some(Value::Object(saved)),
                Some(Value::Object(written)),
                Some(Value::Object(there)),
            ) if matches!(name.as_str(), "rules" | "presets") => {
                let names: BTreeSet<&String> = written.keys().chain(there.keys()).collect();
                for name in names {
                    let one = newer(shown.get(name), saved.get(name), written.get(name), there.get(name));
                    match one.cloned() {
                        Some(value) => drop(shown.insert(name.clone(), value)),
                        None => drop(shown.remove(name)),
                    }
                }
                Some(Value::Object(shown))
            }
            (shown, saved, written, there) => {
                newer(shown.as_ref(), saved.as_ref(), written.as_ref(), there.as_ref()).cloned()
            }
        };
        if let Some(value) = value {
            all.insert(name.clone(), value);
        }
    }
    // A rotation decides about the map: one choice, and not half of each.
    let maps = ["map", "rotation"];
    if maps.iter().any(|name| shown_all.get(*name) != saved.get(*name)) {
        for name in maps {
            all.extend(shown_all.get(name).map(|value| (name.to_string(), value.clone())));
        }
    }
    serde_json::from_value(Value::Object(all)).unwrap_or_else(|_| shown.clone())
}

/// One value for [`merged`].
fn newer<'a>(
    shown: Option<&'a Value>,
    saved: Option<&Value>,
    written: Option<&Value>,
    there: Option<&'a Value>,
) -> Option<&'a Value> {
    if there == written || shown != saved {
        shown
    } else {
        there
    }
}

/// For whoever looks at the settings again and again. While the file cannot
/// be read, or is damaged, it goes on with what it knows: a server that is
/// started again must not come back without its password.
#[derive(Debug, Default)]
pub struct Follower {
    known: Option<Settings>,
}

impl Follower {
    /// An error: the file could not be read yet, not even once.
    pub fn look(&mut self, data_dir: &Path) -> Result<Settings> {
        self.take(OnDisk::read(data_dir), data_dir)
    }

    /// The same with a file that was read already.
    pub fn take(&mut self, disk: Result<OnDisk>, data_dir: &Path) -> Result<Settings> {
        let settings = match (disk, &self.known) {
            (Ok(disk), Some(known)) => disk.over(known),
            (Ok(disk), None) if disk.damage.is_some() => {
                disk.over(&fsutil::load_json(&data_dir.join(STARTED_WITH)))
            }
            (Ok(disk), None) => disk.settings(),
            (Err(_), Some(known)) => known.clone(),
            (Err(e), None) => return Err(e),
        };
        self.known = Some(settings.clone());
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_preferences_do_not_require_a_server_restart() {
        let simple = Settings::default();
        let expanded = Settings { show_all_tools: true, ..simple.clone() };
        assert_eq!(simple.at_start(), expanded.at_start());
        assert!(!serde_json::from_str::<Settings>("{}").unwrap().show_all_tools);
    }

    #[test]
    fn roundtrip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        let s = Settings { port: 27030, map: "zm_factory".into(), ..Default::default() };
        s.save(dir.path()).unwrap();
        assert_eq!(Settings::load(dir.path()), s);
    }

    #[test]
    fn corrupt_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(Settings::file(dir.path()), "{ not json").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        assert!(dir.path().join("settings.json.corrupt").exists());
    }

    #[test]
    fn bad_values_are_repaired() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(Settings::file(dir.path()), r#"{"port": 80, "max_players": 99, "map": ""}"#).unwrap();
        let s = Settings::load(dir.path());
        assert_eq!((s.port, s.max_players, s.map.as_str()), (27017, 4, "zm_zod"));
    }

    fn write(dir: &Path, text: &str) {
        fs::write(Settings::file(dir), text).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_saved_over() {
        let dir = tempfile::tempdir().unwrap();
        let mine = Settings { password: "hunter22".into(), port: 27030, ..Default::default() };
        mine.save(dir.path()).unwrap();
        let mut follower = Follower::default();
        let held = fsutil::open_alone(&Settings::file(dir.path())).unwrap();
        assert!(Settings::read(dir.path()).is_err());
        assert!(follower.look(dir.path()).is_err(), "nothing is known yet");
        let defaults = Settings::default();
        assert!(Settings { port: 1500, ..defaults.clone() }.save_changes(&defaults, dir.path()).is_err());
        assert!(Settings::change(&defaults, dir.path(), |s| s.port = 1500).is_err());
        drop(held);
        assert_eq!(follower.look(dir.path()).unwrap(), mine);
        let _held = fsutil::open_alone(&Settings::file(dir.path())).unwrap();
        assert_eq!(follower.look(dir.path()).unwrap(), mine, "what is known still counts");
    }

    #[test]
    fn one_wrong_value_does_not_reset_the_others() {
        let dir = tempfile::tempdir().unwrap();
        let text = r#"{"port": 70000, "password": "hunter22", "rotation": ["zm_zod", 5, "zm_town"],
            "rules": {"counter": true, "start_round": 999}, "messages_minutes": null,
            "presets": {"Good": {"map": "zm_town"}, "Odd": {"map": "zm_zod", "menu": "?"}, "Bad": 1}}"#;
        write(dir.path(), text);
        let (s, damage) = Settings::read(dir.path()).unwrap();
        assert_eq!((s.port, s.password.as_str(), s.messages_minutes), (27017, "hunter22", 5));
        assert_eq!(s.rotation, ["zm_zod", "zm_town"]);
        assert!(s.rules.counter && s.rules.start_round == 0);
        assert_eq!((s.presets.len(), s.presets["Odd"].map.as_str()), (2, "zm_zod"));
        let told = damage.unwrap().explain();
        for lost in
            ["port", "rotation.2", "rules.start_round", "messages_minutes", "presets.Odd.menu", "presets.Bad"]
        {
            assert!(told.contains(lost), "{lost} is missing in: {told}");
        }
        let kept = dir.path().join("settings.json.corrupt");
        assert!(told.contains(&kept.display().to_string()));
        s.save(dir.path()).unwrap();
        assert_eq!(fs::read_to_string(kept).unwrap(), text);
        assert_eq!(Settings::read(dir.path()).unwrap(), (s, None));
    }

    #[test]
    fn a_damaged_file_does_not_take_the_password_from_a_running_server() {
        let dir = tempfile::tempdir().unwrap();
        let mine = Settings { password: "hunter22".into(), ..Default::default() };
        mine.save(dir.path()).unwrap();
        let mut follower = Follower::default();
        follower.look(dir.path()).unwrap();
        for damaged in ["", "{ not json", r#"{"password": 5, "port": 27031}"#] {
            write(dir.path(), damaged);
            assert_eq!(follower.look(dir.path()).unwrap().password, "hunter22", "{damaged}");
        }
        assert_eq!(follower.look(dir.path()).unwrap().port, 27031, "the good values count");
        // Somebody who comes later knows it from the start of the server.
        assert_eq!(Follower::default().look(dir.path()).unwrap().password, "");
        fs::write(dir.path().join(STARTED_WITH), serde_json::to_string(&mine.at_start()).unwrap()).unwrap();
        assert_eq!(Follower::default().look(dir.path()).unwrap().password, "hunter22");
    }

    #[test]
    fn what_a_later_version_wrote_is_still_there_after_saving() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            r#"{"format": 7, "port": 27030, "voice": {"on": true}, "rules": {"dogs": 3},
                "presets": {"P": {"map": "zm_zod", "fog": "red"}}}"#,
        );
        let mut s = Settings::load(dir.path());
        assert!(!s.rules.any(), "nothing that this version could do");
        assert!(s.rules.set("dogs", "4").is_err());
        s.menu = true;
        s.save(dir.path()).unwrap();
        let text = fs::read_to_string(Settings::file(dir.path())).unwrap();
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((&back["voice"]["on"], &back["rules"]["dogs"]), (&true.into(), &3.into()));
        assert_eq!((&back["presets"]["P"]["fog"], &back["format"]), (&"red".into(), &FORMAT.into()));
        // They change nothing for a running server, and are not in its note.
        let bare = Settings { unknown: Unknown::default(), ..s.clone() };
        assert_eq!(s.at_start(), bare.at_start());
        assert!(serde_json::to_value(s.at_start()).unwrap().get("voice").is_none());
    }

    #[test]
    fn a_file_of_version_0_51_0_is_read_completely() {
        let dir = tempfile::tempdir().unwrap();
        let old = include_str!("../tests/settings-0.51.0.json");
        write(dir.path(), old);
        let (s, damage) = Settings::read(dir.path()).unwrap();
        assert_eq!(damage, None);
        let (now, old) = (values_of(&s), serde_json::from_str::<Map<String, Value>>(old).unwrap());
        for (name, value) in old.iter().filter(|(name, _)| *name != "presets") {
            assert_eq!(now.get(name), Some(value), "{name}");
        }
        assert_eq!(s.presets["Town with cheats"].start_points, 5000);
        assert!(s.listed && s.look_for_updates, "what is new has its default");
    }

    /// What `merged` makes of a file with this in it.
    fn after(shown: &Settings, saved: &Settings, disk: &Settings) -> Settings {
        merged(shown, saved, &OnDisk::with(disk))
    }

    #[test]
    fn a_window_takes_over_what_changed_on_disk_and_keeps_what_the_user_typed() {
        let saved = Settings { server_name: "Mine".into(), ..Default::default() };
        let mut disk = saved.clone();
        disk.rules.counter = true;
        disk.script_mods = vec!["heads".into()];
        disk.port = 27031;
        disk.server_name = "From elsewhere".into();
        // Nothing unsaved: all of it.
        assert_eq!(after(&saved, &saved, &disk), disk);
        // The user is typing a name and has changed another rule.
        let mut shown = Settings { server_name: "Mine and ".into(), ..saved.clone() };
        shown.rules.welcome = "Hello ".into();
        let now = after(&shown, &saved, &disk);
        assert_eq!((now.server_name.as_str(), now.port), ("Mine and ", 27031));
        assert_eq!((now.rules.welcome.as_str(), now.rules.counter), ("Hello ", true));
        assert_eq!(now.script_mods, ["heads"]);
        // Nothing changed on disk: the user's changes stay as they are.
        assert_eq!(after(&shown, &saved, &saved), shown);
    }

    #[test]
    fn what_was_put_in_order_for_the_file_does_not_come_back_while_the_user_types() {
        let typed = Settings {
            menu_players: "Ali, ".into(),
            welcome_text: "Hi ".into(),
            playit_address: "abc.play".into(),
            use_playit: true,
            messages: vec!["one".into(), "".into()],
            server_name: "".into(),
            ..Default::default()
        };
        let disk = typed.sanitized();
        assert_ne!(disk, typed);
        // Saved like that, and saved before the last key.
        assert_eq!(after(&typed, &typed, &disk), typed);
        let more = Settings { menu_players: "Ali, B".into(), ..typed.clone() };
        assert_eq!(after(&more, &typed, &disk), more);
        // Something else changed there: still nothing of it comes back.
        let other = Settings { port: 27050, ..disk };
        assert_eq!(after(&more, &typed, &other), Settings { port: 27050, ..more });
    }

    #[test]
    fn the_map_that_was_just_picked_wins_over_a_rotation_from_elsewhere() {
        let saved = Settings::default();
        let disk = Settings { rotation: vec!["zm_town".into(), "zm_zod".into()], ..saved.clone() };
        let shown = Settings { map: "zm_factory".into(), ..saved.clone() };
        let now = after(&shown, &saved, &disk).sanitized();
        assert_eq!((now.map.as_str(), now.rotation.len()), ("zm_factory", 0));
        let now = after(&saved, &saved, &disk).sanitized();
        assert_eq!((now.map.as_str(), now.rotation.len()), ("zm_town", 2));
    }

    #[test]
    fn presets_from_two_places_come_together() {
        let mut saved = Settings::default();
        for name in ["old", "gone here", "gone there"] {
            saved.save_preset(name);
        }
        let (mut shown, mut disk) = (saved.clone(), saved.clone());
        shown.presets.remove("gone here");
        shown.save_preset("new here");
        disk.presets.remove("gone there");
        disk.save_preset("new there");
        let now = after(&shown, &saved, &disk);
        assert_eq!(now.presets.keys().collect::<Vec<_>>(), ["new here", "new there", "old"]);
    }

    #[test]
    fn a_damaged_or_missing_file_takes_nothing_from_a_window() {
        let dir = tempfile::tempdir().unwrap();
        let mut mine = Settings { password: "hunter22".into(), ..Default::default() };
        mine.save_preset("P");
        let shown = Settings { port: 27040, ..mine.clone() };
        for text in ["", "{", r#"{"password": 1, "presets": {"P": {"map": 2}}}"#, "{}"] {
            write(dir.path(), text);
            assert_eq!(shown.save_changes(&mine, dir.path()).unwrap(), shown, "{text}");
            assert_eq!(Settings::read(dir.path()).unwrap(), (shown.clone(), None));
        }
        fs::remove_file(Settings::file(dir.path())).unwrap();
        assert_eq!(shown.save_changes(&mine, dir.path()).unwrap(), shown);
        assert_eq!(Settings::load(dir.path()), shown);
    }

    #[test]
    fn saving_a_change_keeps_what_another_program_has_saved() {
        let dir = tempfile::tempdir().unwrap();
        let before = Settings::default();
        before.save(dir.path()).unwrap();
        Settings::change(&before, dir.path(), |s| s.rules.counter = true).unwrap();
        let all = Settings { port: 27040, ..before.clone() }.save_changes(&before, dir.path()).unwrap();
        assert!(all.rules.counter && all.port == 27040);
        assert_eq!(Settings::load(dir.path()), all);
        // Nothing to save: the file is not touched.
        let time = |dir: &Path| fs::metadata(Settings::file(dir)).unwrap().modified().unwrap();
        let written = time(dir.path());
        all.save_changes(&all, dir.path()).unwrap();
        assert_eq!(time(dir.path()), written);
    }

    #[test]
    fn presets_remember_the_game_but_not_the_server_identity() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Settings {
            map: "zm_town".into(),
            mod_id: "123".into(),
            menu: true,
            double_points: true,
            start_points: 5000,
            ..Default::default()
        };
        assert!(!s.save_preset("  "));
        assert!(s.save_preset(" Town with cheats "));

        s.apply_preset(&Preset { map: "ZM_ZOD ".into(), ..Preset::default() });
        s.server_name = "My server".into();
        s.port = 27030;
        assert_eq!(
            (s.map.as_str(), s.mod_id.as_str(), s.menu, s.double_points, s.start_points),
            ("zm_zod", "", false, false, 0)
        );

        s.save(dir.path()).unwrap();
        let mut loaded = Settings::load(dir.path());
        let preset = loaded.presets.get("Town with cheats").cloned().expect("preset survives save and load");
        loaded.apply_preset(&preset);
        assert_eq!(
            (
                loaded.map.as_str(),
                loaded.mod_id.as_str(),
                loaded.menu,
                loaded.double_points,
                loaded.start_points
            ),
            ("zm_town", "123", true, true, 5000)
        );
        assert_eq!(
            (loaded.server_name.as_str(), loaded.port),
            ("My server", 27030),
            "name and port are not part of a preset"
        );
        assert!(loaded.any_script_option());
    }

    #[test]
    fn choosing_a_map_wins_over_a_rotation_that_starts_elsewhere() {
        let rotation = vec!["zm_town".to_string(), "zm_zod".to_string()];
        let mut s = Settings { rotation: rotation.clone(), ..Default::default() };
        s.sanitize();
        assert!(!s.choose_map(" ZM_Town "), "the rotation's own first map keeps the rotation");
        assert_eq!((s.map.as_str(), &s.rotation), ("zm_town", &rotation));

        assert!(s.choose_map("zm_factory"));
        s.sanitize();
        assert_eq!(
            s.play_list(),
            vec!["zm_factory".to_string()],
            "the picked map is played, not the rotation"
        );

        assert!(!s.choose_map("zm_zod"), "no rotation, nothing dropped");
        assert_eq!(s.map, "zm_zod");
    }

    fn s_rotation_check() {
        let mut s =
            Settings { rotation: vec![" ZM_Town ".into(), "".into(), "zm_zod".into()], ..Default::default() };
        s.sanitize();
        assert_eq!(s.play_list(), vec!["zm_town".to_string(), "zm_zod".to_string()]);
        assert_eq!(s.map, "zm_town", "the server starts on the first map of the rotation");
    }

    #[test]
    fn ingame_options_load_with_defaults_and_pick_their_scripts() {
        let dir = tempfile::tempdir().unwrap();
        // A settings file from before the Graphics and In-game tabs.
        fs::write(Settings::file(dir.path()), r#"{"map": "zm_zod", "autosave": true, "scoreboard": false}"#)
            .unwrap();
        let s = Settings::load(dir.path());
        assert_eq!((s.autosave, s.autosave_every, s.messages_minutes, s.stop_countdown), (true, 1, 5, 0));
        assert!(
            !s.fog_off && !s.dof_off && s.map_look.is_empty() && !s.hud_zombies && !s.live && !s.chat_saves
        );
        assert!(s.menu_script_needed() && !s.hud_script_needed() && !s.visuals_script_needed());

        // Each option needs exactly its own script.
        let off = Settings { scoreboard: false, ..Default::default() };
        assert!(!off.any_script_option());
        let check = |s: Settings, want: [bool; 4]| {
            let got = [
                s.menu_script_needed(),
                s.hud_script_needed(),
                s.visuals_script_needed(),
                s.display_script_needed(),
            ];
            assert_eq!(got, want, "{s:?}");
            assert_eq!(s.any_script_option(), want.contains(&true));
        };
        check(Settings { live: true, ..off.clone() }, [true, false, false, false]);
        check(Settings { chat_saves: true, ..off.clone() }, [true, false, false, false]);
        check(Settings { feed_powerups: true, ..off.clone() }, [false, true, false, false]);
        check(Settings { map_look: "bw".into(), ..off.clone() }, [false, false, true, false]);
        check(Settings { dof_off: true, ..off.clone() }, [false, false, false, true]);
        check(Settings { hud_title: "My server".into(), ..off.clone() }, [false, true, false, false]);
        // A style alone changes how things look, not what is shown.
        check(Settings { hud_style: "neon".into(), hud_size: "large".into(), ..off.clone() }, [false; 4]);
        check(Settings { fog_off: true, ..off.clone() }, [false, false, false, true]);
        // A welcome message needs text, rotating messages need at least one.
        check(Settings { welcome_on: true, ..off.clone() }, [false; 4]);
        check(
            Settings { welcome_on: true, welcome_text: "Hi".into(), ..off.clone() },
            [false, true, false, false],
        );
        check(Settings { messages_on: true, messages: vec![" ".into()], ..off.clone() }, [false; 4]);
        // Options that only matter with others do not install anything by themselves.
        check(
            Settings { save_announce: true, save_on_stop: true, stop_countdown: 30, ..off.clone() },
            [false; 4],
        );

        // Out-of-range numbers are brought back in range, texts trimmed.
        let mut s = Settings {
            autosave_every: 0,
            messages_minutes: 9999,
            stop_countdown: 999,
            welcome_text: "  hi  ".into(),
            messages: vec![" a ".into(), "".into(), "b".into()],
            ..off
        };
        s.sanitize();
        assert_eq!((s.autosave_every, s.messages_minutes, s.stop_countdown), (1, MAX_MESSAGE_MINUTES, 120));
        assert_eq!(
            (s.hud_style.as_str(), s.hud_position.as_str(), s.hud_size.as_str()),
            ("classic", "left", "normal")
        );
        let mut odd_look = Settings { map_look: "sepia".into(), ..Default::default() };
        odd_look.sanitize();
        assert!(odd_look.map_look.is_empty(), "an unknown look is dropped");
        let mut odd = Settings {
            hud_style: "rainbow".into(),
            hud_position: "".into(),
            hud_size: "huge".into(),
            ..s.clone()
        };
        odd.sanitize();
        assert_eq!(
            (odd.hud_style.as_str(), odd.hud_position.as_str(), odd.hud_size.as_str()),
            ("classic", "left", "normal")
        );
        assert_eq!(
            (s.welcome_text.as_str(), s.messages.clone()),
            ("hi", vec!["a".to_string(), "b".to_string()])
        );
    }

    #[test]
    fn presets_keep_graphics_and_hud_but_not_texts() {
        let mut s = Settings {
            fog_off: true,
            map_look: "negative".into(),
            hud_style: "gold".into(),
            hud_title: "Title".into(),
            hud_timers: true,
            feed_joins: true,
            welcome_on: true,
            welcome_text: "Hi".into(),
            live: true,
            ..Default::default()
        };
        assert!(s.save_preset("Looks"));
        let preset = s.presets["Looks"].clone();
        assert!(preset.fog_off && preset.map_look == "negative" && preset.hud_timers && preset.feed_joins);
        s.apply_preset(&Preset::default());
        assert!(!s.fog_off && !s.hud_timers);
        assert!(
            s.welcome_on && s.live && s.welcome_text == "Hi",
            "announcements and live actions are not part of a preset"
        );
        s.apply_preset(&preset);
        assert!(s.fog_off && s.map_look == "negative" && s.hud_timers && s.feed_joins);
        assert_eq!(
            (s.hud_style.as_str(), s.hud_title.as_str()),
            ("gold", "Title"),
            "the title is not in a preset"
        );
        // A preset from before styles keeps the current style.
        s.apply_preset(&Preset { hud_timers: true, ..Preset::default() });
        assert_eq!(s.hud_style, "gold");
    }

    #[test]
    fn tunnel_address_is_validated() {
        let mut s = Settings {
            playit_address: " Some-Name.joinmc.link:12345 ".into(),
            use_playit: true,
            ..Default::default()
        };
        s.sanitize();
        assert_eq!(s.tunnel_address(), Some("some-name.joinmc.link:12345"));
        s.use_playit = false;
        assert_eq!(s.tunnel_address(), None);
        s.use_playit = true;
        s.playit_address = "not an address".into();
        s.sanitize();
        assert_eq!((s.playit_address.as_str(), s.use_playit, s.tunnel_address()), ("", false, None));
    }

    #[test]
    fn old_settings_files_still_load_and_new_fields_are_cleaned() {
        let dir = tempfile::tempdir().unwrap();
        // A file written before maps/mods/menu existed.
        fs::write(Settings::file(dir.path()), r#"{"port": 27030, "map": "zm_zod", "server_name": "Old"}"#)
            .unwrap();
        let s = Settings::load(dir.path());
        assert_eq!((s.port, s.menu, s.mod_id.as_str(), s.start_points), (27030, false, "", 0));
        assert!(s.scoreboard && s.any_script_option(), "the scoreboard is on by default");
        let mut off = s.clone();
        off.scoreboard = false;
        assert!(!off.any_script_option());
        off.rotation = vec!["zm_zod".into(), "zm_factory".into()];
        assert!(!off.reports_finished_games(), "the game rotates official maps itself");
        off.rotation = vec!["zm_town".into()];
        assert!(!off.reports_finished_games(), "one map is no rotation");
        off.rotation = vec!["zm_zod".into(), "zm_town".into()];
        assert!(
            off.reports_finished_games() && off.any_script_option(),
            "a Workshop rotation needs the game-over report"
        );
        assert_eq!(s.play_list(), vec!["zm_zod".to_string()]);
        s_rotation_check();

        fs::write(Settings::file(dir.path()), r#"{"map": " ZM_Town ", "menu_players": " Ali , BOB,, ", "start_points": 4000000000, "menu": true}"#).unwrap();
        let s = Settings::load(dir.path());
        assert_eq!(
            (s.map.as_str(), s.menu_players.as_str(), s.start_points),
            ("zm_town", "ali,bob", 10_000_000)
        );
        assert!(s.any_script_option());
    }
}
