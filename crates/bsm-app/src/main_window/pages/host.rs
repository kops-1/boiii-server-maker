//! Host tab: first steps, players, map, server details, rotation, saved
//! games and presets.

use super::Picker;
use crate::actions::Action;
use crate::i18n::{name, t, tf, tl, tlf};
use crate::theme::*;
use crate::widgets::*;
use crate::{icons, App, Tab};
use bsm_core::content::{self, Kind};
use bsm_core::saves::{self, Save};
use bsm_core::settings::Settings;
use bsm_core::steam::ServerTool;
use eframe::egui::{self, Color32, RichText, Rounding};

const ROTATION_HINT: &str = "Several maps one after another: when a game ends, the server loads the next \
    map, and starts again at the top after the last.";

const SEVERAL_WORKSHOP_MAPS: &str = "Several Workshop maps: joining players are only offered the download \
    of the map being played. They need the others already.";

const TOOL_ROTATES_HINT: &str = "This rotation has a Workshop map, so this program changes the map: when \
    a game ends it restarts the server on the next one. Players are dropped at the \
    change and rejoin with the same invite.";

const SAVES_HINT: &str = "Save from the mod menu in the game (Save / Load, slots 1-3), or let it save at \
    the start of every round. A save keeps the round, the power, and each player's points, weapons with \
    ammo, and perks. Doors, buildables and easter-egg progress are not saved.";

const START_HINT: &str = "After you sign in, this window opens and starts the server. If it was public when \
    the PC went off, it is public again.";

const MORE_PLAYERS_HINT: &str = "More than 4: a script on the server makes room, and players need no mod. \
    Players 5 to 8 look like one of the four characters, and see their points in a line of their own.";

const PICTURE_WIDTH: f32 = 304.0;

/// How a row of the rotation list should move.
enum RotationEdit {
    Up(usize),
    Down(usize),
    Remove(usize),
}

/// Session-only undo. A manual edit takes precedence over the shortcut.
#[derive(Default)]
pub(crate) struct GameNight {
    expanded: bool,
    tour: Option<Vec<String>>,
    coop: Option<[bool; 2]>,
    perks: Option<[bool; 2]>,
    hud: Option<[bool; 3]>,
    feed: Option<[bool; 3]>,
    loot: Option<[bool; 2]>,
    surprise: Option<MapPick>,
}

struct MapPick {
    previous: String,
    next: String,
    shift: usize,
    rotation: Vec<String>,
}

/// Remember the original mix of switches until the user edits one manually.
fn shortcut<const N: usize>(
    ui: &mut egui::Ui,
    icon: char,
    labels: [&str; 3],
    hint: &str,
    undo: &mut Option<[bool; N]>,
    switches: [&mut bool; N],
) {
    let current = switches.each_ref().map(|v| **v);
    let enabled = current == [true; N];
    if !enabled {
        *undo = None;
    }
    let label = if undo.is_some() {
        labels[1]
    } else if enabled {
        labels[2]
    } else {
        labels[0]
    };
    if button_if(ui, !enabled || undo.is_some(), icon, label).clicked() {
        let values = undo.take().unwrap_or_else(|| {
            *undo = Some(current);
            [true; N]
        });
        for (switch, value) in switches.into_iter().zip(values) {
            *switch = value;
        }
    }
    muted(ui, hint);
}

impl GameNight {
    fn active(s: &Settings) -> Vec<String> {
        [
            (s.rules.join_at_once && s.rules.catch_up, "Drop-in co-op"),
            (s.feed_joins && s.feed_downs && s.feed_powerups, "Team updates"),
            (s.hud_health && s.hud_timers && s.hud_round, "Survival HUD"),
            (s.rules.no_perk_limit && s.keep_perks, "Perk Party"),
            (s.double_points && s.rules.box_upgraded, "Bonus loot"),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, label)| tl(label))
        .collect()
    }

    fn sync(&mut self, s: &Settings) {
        if self.tour.as_ref().is_some_and(|t| t != &s.rotation || t.first() != Some(&s.map)) {
            self.tour = None;
        }
        if self
            .surprise
            .as_ref()
            .is_some_and(|p| p.next != s.map || p.rotation != s.rotation || !s.continue_save.is_empty())
        {
            self.surprise = None;
        }
    }

    fn toggle_tour(&mut self, s: &mut Settings, maps: &[content::Item]) -> bool {
        self.sync(s);
        if !s.continue_save.is_empty() {
            return false;
        }
        if self.tour.take().is_some() {
            s.rotation.clear();
        } else if s.rotation.is_empty() {
            let Some(tour) = content::three_map_tour(maps, &s.map) else { return false };
            s.rotation.clone_from(&tour);
            self.tour = Some(tour);
        } else {
            return false;
        }
        true
    }

    fn pick_map(&mut self, s: &mut Settings, next: String) {
        self.sync(s);
        let previous = s.map.clone();
        let shift = s.rotation.iter().position(|m| m == &next).unwrap_or(0);
        s.rotation.rotate_left(shift);
        s.map = next.clone();
        if self.tour.is_some() {
            self.tour = Some(s.rotation.clone());
        }
        self.surprise = Some(MapPick { previous, next, shift, rotation: s.rotation.clone() });
    }

    fn undo_map(&mut self, s: &mut Settings) {
        self.sync(s);
        if let Some(pick) = self.surprise.take() {
            s.rotation.rotate_right(pick.shift);
            s.map = pick.previous;
            if self.tour.is_some() {
                self.tour = Some(s.rotation.clone());
            }
        }
    }

    fn draw(&mut self, ui: &mut egui::Ui, s: &mut Settings, discovery: &crate::Discovery, idle: bool) {
        self.sync(s);
        let maps = &discovery.maps;
        let can_tour = s.rotation.is_empty()
            && maps.iter().any(|m| m.kind == Kind::OfficialMap && m.name == s.map)
            && maps.iter().filter(|m| m.kind == Kind::OfficialMap).take(3).count() == 3;
        card(ui, icons::STAR, "Game night", |ui| {
            ui.add_enabled_ui(idle, |ui| {
                // Fewer next to each other where the window or the words leave no room for three.
                let columns = columns_of(ui, 210.0).0.min(3);
                for first in (0..6).step_by(columns) {
                    ui.columns(columns, |cols| {
                        for (n, ui) in cols.iter_mut().enumerate().filter(|(n, _)| first + n < 6) {
                            self.cell(ui, first + n, s, discovery, can_tour);
                        }
                    });
                    ui.add_space(8.0);
                }
            });
        });
    }

    fn cell(
        &mut self,
        ui: &mut egui::Ui,
        number: usize,
        s: &mut Settings,
        discovery: &crate::Discovery,
        can_tour: bool,
    ) {
        match number {
            0 => self.tour_cell(ui, s, discovery, can_tour),
            1 => shortcut(
                ui,
                icons::FRIENDS,
                ["Drop-in co-op", "Undo drop-in co-op", "Drop-in co-op is on"],
                "Join immediately with catch-up points after round 2.",
                &mut self.coop,
                [&mut s.rules.join_at_once, &mut s.rules.catch_up],
            ),
            2 => shortcut(
                ui,
                icons::IN_GAME,
                ["Team updates", "Undo team updates", "Team updates are on"],
                "Show joins, downs and power-ups in the feed.",
                &mut self.feed,
                [&mut s.feed_joins, &mut s.feed_downs, &mut s.feed_powerups],
            ),
            3 => shortcut(
                ui,
                icons::GRAPHICS,
                ["Survival HUD", "Undo Survival HUD", "Survival HUD is on"],
                "Health, timers and round banners.",
                &mut self.hud,
                [&mut s.hud_health, &mut s.hud_timers, &mut s.hud_round],
            ),
            4 => shortcut(
                ui,
                icons::GAME,
                ["Perk Party", "Undo Perk Party", "Perk Party is on"],
                "Buy every perk and keep them when downed.",
                &mut self.perks,
                [&mut s.rules.no_perk_limit, &mut s.keep_perks],
            ),
            _ => shortcut(
                ui,
                icons::SCORES,
                ["Bonus loot", "Undo bonus loot", "Bonus loot is on"],
                "Double points and upgraded mystery box weapons.",
                &mut self.loot,
                [&mut s.double_points, &mut s.rules.box_upgraded],
            ),
        }
    }

    fn tour_cell(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Settings,
        discovery: &crate::Discovery,
        can_tour: bool,
    ) {
        let undo = self.tour.is_some();
        let label = if undo { "Undo tour" } else { "Three-map tour" };
        if button_if(ui, undo || can_tour, icons::ROTATION, label).clicked() {
            self.toggle_tour(s, &discovery.maps);
        }
        if let Some(tour) = &self.tour {
            let names = tour.iter().map(|map| discovery.map_title(map)).collect::<Vec<_>>();
            muted(ui, &names.join(" → "));
        } else if !s.rotation.is_empty() {
            muted(ui, "Your custom rotation is in use.");
        } else if !can_tour && !undo {
            muted(ui, "Choose an official map and install at least three official maps for a tour.");
        } else {
            muted(ui, "Two more official maps after this one. DLC may be needed.");
        }
    }
}

impl App {
    pub(crate) fn host_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if !self.settings.guide_done {
            self.guide_card(ui, actions);
        }
        if let Some(save) = self.resume_candidate() {
            card(ui, icons::CONTINUE, "Continue last game", |ui| {
                let title = self.discovery.map_title(&save.map);
                let players = save.players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
                ui.label(
                    RichText::new(tf(
                        "{} · Round {} · Slot {}",
                        &[&title, &save.round.to_string(), &save.slot],
                    ))
                    .strong(),
                );
                ui.label(line(&name(&players)));
                if button(ui, icons::PLAY, "Resume locally").clicked() {
                    actions.push(Action::ResumeLocal(save.clone()));
                }
            });
        }
        if self.running() || !self.banned.is_empty() {
            card(ui, icons::FRIENDS, "Players", |ui| self.players_card(ui, actions));
        }
        if self.settings.continue_save.is_empty() && self.discovered {
            let idle = self.busy.is_none() && self.pending_public.is_none();
            if !self.settings.show_all_tools {
                ui.add_enabled_ui(idle, |ui| {
                    let active = GameNight::active(&self.settings);
                    super::rules::host_modes(
                        ui,
                        &active,
                        &mut self.settings.rules,
                        &mut self.quick_play,
                        &mut self.game_night.expanded,
                    )
                });
            }
            if self.settings.show_all_tools || self.game_night.expanded {
                self.game_night.draw(ui, &mut self.settings, &self.discovery, idle);
            }
        }
        card(ui, icons::MAP, "Map", |ui| self.map_card(ui, ctx, actions));
        card(ui, icons::HOST, "Server", |ui| self.server_card(ui, actions));
        if self.settings.show_all_tools || !self.settings.rotation.is_empty() {
            self.rotation_card(ui, ctx);
        }
        card(ui, icons::SAVE, "Saved games", |ui| self.saves_card(ui, actions));
        if self.settings.show_all_tools || !self.settings.presets.is_empty() {
            card(ui, icons::PRESET, "Presets", |ui| self.presets_card(ui, actions));
        }
    }

    pub(crate) fn resume_candidate(&self) -> Option<&Save> {
        if !self.discovered
            || self.status.as_ref()?.state != bsm_core::server::State::Stopped
            || self.busy.is_some()
            || self.pending_public.is_some()
            || self.public.is_some()
            || self.left_out.iter().any(|o| o.part == bsm_core::left_out::Part::Menu)
        {
            return None;
        }
        let save = saves::latest(&self.saves, |map| self.discovery.maps.iter().any(|m| m.name == map))?;
        saves::compatible(&self.settings, save).then_some(save)
    }

    /// The way from a new PC to a game with friends, and how far it is done.
    fn guide_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        if !self.discovered {
            return;
        }
        let ready = self.discovery.ready;
        let map_there = self.discovery.maps.iter().any(|m| m.name == self.settings.map);
        let map = self.discovery.map_title(&self.settings.map);
        let running = self.running();
        let joined = !self.players.is_empty();
        let files = match self.discovery.tool {
            _ if self.discovery.server_files => "Setup gets what is still missing.",
            ServerTool::NotThere => "Free on Steam, about 5 GB. Needed once.",
            ServerTool::Installing => "Steam is not done yet. This window tells you when it is.",
            ServerTool::Installed => "Steam has them. Setup puts them in place.",
        };
        let files = if ready { "Free on Steam, about 5 GB. Needed once." } else { files };
        let steps = [
            (ready, "Go public gets the files", files.to_string()),
            (
                map_there,
                "Pick a map",
                if map_there { name(&map) } else { "Choose what you want to play.".into() },
            ),
            (running, "Start the server", "Start server for your home, Go public for the internet.".into()),
            (joined, "Join the game", "Find a listed server in BOIII or use the invite.".into()),
        ];
        let Some(current) = steps.iter().position(|(done, ..)| !done) else {
            // Nobody needs a list of things that are done.
            self.settings.guide_done = true;
            return;
        };
        let mut hide = false;
        card_with(
            ui,
            icons::STAR,
            "First steps",
            |ui| hide = button(ui, icons::CLOSE, "Hide").clicked(),
            |ui| {
                for (index, (done, title, hint)) in steps.iter().enumerate() {
                    let now = current == index;
                    let button = |ui: &mut egui::Ui| match index {
                        _ if !now => {}
                        0 if button(ui, icons::SETUP, "Open Setup").clicked() => {
                            actions.push(Action::GoTo(Tab::Setup));
                        }
                        1 if button(ui, icons::MAP, "Choose").clicked() => {
                            self.picker = Some(Picker::Map);
                        }
                        3 if button(ui, icons::COPY, "Copy invite").clicked() => {
                            actions.push(Action::CopyInvite);
                        }
                        _ => {}
                    };
                    split(ui, button, |ui| {
                        ui.set_min_height(34.0);
                        let (icon, color, words) = match (done, now) {
                            (true, _) => (icons::DONE, GOOD, "Done"),
                            (_, true) => (icons::CONTINUE, ACCENT, "Next"),
                            _ => (icons::TODO, MUTED, "Later"),
                        };
                        named(icon_label(ui, icon, "", 17.0, color), words);
                        let title = RichText::new(line(title)).size(15.0);
                        ui.label(if now { title.strong().color(Color32::WHITE) } else { title });
                        muted_beside(ui, hint);
                    });
                }
            },
        );
        if hide {
            self.settings.guide_done = true;
        }
    }

    fn map_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let current = self.discovery.maps.iter().find(|m| m.name == self.settings.map).cloned();
        let rotating = !self.settings.rotation.is_empty();
        ui.horizontal_top(|ui| {
            let map = self.settings.map.clone();
            let width = (ui.available_width() * 0.4).min(PICTURE_WIDTH);
            self.map_picture(ui, ctx, &map, egui::vec2(width, width * 9.0 / 16.0));
            ui.add_space(6.0);
            ui.vertical(|ui| {
                let title = self.discovery.map_title(&map);
                ui.add(
                    egui::Label::new(
                        RichText::new(line(&name(&title))).size(22.0).strong().color(Color32::WHITE),
                    )
                    .truncate(),
                );
                ui.horizontal(|ui| match &current {
                    Some(item) if item.kind == Kind::WorkshopMap => {
                        chip(ui, icons::MOD, "Workshop map", MUTED);
                        let hint =
                            "Friends need this map too. BOIII offers them the download when they join.";
                        if icon_button(ui, true, icons::OPEN, hint).clicked() {
                            actions.push(Action::OpenWorkshop(item.id.clone()));
                        }
                    }
                    Some(_) => match content::add_on(&map) {
                        Some(add_on) => {
                            chip(ui, icons::GAME, &tlf("DLC: {}", &[add_on]), MUTED)
                                .on_hover("An add-on of the game. Every player needs it from Steam.");
                        }
                        None => {
                            chip(ui, icons::GAME, "Official map", MUTED);
                        }
                    },
                    None if self.discovered => {
                        chip(ui, icons::WARNING, "Not on this PC", WARN);
                    }
                    None => {}
                });
                ui.add_space(4.0);
                if rotating {
                    muted(ui, "A rotation is set below. The server starts on its first map.");
                } else if button(ui, icons::SWAP, "Choose another map").clicked() {
                    self.picker = Some(Picker::Map);
                }
                self.game_night.sync(&self.settings);
                if self.settings.continue_save.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        let idle = self.busy.is_none() && self.pending_public.is_none();
                        if self.discovery.maps.len() > 1
                            && button_if(ui, idle, icons::STAR, "Surprise me").clicked()
                        {
                            let last = self.recap.as_ref().map(|r| r.map.as_str());
                            if let Some(next) =
                                content::surprise(&self.discovery.maps, &map, &self.settings.rotation, last)
                            {
                                self.game_night.pick_map(&mut self.settings, next);
                                self.toast(tlf(
                                    "Next map: {}",
                                    &[&self.discovery.map_title(&self.settings.map)],
                                ));
                            } else {
                                self.toast("No other eligible map is installed.");
                            }
                        }
                        if self.game_night.surprise.is_some()
                            && button_if(ui, idle, icons::REFRESH, "Undo map pick").clicked()
                        {
                            self.game_night.undo_map(&mut self.settings);
                            self.toast = None;
                        }
                    });
                }
                if self.discovery.maps.is_empty() && self.discovered {
                    let text = "No Zombies maps found. Is Black Ops III with Zombies installed?";
                    paragraph(ui, text, 14.0, WARN);
                }
                ui.add_space(4.0);
                if self.settings.show_all_tools
                    || !self.settings.mod_id.is_empty()
                    || !self.settings.script_mods.is_empty()
                {
                    let shown = self.workshop_mod_title().map(|title| name(&short(&title)));
                    let shown = shown.unwrap_or_else(|| "No Workshop mod".into());
                    if button(ui, icons::MOD, &shown).clicked() {
                        actions.push(Action::GoTo(Tab::Mods));
                    }
                    // Below, because a chip next to it does not wrap in a narrow window.
                    let scripts = self.settings.script_mods.len();
                    if scripts > 0 {
                        ui.horizontal(|ui| chip(ui, icons::DONE, &count(scripts, "script mod"), GOOD));
                    }
                }
            });
        });
    }

    fn server_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Grid::new("server").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
            label(ui, "Name");
            let name = egui::TextEdit::singleline(&mut self.settings.server_name).desired_width(360.0);
            field(ui, true, name, "Name of the server");
            ui.end_row();

            label(ui, "Password");
            ui.horizontal(|ui| {
                let password = egui::TextEdit::singleline(&mut self.settings.password)
                    .desired_width(220.0)
                    .hint_text(example("none: anyone can join"));
                field(ui, true, password, "Password");
                if icon_button(ui, true, icons::KEY, "Think of a password that is easy to type").clicked() {
                    actions.push(Action::NewPassword);
                }
            });
            ui.end_row();

            label(ui, "Room for");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for players in 1..=8u8 {
                    let selected = self.settings.max_players == players;
                    let color = if selected { Color32::WHITE } else { INK };
                    let number = RichText::new(players.to_string()).color(color);
                    let fill = if selected { ACCENT_BUTTON } else { FIELD };
                    let tile = egui::Button::new(number).fill(fill).min_size(egui::vec2(34.0, 30.0));
                    let tile = ui.add(tile);
                    let words = tlf("Room for {}", &[&count(players.into(), "player")]);
                    tile.widget_info(|| {
                        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, &words)
                    });
                    if tile.clicked() {
                        self.settings.max_players = players;
                    }
                }
                ui.add_space(4.0);
                muted(ui, "players");
            });
            ui.end_row();

            if self.settings.show_all_tools {
                label(ui, "UDP port");
                ui.horizontal(|ui| {
                    let port = egui::DragValue::new(&mut self.settings.port).range(1024..=65535).speed(1);
                    named(ui.add(port), "UDP port");
                    muted_beside(ui, "If another program has it, the server takes the next free one.");
                });
                ui.end_row();
            }
        });
        if self.settings.max_players > 4 {
            ui.add_space(2.0);
            muted(ui, MORE_PLAYERS_HINT);
        }
        if !self.settings.show_all_tools && !self.starts_with_windows {
            return;
        }
        ui.add_space(6.0);
        let mut on = self.starts_with_windows;
        switch_row(ui, &mut on, "Start with Windows", START_HINT);
        if on != self.starts_with_windows {
            actions.push(Action::StartWithWindows(on));
        }
    }

    fn rotation_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (mut add, mut clear) = (false, false);
        let set = !self.settings.rotation.is_empty();
        card_with(
            ui,
            icons::ROTATION,
            "Map rotation",
            |ui| {
                add = button(ui, icons::ADD, "Add maps").clicked();
                clear = set && button(ui, icons::CLOSE, "Clear").clicked();
            },
            |ui| {
                muted(ui, ROTATION_HINT);
                self.rotation_list(ui, ctx);
            },
        );
        if add {
            self.picker = Some(Picker::Rotation);
        }
        if clear {
            self.settings.rotation.clear();
        }
    }

    fn rotation_list(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut edit = None;
        let maps = self.settings.rotation.clone();
        for (i, map) in maps.iter().enumerate() {
            let title = self.discovery.map_title(map);
            let there = self.discovery.maps.iter().any(|m| m.name == *map);
            let buttons = |ui: &mut egui::Ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let mut press = |enabled: bool, icon: char, what: &str| {
                    named(icon_button(ui, enabled, icon, what), &format!("{}: {}", tl(what), name(&title)))
                        .clicked()
                };
                if press(true, icons::CLOSE, "Take it out") {
                    edit = Some(RotationEdit::Remove(i));
                }
                if press(i + 1 < maps.len(), icons::DOWN, "Later") {
                    edit = Some(RotationEdit::Down(i));
                }
                if press(i > 0, icons::UP, "Earlier") {
                    edit = Some(RotationEdit::Up(i));
                }
            };
            split(ui, buttons, |ui| {
                ui.set_height(40.0);
                ui.label(RichText::new(format!("{}.", i + 1)).color(MUTED));
                self.map_picture(ui, ctx, map, egui::vec2(64.0, 36.0));
                if !there && self.discovered {
                    chip(ui, icons::WARNING, "Not on this PC", WARN);
                }
                ui.add(egui::Label::new(line(&name(&title))).truncate());
            });
        }
        let rotation = &mut self.settings.rotation;
        match edit {
            Some(RotationEdit::Up(i)) => rotation.swap(i, i - 1),
            Some(RotationEdit::Down(i)) => rotation.swap(i, i + 1),
            Some(RotationEdit::Remove(i)) => {
                rotation.remove(i);
            }
            None => {}
        }
        // The server always starts on the first map of the rotation.
        if let Some(first) = self.settings.rotation.first() {
            self.settings.map = first.clone();
        }

        let is_workshop = |name: &&String| {
            self.discovery.maps.iter().any(|m| m.name == **name && m.kind == Kind::WorkshopMap)
        };
        let workshop_maps = self.settings.rotation.iter().filter(is_workshop).count();
        if workshop_maps > 1 {
            icon_label(ui, icons::WARNING, SEVERAL_WORKSHOP_MAPS, 13.5, WARN);
        }
        if self.settings.rotation.len() > 1 && workshop_maps > 0 {
            muted(ui, TOOL_ROTATES_HINT);
        }
    }

    fn saves_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        muted(ui, SAVES_HINT);
        let every = match self.settings.autosave_every {
            0 | 1 => tl("Autosave every round"),
            n => tlf("Autosave every {} rounds", &[&n.to_string()]),
        };
        let hint = "Saves to the slot \"auto\". More save options: In-game page.";
        switch_row(ui, &mut self.settings.autosave, &every, hint);
        if !self.settings.continue_save.is_empty() {
            ui.horizontal_wrapped(|ui| {
                let text = tlf("The next start continues from slot {}.", &[&self.settings.continue_save]);
                icon_label(ui, icons::CONTINUE, &text, 15.0, GOOD);
                let new = ui.small_button(t("New game instead"));
                if named(new, "New game instead").clicked() {
                    self.settings.continue_save.clear();
                }
            });
        }
        if self.saves.is_empty() {
            muted(ui, "No saved games yet.");
        }
        for save in self.saves.clone() {
            self.save_row(ui, &save, actions);
            ui.add_space(2.0);
        }
    }

    fn save_row(&self, ui: &mut egui::Ui, save: &Save, actions: &mut Vec<Action>) {
        inset(ui, |ui| {
            let slot = match save.slot.as_str() {
                "auto" => tl("Autosave"),
                "before" => tl("Before the last start"),
                number => tlf("Slot {}", &[number]),
            };
            let buttons = |ui: &mut egui::Ui| {
                let delete = icon_button(ui, true, icons::DELETE, "Delete this saved game");
                if named(delete, &tlf("Delete the saved game: {}", &[&slot])).clicked() {
                    actions.push(Action::DeleteSave(save.slot.clone()));
                }
                let chosen = self.settings.continue_save == save.slot;
                let label = if chosen { "Chosen" } else { "Continue" };
                let take = button_if(ui, !chosen, icons::CONTINUE, label);
                if named(take, &format!("{}: {slot}", tl(label))).clicked() {
                    actions.push(Action::ContinueSave(save.slot.clone()));
                }
                muted(ui, &saves::age_text(save.when));
            };
            split(ui, buttons, |ui| {
                ui.label(RichText::new(line(&slot)).strong().color(ACCENT));
                ui.label(RichText::new(tf("Round {}", &[&save.round.to_string()])).size(17.0).strong());
                if save.power {
                    muted(ui, "power on");
                }
                // Last, because it can be too long for the row.
                ui.add(egui::Label::new(line(&name(&self.discovery.map_title(&save.map)))).truncate());
            });
            for p in &save.players {
                let (weapons, perks) = (count(p.weapons.len(), "weapon"), count(p.perks, "perk"));
                let points = p.points.to_string();
                muted(ui, &tlf("{}   {} points   {}   {}", &[&p.name, &points, &weapons, &perks]));
            }
        });
    }

    fn presets_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        muted(ui, "A preset remembers the map, the rotation, the mods, the game rules and the cheats.");
        ui.horizontal(|ui| {
            let name = egui::TextEdit::singleline(&mut self.preset_name)
                .desired_width(260.0)
                .hint_text(example("Name for the current choices"));
            let name = field(ui, true, name, "Name for the new preset");
            let enter = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if button(ui, icons::SAVE, "Save as preset").clicked() || enter {
                actions.push(Action::SavePreset);
            }
        });
        let current = self.settings.to_preset();
        for (title, preset) in &self.settings.presets {
            egui::Frame::none()
                .fill(WELL)
                .rounding(Rounding::same(10.0))
                .inner_margin(egui::Margin::symmetric(14.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let buttons = |ui: &mut egui::Ui| {
                        let delete = icon_button(ui, true, icons::DELETE, "Delete this preset");
                        if named(delete, &tlf("Delete the preset {}", &[title])).clicked() {
                            actions.push(Action::DeletePreset(title.clone()));
                        }
                        let used = *preset == current;
                        let label = if used { "In use" } else { "Use" };
                        let take = button_if(ui, !used, icons::DONE, label);
                        if named(take, &tlf("{}: the preset {}", &[label, title])).clicked() {
                            actions.push(Action::LoadPreset(title.clone()));
                        }
                    };
                    split(ui, buttons, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(line(&name(&short(title)))).strong()).truncate(),
                        );
                        if !preset.script_mods.is_empty() {
                            muted(ui, &count(preset.script_mods.len(), "script mod"));
                        }
                        muted_short(ui, &name(&self.discovery.map_title(&preset.map)));
                    });
                });
        }
    }
}

#[cfg(test)]
mod night_tests {
    use super::*;

    #[test]
    fn gui_click_tour_and_coop_then_undo_independently() {
        let _en = crate::i18n::in_language("en");
        let mut s = Settings { map: "a".into(), ..Default::default() };
        s.rules.join_at_once = true;
        s.rules.catch_up = false;
        let original = s.clone();
        let mut night = GameNight::default();
        let mut d = crate::Discovery::default();
        for name in ["a", "b", "c"] {
            d.maps.push(content::Item {
                kind: Kind::OfficialMap,
                name: name.into(),
                title: name.into(),
                id: String::new(),
                path: Default::default(),
            });
        }
        click_button("Three-map tour", |ui| night.draw(ui, &mut s, &d, false));
        assert_eq!(s, original);
        click_button("Three-map tour", |ui| night.draw(ui, &mut s, &d, true));
        assert_eq!(s.rotation.len(), 3);
        assert_eq!(s.rotation[0], "a");
        click_button("Drop-in co-op", |ui| night.draw(ui, &mut s, &d, true));
        assert!(s.rules.join_at_once && s.rules.catch_up);
        click_button("Undo tour", |ui| night.draw(ui, &mut s, &d, true));
        assert!(s.rotation.is_empty() && s.rules.catch_up);
        click_button("Undo drop-in co-op", |ui| night.draw(ui, &mut s, &d, true));
        assert_eq!(s, original);
    }

    #[test]
    fn undo_random_map_restores_tour_order_and_respects_manual_edits() {
        let mut s = Settings {
            map: "a".into(),
            rotation: vec!["a".into(), "b".into(), "c".into()],
            ..Default::default()
        };
        let mut night = GameNight { tour: Some(s.rotation.clone()), ..Default::default() };
        let original = s.clone();
        night.pick_map(&mut s, "b".into());
        assert_eq!(s.rotation, ["b", "c", "a"]);
        night.undo_map(&mut s);
        assert_eq!(s, original);
        assert_eq!(night.tour.as_ref(), Some(&s.rotation));
        night.pick_map(&mut s, "c".into());
        s.rotation.pop();
        night.undo_map(&mut s);
        assert_eq!(s.rotation, ["c", "a"]);
        assert!(night.tour.is_none());
    }

    #[test]
    fn gui_shortcuts_restore_partial_settings_and_leave_unrelated_changes() {
        let _en = crate::i18n::in_language("en");
        let d = crate::Discovery::default();
        let mut s = Settings { hud_health: true, ..Default::default() };
        s.rules.join_at_once = true;
        s.rules.catch_up = false;
        let mut original = s.clone();
        let mut night = GameNight::default();
        for label in ["Drop-in co-op", "Survival HUD", "Perk Party", "Team updates", "Bonus loot"] {
            click_button(label, |ui| night.draw(ui, &mut s, &d, true));
        }
        assert!(s.rules.join_at_once && s.rules.catch_up && s.keep_perks && s.rules.no_perk_limit);
        assert!(s.hud_health && s.hud_timers && s.hud_round);
        assert!(s.feed_joins && s.feed_downs && s.feed_powerups);
        assert!(s.double_points && s.rules.box_upgraded);
        assert_eq!(
            GameNight::active(&s),
            ["Drop-in co-op", "Team updates", "Survival HUD", "Perk Party", "Bonus loot"]
        );
        s.rules.start_round = 15;
        original.rules.start_round = 15;
        for label in [
            "Undo Survival HUD",
            "Undo team updates",
            "Undo drop-in co-op",
            "Undo bonus loot",
            "Undo Perk Party",
        ] {
            click_button(label, |ui| night.draw(ui, &mut s, &d, true));
        }
        assert_eq!(s, original);
        assert!(GameNight::active(&s).is_empty());
    }

    #[test]
    fn a_manually_changed_tour_and_a_save_are_protected() {
        let mut s = Settings {
            map: "a".into(),
            rotation: vec!["a".into(), "c".into(), "b".into()],
            ..Settings::default()
        };
        let mut night =
            GameNight { tour: Some(vec!["a".into(), "b".into(), "c".into()]), ..Default::default() };
        assert!(!night.toggle_tour(&mut s, &[]));
        assert_eq!(s.rotation, ["a", "c", "b"]);
        night.tour = Some(s.rotation.clone());
        s.continue_save = "auto".into();
        assert!(!night.toggle_tour(&mut s, &[]));
        assert_eq!(s.rotation.len(), 3);
        s.continue_save.clear();
        assert!(night.toggle_tour(&mut s, &[]));
        assert!(s.rotation.is_empty());
        assert_eq!(s.map, "a");
    }
}
