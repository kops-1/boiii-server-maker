//! The parts of the window that are always visible (sidebar and status
//! header), plus one module per tab.

use crate::actions::Action;
use crate::i18n::{self, t, tf, tl, tlf};
use crate::shell::open_url;
use crate::theme::*;
use crate::widgets::*;
use crate::{icons, App, Tab, ICON_PNG};
use bsm_core::left_out::{self, Cause, LeftOut, Part};
use bsm_core::server::{Culprit, How, State};
use bsm_core::{update, VERSION};
use eframe::egui::{self, Color32, RichText, Rounding, Stroke};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod automation;
mod cheats;
mod friends;
mod graphics;
mod host;
pub(crate) use host::GameNight;
mod hud_style;
mod ingame;
mod log;
mod maps;
mod mods;
mod players;
mod rules;
pub(crate) use rules::QuickPlay;
mod scores;
mod setup;

pub use maps::Picker;

const GO_PUBLIC_HINT: &str =
    "Starts the server and opens it to the internet, so people outside your home can \
    join. Windows may ask for firewall permission.";

/// The pages in the order of the sidebar. The gap keeps the ones about the
/// game apart from the ones about the server.
const TABS: [(Tab, char, &str, &str); 11] = [
    (Tab::Host, icons::HOST, "Host", "Map, players, server name, rotation, saved games"),
    (Tab::Rules, icons::TUNE, "Game rules", "Weapon sets, mystery box, comforts for the players"),
    (Tab::Mods, icons::MOD, "Mods", "Script mods for everybody, and one Workshop mod"),
    (Tab::Cheats, icons::CHEATS, "Mod menu", "The menu in the game, and cheats for every player"),
    (Tab::Graphics, icons::GRAPHICS, "Graphics", "How the map looks for every player"),
    (Tab::InGame, icons::IN_GAME, "In-game", "On-screen info, messages, save options, live actions"),
    (Tab::Friends, icons::FRIENDS, "Friends", "Invite people, and check whether they can get in"),
    (Tab::Automation, icons::AUTOMATION, "Automation", "Restarts, messages, Discord"),
    (Tab::Scores, icons::SCORES, "Scores", "Best games and best players"),
    (Tab::Setup, icons::SETUP, "Setup", "Files, folders, repair"),
    (Tab::Log, icons::LOG, "Log", "What happened, and the server console"),
];
fn basic_tab(tab: Tab) -> bool {
    matches!(tab, Tab::Host | Tab::Rules | Tab::Friends | Tab::Scores | Tab::Setup)
}

const GAP_BEFORE: [Tab; 2] = [Tab::Friends, Tab::Setup];

const HEADER_HEIGHT: f32 = 142.0;
const HEADER_MARGIN: egui::Vec2 = egui::vec2(18.0, 13.0);

/// What the header says about the server: one word, its colour and icon.
struct StatusLine {
    color: Color32,
    icon: char,
    headline: &'static str,
}

/// `2 h 5 min`, for how long the server has been running.
fn duration_text(seconds: u64) -> String {
    let minutes = seconds / 60;
    match (minutes / (24 * 60), minutes / 60 % 24, minutes % 60) {
        (0, 0, m) => tlf("{} min", &[&m.to_string()]),
        (0, h, m) => tlf("{} h {} min", &[&h.to_string(), &m.to_string()]),
        (d, h, _) => tlf("{} d {} h", &[&d.to_string(), &h.to_string()]),
    }
}

fn memory_text(bytes: u64) -> String {
    match bytes / (1024 * 1024) {
        mb @ ..=999 => format!("{mb} MB"),
        mb => format!("{:.1} GB", mb as f64 / 1024.0),
    }
}

impl App {
    pub(crate) fn sidebar(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::none().fill(SIDE).inner_margin(egui::Margin::same(14.0));
        egui::SidePanel::left("nav").exact_width(200.0).resizable(false).frame(frame).show(ctx, |ui| {
            if self.dialog.is_some() || self.picker.is_some() {
                ui.disable();
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let icon = egui::Image::from_bytes("bytes://window-icon.png", ICON_PNG);
                ui.add(icon.fit_to_exact_size(egui::vec2(40.0, 40.0)).rounding(Rounding::same(8.0)));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new("Boiii").size(21.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new(t("Server Maker")).size(14.0).color(MUTED));
                });
            });
            ui.add_space(14.0);

            ui.spacing_mut().item_spacing.y = 3.0;
            // What is at the bottom comes last, and has its room set aside.
            let bottom = ui.id().with("bottom");
            let taken: f32 = ui.data(|d| d.get_temp(bottom)).unwrap_or(60.0);
            let pages = egui::ScrollArea::vertical().max_height(ui.available_height() - taken - 6.0);
            // Dragging would make it a stop for the Tab key.
            pages.drag_to_scroll(false).show(ui, |ui| self.nav_entries(ui, ctx));

            let below = ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.label(RichText::new(tf("Version {}", &[VERSION])).color(MUTED).size(12.5));
                // The window's language; takes effect at once.
                ui.horizontal(|ui| {
                    for (code, name) in i18n::LANGUAGES {
                        let label = i18n::shape::visual(name);
                        let shown = ui.selectable_value(&mut self.settings.language, code.to_string(), label);
                        named(shown, &format!("Language: {name}"));
                    }
                });
                if let Some(version) = &self.update {
                    let out = button(ui, icons::DOWNLOAD, &format!("{version} is out"));
                    if out.on_hover(&tlf("Opens its page. {}", &[update::HOW])).clicked() {
                        open_url(&update::page());
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(bottom, below.response.rect.height()));
        });
    }

    fn nav_entries(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Chosen with the keyboard, the page may be out of sight in the list.
        let open = ui.id().with("open");
        let now = Some(self.tab);
        let before = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default(open), now));
        for (number, (tab, icon, label, hint)) in TABS.into_iter().enumerate() {
            // Keep a page reached via a shortcut or an error link visible.
            if !self.settings.show_all_tools
                && !basic_tab(tab)
                && self.tab != tab
                && !(tab == Tab::Mods && !self.script_errors.is_empty())
            {
                continue;
            }
            if GAP_BEFORE.contains(&tab) {
                ui.add_space(12.0);
            }
            let hint = match number + 1 {
                key @ ..=9 => format!("{} (Ctrl+{key})", tl(hint)),
                _ => hint.to_string(),
            };
            let entry = self.nav_entry(ui, tab, icon, label);
            if before != now && now == Some(tab) {
                entry.scroll_to_me(None);
            }
            if entry.on_hover(&hint).clicked() {
                self.go_to(ctx, tab);
            }
        }

        ui.add_space(10.0);
        let label = if self.settings.show_all_tools { "Simple view" } else { "Show all tools" };
        if button(ui, icons::TUNE, label).clicked() {
            self.settings.show_all_tools = !self.settings.show_all_tools;
            if !self.settings.show_all_tools && !basic_tab(self.tab) {
                self.go_to(ctx, Tab::Host);
            }
        }
        follow_focus(ui);
    }

    fn nav_entry(&self, ui: &mut egui::Ui, tab: Tab, icon: char, label: &str) -> egui::Response {
        let selected = self.tab == tab;
        let size = egui::vec2(ui.available_width(), 34.0);
        let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                tl(label),
            )
        });
        let fill = match (selected, response.hovered() || response.has_focus()) {
            (true, _) => HIGHLIGHT,
            (_, true) => CARD,
            _ => Color32::TRANSPARENT,
        };
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(8.0), fill);
        if response.has_focus() {
            painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, INK));
        }
        let middle = rect.center().y;
        if selected {
            let bar =
                egui::Rect::from_center_size(egui::pos2(rect.left() + 2.0, middle), egui::vec2(3.0, 18.0));
            painter.rect_filled(bar, Rounding::same(2.0), ACCENT);
        }
        let color = if selected { Color32::WHITE } else { INK };
        paint_icon(
            ui,
            egui::pos2(rect.left() + 22.0, middle),
            icon,
            20.0,
            if selected { ACCENT } else { MUTED },
        );
        let at = egui::pos2(rect.left() + 42.0, middle);
        painter.text(at, egui::Align2::LEFT_CENTER, t(label), egui::FontId::proportional(15.5), color);

        // A mark on the pages where something waits.
        let mark = match tab {
            Tab::Setup if self.discovered && !self.discovery.ready => {
                Some((String::new(), WARN, "not ready yet".to_string()))
            }
            Tab::Mods if !self.script_errors.is_empty() => {
                Some((String::new(), BAD, "a script has a mistake".to_string()))
            }
            Tab::Host if !self.players.is_empty() => {
                let playing = self.players.len();
                Some((playing.to_string(), GOOD, count(playing, "player")))
            }
            _ => None,
        };
        if let Some((text, color, words)) = mark {
            response = named(response, &format!("{}, {}", tl(label), tl(&words)));
            let at = rect.right_center() - egui::vec2(16.0, 0.0);
            if text.is_empty() {
                painter.circle_filled(at, 4.5, color);
            } else {
                painter.circle_filled(at, 9.5, color.gamma_multiply(0.25));
                painter.text(at, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(12.5), color);
            }
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    pub(crate) fn go_to(&mut self, ctx: &egui::Context, tab: Tab) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        if tab == Tab::Setup {
            self.refresh(ctx);
        }
    }

    /// Ctrl+1 to Ctrl+9 for the pages, F5 to look at the PC again.
    pub(crate) fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::Key::*;
        if self.dialog.is_some() || self.picker.is_some() {
            return;
        }
        let keys = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9];
        for (key, (tab, ..)) in keys.into_iter().zip(TABS) {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, key)) {
                self.go_to(ctx, tab);
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, F5)) {
            self.refresh(ctx);
        }
    }

    fn status_line(&self) -> StatusLine {
        use bsm_core::netcheck::Listing;
        let line = |color, icon, headline| StatusLine { color, icon, headline };
        if let Some(culprit) = self.culprit() {
            return line(BAD, icons::ERROR, if culprit.how == How::Crash { "Crashed" } else { "No map" });
        }
        match self.status.as_ref().map(|s| s.state) {
            None => line(MUTED, icons::CLOCK, "Checking"),
            Some(State::Running)
                if self.friend_code().is_some()
                    && !self.open_to_internet().is_some_and(|o| o.discover && self.settings.listed) =>
            {
                line(GOOD, icons::PUBLIC, "For friends")
            }
            Some(State::Running)
                if self
                    .open_to_internet()
                    .is_some_and(|o| o.friend_code().is_some() && !(o.discover && self.settings.listed)) =>
            {
                line(WARN, icons::CLOCK, "Waiting for BOIII")
            }
            Some(State::Running) if self.open_to_internet().is_some() => {
                if self.settings.tunnel_address().is_some() || !self.settings.listed {
                    return line(GOOD, icons::PUBLIC, "Unlisted");
                }
                match self.listing.state {
                    Some(Listing::Listed) => line(GOOD, icons::PUBLIC, "Listed"),
                    Some(Listing::Missing) => line(WARN, icons::CLOCK, "Not listed yet"),
                    Some(Listing::NoReply) => line(WARN, icons::CLOCK, "No query reply"),
                    Some(Listing::Unverified) => line(WARN, icons::CLOCK, "List unverified"),
                    Some(Listing::Unavailable) => line(WARN, icons::CLOCK, "List unavailable"),
                    None => line(WARN, icons::CLOCK, "Checking list"),
                }
            }
            Some(State::Running) => line(GOOD, icons::DONE, "Running"),
            Some(State::Starting) => line(WARN, icons::CLOCK, "Starting"),
            Some(State::Stopped) => line(MUTED, icons::STOP, "Stopped"),
        }
    }

    /// The card at the top: the map's picture, the server's name and state,
    /// and the main buttons.
    pub(crate) fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, actions: &mut Vec<Action>) {
        let status = self.status_line();
        let playing = self.status.as_ref().filter(|_| self.running()).and_then(|s| s.info.get("mapname"));
        let map = playing.cloned().unwrap_or_else(|| self.settings.map.clone());

        let show_notice = self.open_to_internet().is_none() && self.busy.is_none();
        // As high as its content was in the last frame: in a narrow window text
        // and buttons take more lines.
        let known = egui::Id::new("header height");
        let height: f32 = ctx.data(|d| d.get_temp(known)).unwrap_or(HEADER_HEIGHT);
        let size = egui::vec2(ui.available_width(), height.max(HEADER_HEIGHT));
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let rounding = Rounding::same(12.0);
        ui.painter().rect_filled(rect, rounding, CARD);
        // The picture lies at the right end and fades into the card.
        let mut place = rect;
        place.min.x = rect.max.x - (rect.width() * 0.55).min(430.0);
        let corners = Rounding { nw: 0.0, sw: 0.0, ..rounding };
        if self.paint_map(ui, ctx, place, &map, corners) {
            fade(ui, place);
        }
        ui.painter().rect_stroke(rect, rounding, Stroke::new(1.0_f32, LINE.gamma_multiply(0.45)));

        let inner = rect.shrink2(HEADER_MARGIN);
        // Not `allocate`: the card has its place already.
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        let ui = &mut ui;
        ui.spacing_mut().item_spacing.y = 8.0;
        // The server's name, as players see it in the server list.
        let name = self.settings.server_name.trim();
        let name = if name.is_empty() { t("Unnamed server") } else { line(&i18n::name(name)) };
        ui.add(egui::Label::new(RichText::new(name).size(24.0).strong().color(Color32::WHITE)).truncate());
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(26.0);
            ui.spacing_mut().item_spacing.x = 7.0;
            let state = chip_with_text(ui, status.icon, status.headline, status.color).inner;
            announced(state, &format!("Server: {}", status.headline));
            self.header_facts(ui, &map);
        });
        ui.horizontal_wrapped(|ui| self.header_buttons(ui, actions));
        if show_notice {
            muted(
                ui,
                if self.pending_public.is_some() {
                    "Waiting for Steam. Hosting will start automatically when the download finishes."
                } else if bsm_core::gateway::automatic(&self.settings, &bsm_core::paths::data_dir()) {
                    "Go public uses a community gateway. Its operator can see player addresses and game traffic. Keep BSM open."
                } else if self.settings.use_gateway {
                    "Go public uses your paired gateway. Keep BSM open."
                } else {
                    "Go public gets missing files (about 5 GB), requests firewall and router access and shares your address. Anyone can join a listed server without a password. If blocked, only a friend code may be available."
                },
            );
        }
        let needed = ui.min_rect().height() + 2.0 * HEADER_MARGIN.y;
        if (needed - height).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(known, needed));
            ctx.request_repaint();
        }
    }

    /// What is going on, or the most important numbers.
    fn header_facts(&self, ui: &mut egui::Ui, map: &str) {
        if let Some(job) = &self.busy {
            // The newest line of the log says how far it is.
            let newest = self.log.last().map(|l| l.trim().trim_start_matches("... "));
            let text = match newest.filter(|line| !line.is_empty() && !line.starts_with("---")) {
                // The log is in English, so the whole reads from the left.
                Some(line) => format!("{}: {line}", t(job)),
                None => line(&format!("{}...", tl(job))),
            };
            spinner(ui, 18.0);
            ui.add(egui::Label::new(RichText::new(text).color(INK).size(14.0)).truncate());
            return;
        }
        let Some(status) = &self.status else { return };
        if let Some(culprit) = &status.stopped_by {
            let text = match culprit.how {
                How::Crash => "The server crashed. Nobody can join.",
                How::Mistake => "A mistake in a script ended the map. Nobody can join.",
                How::GameError { .. } => "The game ended the map. Nobody can join.",
            };
            ui.add(egui::Label::new(RichText::new(line(text)).color(INK).size(14.0)).truncate());
            return;
        }
        match status.state {
            State::Running => {
                let info = |key: &str| status.info.get(key).cloned().unwrap_or_else(|| "?".into());
                chip(ui, icons::MAP, &i18n::name(&short(&self.discovery.map_title(map))), INK);
                let players = tlf("{} of {}", &[&info("clients"), &info("sv_maxclients")]);
                chip(ui, icons::PERSON, &players, INK).on_hover("Players in the game");
                if let Some(vitals) = &self.vitals {
                    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                    let up = duration_text(now.saturating_sub(vitals.started));
                    chip(ui, icons::CLOCK, &up, INK).on_hover("Running since the last start");
                    let memory = memory_text(vitals.memory);
                    chip(ui, icons::MEMORY, &memory, INK).on_hover("Memory the server uses");
                }
            }
            State::Starting => {
                let text = match self.loading_for().as_secs() / 60 {
                    0 => "Loading the map. This takes up to a minute.".to_string(),
                    1 => "Loading the map, for a minute now.".into(),
                    n => format!("Loading the map, for {n} minutes now."),
                };
                ui.add(egui::Label::new(RichText::new(line(&text)).color(INK).size(14.0)).truncate());
            }
            State::Stopped => {
                chip(ui, icons::MAP, &i18n::name(&short(&self.discovery.map_title(map))), INK);
                if self.settings.rotation.len() > 1 {
                    let text = format!("{} maps", self.settings.rotation.len());
                    chip(ui, icons::ROTATION, &text, INK).on_hover("Map rotation");
                }
                let room = format!("up to {}", self.settings.max_players);
                chip(ui, icons::PERSON, &room, INK).on_hover("Room for players");
                if !self.settings.password.is_empty() {
                    chip(ui, icons::KEY, "password", INK).on_hover("Players need the password");
                }
            }
        }
    }

    fn header_buttons(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let idle = self.busy.is_none();
        ui.spacing_mut().item_spacing.x = 8.0;
        let mut push = |clicked: bool, action: Action| {
            if clicked {
                actions.push(action);
            }
        };
        if self.running() || self.retrying {
            push(big_button(ui, icons::STOP, "Stop server", BAD_BUTTON, idle).clicked(), Action::Stop);
        } else {
            push(big_button(ui, icons::PLAY, "Start server", GOOD_BUTTON, idle).clicked(), Action::Start);
        }
        if self.open_to_internet().is_none() {
            if self.pending_public.is_some() {
                push(button(ui, icons::STOP, "Cancel public start").clicked(), Action::CancelPublic);
            } else {
                let go = big_button(ui, icons::PUBLIC, "Go public", ACCENT_BUTTON, idle && self.discovered);
                push(go.on_hover(GO_PUBLIC_HINT).clicked(), Action::HostPublic);
            }
        }
        if !self.settings.show_all_tools && !self.running() {
            return;
        }
        let play = big_button(ui, icons::GAME, "Play", FIELD, idle);
        push(play.on_hover("Starts the game on this PC, ready to join your server").clicked(), Action::Play);
        let copy = big_button(ui, icons::COPY, "Copy invite", FIELD, true);
        push(copy.on_hover("The command friends paste into the game").clicked(), Action::CopyInvite);
        let star = egui::Button::new(with_icon(icons::STAR, "", 15.5, GOLD)).fill(FIELD);
        let star = ui.add(star.min_size(egui::vec2(38.0, 38.0)));
        let hint = "Add this server to the Favorites list in the game on this PC";
        push(named(star, hint).on_hover(hint).clicked(), Action::Favorite);
    }

    /// What ended the map, if that is why there is none.
    fn culprit(&self) -> Option<&Culprit> {
        self.status.as_ref()?.stopped_by.as_ref()
    }

    /// Says what ended the map, with the way out of it.
    fn culprit_notice(&self, ui: &mut egui::Ui, culprit: &Culprit, actions: &mut Vec<Action>) {
        // Without what was switched off by hand meanwhile.
        let parts = culprit.way_out(&self.left_out, &self.settings);
        let label = match (&culprit.part, culprit.how) {
            (Some(Part::ScriptMod(_)), How::Mistake) => "Switch it off and restart",
            (Some(_), _) => "Leave it out and restart",
            (None, _) => "Restart without extras",
        };
        let hint = format!(
            "Without {}. Your settings stay as they are, and \"Use it again\" brings it back.",
            left_out::names(&parts)
        );
        let text = match (culprit.how, culprit.error.file.is_empty()) {
            (How::Mistake | How::GameError { .. }, _) => culprit.explain(),
            (How::Crash, true) => {
                "The server crashed, and BOIII does not say in which script. The Log page has the \
                             details."
                    .into()
            }
            (How::Crash, false) => format!(
                "The server crashed while {} was running. The Log page has the details.",
                culprit.whose()
            ),
        };
        notice(ui, icons::ERROR, &text, BAD, |ui| {
            let idle = self.busy.is_none();
            if !parts.is_empty() {
                let without = button_if(ui, idle, icons::RESTART, label);
                let mistake = culprit.how == How::Mistake;
                let without = if mistake { without } else { without.on_hover(&hint) };
                if without.clicked() {
                    let why = culprit.error.describe();
                    actions.push(Action::RestartWithout(parts, why, culprit.cause()));
                }
            }
            if culprit.how == (How::GameError { files: true })
                && button_if(ui, idle, icons::REPAIR, "Repair files").clicked()
            {
                actions.push(Action::Repair);
            }
            // A crash may have been the only one.
            let again = culprit.how == How::Crash || culprit.part.is_none();
            if again && button_if(ui, idle, icons::RESTART, "Restart").clicked() {
                actions.push(Action::Restart);
            }
        });
    }

    /// Windows asks at the first start, and its question is easily waved away.
    /// Go public takes care of the firewall by itself.
    fn firewall_notice(&self, ui: &mut egui::Ui) {
        let starting = self.status.as_ref().is_some_and(|s| s.state == State::Starting);
        let at_home = self.open_to_internet().is_none() && self.busy.as_deref() != Some("Go public");
        if starting && at_home && !self.settings.guide_done {
            let text = "If Windows asks whether boiii.exe may use the network, choose Allow. Otherwise \
                        nobody else can join.";
            notice(ui, icons::SHIELD, text, WARN, |_| {});
        }
    }

    /// How long the server has been without a map, as far as this window saw it.
    fn loading_for(&self) -> Duration {
        self.seen.map(|seen| seen.silent.elapsed()).unwrap_or_default()
    }

    /// Says why the map may never come up, or that the server is gone, although
    /// no error says so.
    fn trouble_notice(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        // Not for a server that this window never saw: the PC may have been
        // switched off with it.
        let (Some(status), Some(seen)) = (&self.status, self.seen) else { return };
        let Some(text) = seen.trouble(status, Instant::now()) else { return };
        let (icon, color, again) = match status.state {
            State::Stopped => (icons::ERROR, BAD, "Start again"),
            _ => (icons::WARNING, WARN, "Restart"),
        };
        notice(ui, icon, &text, color, |ui| {
            let idle = self.busy.is_none();
            let hint = "Stops the server and looks for damaged and missing files.";
            if button_if(ui, idle, icons::REPAIR, "Repair files").on_hover(hint).clicked() {
                actions.push(Action::Repair);
            }
            if button_if(ui, idle, icons::RESTART, again).clicked() {
                actions.push(Action::Restart);
            }
        });
    }

    /// Names what the server goes without, because it ended the map before.
    fn left_out_notice(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let names = self.left_out.iter().map(LeftOut::what).collect::<Vec<_>>().join(", ");
        let has = |cause: Cause| self.left_out.iter().any(|out| out.cause == cause);
        let why = match () {
            _ if has(Cause::Suspicion) => "the server did not stay up",
            _ if has(Cause::Crash) => "the server crashed",
            _ => "a mistake ended the map",
        };
        let text = format!("Left out, because {why}: {names}. Everything else runs.");
        let label = if self.running() { "Use it again and restart" } else { "Use it again" };
        let mistakes = self.left_out.iter().map(|out| out.why.as_str()).collect::<Vec<_>>().join("\n");
        let hint = format!(
            "{mistakes}\n\nFor when it was mended, or for another map. If it ends the map again, this \
             window says so."
        );
        notice(ui, icons::WARNING, &text, WARN, |ui| {
            if button_if(ui, self.busy.is_none(), icons::RESTART, label).on_hover(&hint).clicked() {
                actions.push(Action::UseAgain);
            }
        });
    }

    /// Names the Workshop map or mod that is out of date.
    /// The provider has given out another address.
    fn old_invite_notice(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let (Some(old), Some(open)) = (&self.old_invite, self.open_to_internet()) else { return };
        let text = "Your internet address has changed, and the invite you sent leads nowhere now. Send your \
                    friends the new one.";
        notice(ui, icons::MAIL, text, WARN, |ui| {
            let hint = format!("Before: {old}. Now: {}.", open.address);
            if button(ui, icons::COPY, "Copy new invite").on_hover(&hint).clicked() {
                actions.push(Action::CopyInvite);
            }
        });
    }

    /// Friends do not know why they were dropped, and wait for a word.
    fn mended_notice(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Some(mended) = &self.mended else { return };
        notice(ui, icons::RESTART, &mended.explain(), WARN, |ui| {
            if button(ui, icons::DONE, "OK").clicked() {
                actions.push(Action::MendedRead);
            }
        });
    }

    fn newer_notice(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        // One is enough at a time; those that only need a restart come first.
        let here = self.newer.iter().find(|newer| newer.here);
        let Some(newer) = here.or(self.newer.first()) else { return };
        let mut text = newer.explain();
        if newer.here {
            text.push_str(" That happens by itself when nobody is playing.");
        }
        notice(ui, icons::DOWNLOAD, &text, WARN, |ui| {
            if newer.here {
                if button_if(ui, self.busy.is_none(), icons::RESTART, "Restart now").clicked() {
                    actions.push(Action::Restart);
                }
                return;
            }
            let hint = "Steam updates it while it runs. If nothing is listed there, open the map's page \
                        in the Workshop, unsubscribe and subscribe again.";
            if button(ui, icons::DOWNLOAD, "Steam's downloads").on_hover(hint).clicked() {
                actions.push(Action::OpenUrl("steam://open/downloads".into()));
            }
        });
    }

    /// Says what a restart of the server would mend: a map that ended, parts
    /// that are left out, or settings that it does not follow yet.
    pub(crate) fn restart_notice(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        if let Some(culprit) = self.culprit() {
            return self.culprit_notice(ui, culprit, actions);
        }
        self.firewall_notice(ui);
        self.trouble_notice(ui, actions);
        if !self.left_out.is_empty() {
            self.left_out_notice(ui, actions);
        }
        if self.running() {
            self.mended_notice(ui, actions);
            self.old_invite_notice(ui, actions);
            self.newer_notice(ui, actions);
        }
        let changed = |started: &bsm_core::settings::Settings| *started != self.settings.at_start();
        if !self.running() || !self.started_with.as_ref().is_some_and(changed) {
            return;
        }
        let text = match self.players.len() {
            0 => "Your changes wait for a restart of the server.".to_string(),
            1 => "Your changes wait for a restart. It drops the player who is in the game.".into(),
            n => format!("Your changes wait for a restart. It drops the {n} players who are in the game."),
        };
        notice(ui, icons::RESTART, &text, WARN, |ui| {
            if button_if(ui, self.busy.is_none(), icons::RESTART, "Restart now").clicked() {
                actions.push(Action::Restart);
            }
        });
    }
}

/// Covers a picture with the card's colour, thinner from left to right.
fn fade(ui: &egui::Ui, rect: egui::Rect) {
    let mut mesh = egui::Mesh::default();
    // Three stops: hidden, half, and a veil that keeps chips readable.
    for (x, alpha) in [(0.0, 1.0), (0.55, 0.62), (1.0, 0.28)] {
        let x = rect.left() + rect.width() * x;
        let color = CARD.gamma_multiply(alpha);
        mesh.colored_vertex(egui::pos2(x, rect.top()), color);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), color);
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    ui.painter().add(mesh);
}
