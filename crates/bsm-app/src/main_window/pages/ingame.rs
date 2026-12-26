//! In-game tab: on-screen info, feed lines, announcements, save options and
//! live actions on the running game. Each item is its own switch.

use crate::actions::Action;
use crate::i18n::{t, tf, tl, tlf};
use crate::theme::*;
use crate::widgets::*;
use crate::{icons, App};
use bsm_core::live::Command;
use bsm_core::server::{self, MAX_MESSAGES, MESSAGE_MAX};
use bsm_core::settings::{MAX_AUTOSAVE_EVERY, MAX_MESSAGE_MINUTES};
use eframe::egui::{self, RichText};

const LIVE_HINT: &str = "The game reads commands from this app: messages to everyone, Save now and the \
countdown below. No remote console and no extra network port are used.";

const CHAT_HINT: &str = "Players type !save 1 or !load 1 (slots 1 to 3) in the chat. Needs a BOIII \
server that passes chat to scripts; on others nothing happens.";

const COUNTDOWNS: [(u32, &str); 4] = [(0, "Off"), (10, "10 s"), (30, "30 s"), (60, "60 s")];

impl App {
    pub(crate) fn ingame_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        card(ui, icons::IN_GAME, "On screen", |ui| self.hud_card(ui));
        card(ui, icons::GRAPHICS, "Style", |ui| self.hud_style_card(ui));
        card(ui, icons::CHAT, "Feed messages", |ui| self.feed_card(ui));
        card(ui, icons::ANNOUNCE, "Announcements", |ui| self.announcements_card(ui));
        card(ui, icons::SAVE, "Saved games", |ui| self.save_options_card(ui));
        card(ui, icons::SEND, "Live actions", |ui| self.live_card(ui, actions));
    }

    fn hud_card(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        let side = if s.hud_position == "right" { "right" } else { "left" };
        muted(ui, &tlf("Shown at the top {} of each player's screen.", &[&tl(side)]));
        ui.columns(2, |columns| {
            let [left, right] = columns else { return };
            switch_row(left, &mut s.hud_zombies, "Zombies left", "Zombies still to kill this round.");
            switch_row(left, &mut s.hud_health, "Health", "Each player's own health.");
            switch_row(right, &mut s.hud_timers, "Timers", "Time of this round and of the whole game.");
            switch_row(
                right,
                &mut s.hud_round,
                "Round banner",
                "\"ROUND 12\" in the middle when a round starts.",
            );
        });
    }

    fn feed_card(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        muted(ui, &tl("Short lines in everyone's feed at the top left."));
        ui.columns(2, |columns| {
            let [left, right] = columns else { return };
            switch_row(left, &mut s.feed_joins, "Joins and leaves", "\"Alex joined\", \"Alex left\".");
            switch_row(left, &mut s.feed_downs, "Downs and revives", "Down, revived by whom, bled out.");
            switch_row(right, &mut s.feed_powerups, "Power-ups", "\"Power-up: Max Ammo\" when one drops.");
        });
    }

    fn announcements_card(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        switch_row(ui, &mut s.welcome_on, "Welcome message", "Shown to each player when they first spawn.");
        if s.welcome_on {
            let welcome = egui::TextEdit::singleline(&mut s.welcome_text)
                .desired_width(f32::INFINITY)
                .char_limit(MESSAGE_MAX)
                .hint_text(example("Welcome! Type !save 1 to save the game."));
            field(ui, true, welcome, "Welcome message");
            if !s.welcome_text.trim().is_empty() {
                text_problem(ui, server::message_text(&s.welcome_text, "The welcome message").err());
            }
        }
        ui.add_space(6.0);

        switch_row(
            ui,
            &mut s.messages_on,
            "Rotating messages in the middle of the screen",
            "Shown to all players, one after another. The Automation page has the same for the game's chat, \
             which needs no restart.",
        );
        if s.messages_on {
            field_label(
                ui,
                &tf(
                    "One message per line, up to {} lines of {} characters.",
                    &[&MAX_MESSAGES.to_string(), &MESSAGE_MAX.to_string()],
                ),
            );
            let mut text = s.messages.join("\n");
            let edit =
                egui::TextEdit::multiline(&mut text).desired_width(f32::INFINITY).desired_rows(3).hint_text(
                    example("Join our Discord: example.gg/zombies\nNo camping in the corners, please"),
                );
            if field(ui, true, edit, "Rotating messages, one in each line").changed() {
                s.messages = text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
            }
            text_problem(ui, server::messages_value(&s.messages).err());
            ui.horizontal(|ui| {
                label(ui, "Every");
                let minutes = egui::DragValue::new(&mut s.messages_minutes).range(1..=MAX_MESSAGE_MINUTES);
                named(ui.add(minutes), "Minutes between two messages");
                label(ui, "minutes");
            });
        }
        muted(
            ui,
            &tl("Plain letters, digits and punctuation; no quotes, backslashes, semicolons, | or accents."),
        );
    }

    fn save_options_card(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;
        ui.horizontal(|ui| {
            switch(ui, &mut s.autosave, "Autosave");
            ui.label(RichText::new(t("Autosave every")).size(15.0));
            let range = 1..=MAX_AUTOSAVE_EVERY;
            number(ui, s.autosave, &mut s.autosave_every, range, "Rounds between two autosaves");
            ui.label(RichText::new(t(if s.autosave_every == 1 { "round" } else { "rounds" })).size(15.0));
        });
        muted(ui, &tl("Saves to the slot \"auto\" when a round starts."));
        ui.add_space(4.0);
        switch_row(
            ui,
            &mut s.save_announce,
            "Announce saves",
            "Everyone sees when the game is saved. Loading a save is always announced.",
        );
        switch_row(ui, &mut s.chat_saves, "!save and !load in the chat", CHAT_HINT);
        ui.horizontal_wrapped(|ui| {
            label(ui, "Who may save and load from the chat");
            for (only, text) in [(false, "Everyone"), (true, "Only the mod menu's players")] {
                if radio(ui, s.save_menu_players_only == only, text).clicked() {
                    s.save_menu_players_only = only;
                }
            }
        });
        if s.save_menu_players_only && s.menu_players.trim().is_empty() {
            muted(ui, &tl("The mod menu list (Mod menu page) is empty, so everyone may."));
        }
    }

    fn live_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        switch_row(ui, &mut self.settings.live, "Live actions", LIVE_HINT);
        if !self.settings.live {
            return;
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            label(ui, "Before this app stops or restarts the server, count down");
            for (secs, label) in COUNTDOWNS {
                pick(ui, &mut self.settings.stop_countdown, secs, label);
            }
        });
        muted(ui, &tl("Also before it changes to the next Workshop map of a rotation."));
        switch_row(
            ui,
            &mut self.settings.save_on_stop,
            "Save before stopping",
            "Saves to the slot \"auto\" before this app stops or restarts the server.",
        );
        ui.add_space(8.0);

        // The actions themselves: only while the game reports in.
        let alive = self.running() && self.live.as_ref().is_some_and(|l| l.fresh());
        let (state, color) = if !self.running() {
            (tl("The server is not running."), MUTED)
        } else if let Some(live) = self.live.as_ref().filter(|l| l.fresh()) {
            let text = tlf(
                "Connected to the game: {}, round {}, {} player(s).",
                &[&self.discovery.map_title(&live.map), &live.round.to_string(), &live.players.to_string()],
            );
            (text, GOOD)
        } else if self.saved.live {
            (tl("Waiting for the game to report in (this needs Live actions on at the last start)."), WARN)
        } else {
            (tl("Restart the server so the game picks up Live actions."), WARN)
        };
        paragraph(ui, &state, 13.5, color);
        let ready = alive && !self.live_pending;

        ui.horizontal(|ui| {
            let edit = egui::TextEdit::singleline(&mut self.live_text)
                .desired_width(ui.available_width() - 160.0)
                .char_limit(MESSAGE_MAX)
                .hint_text(example("Message to all players, in the middle of the screen"));
            let words = "Message to all players, in the middle of the screen";
            let response = field(ui, alive, edit, words);
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let valid = server::message_text(&self.live_text, "The message").is_ok();
            let send = button_if(ui, ready && valid, icons::SEND, "Send");
            if (send.clicked() || (enter && ready && valid)) && !self.live_text.trim().is_empty() {
                actions.push(Action::Live(Command::Say(self.live_text.trim().to_string())));
                self.live_text.clear();
            }
        });
        if !self.live_text.trim().is_empty() {
            text_problem(ui, server::message_text(&self.live_text, "The message").err());
        }
        ui.horizontal_wrapped(|ui| {
            label(ui, "Save the game now to slot");
            for slot in ["1", "2", "3"] {
                ui.selectable_value(&mut self.live_slot, slot.to_string(), slot);
            }
            if button_if(ui, ready, icons::SAVE, "Save now").clicked() {
                actions.push(Action::Live(Command::Save(self.live_slot.clone())));
            }
            if self.live_pending {
                spinner(ui, 24.0);
            }
        });
    }
}

/// A validation message under a text box, or nothing when the text is fine.
fn text_problem(ui: &mut egui::Ui, problem: Option<bsm_core::Error>) {
    if let Some(e) = problem {
        paragraph(ui, &e.to_string(), 13.0, WARN);
    }
}
