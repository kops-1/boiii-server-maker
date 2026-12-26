//! Game rules tab: weapon sets, the mystery box and comforts for the players.

use crate::i18n::{tl, tlf};
use crate::theme::*;
use crate::widgets::*;
use crate::{icons, App};
use bsm_core::rules::{Choice, Rules, BOX_CONTENTS, WEAPON_SETS, WELCOME_LENGTH};
use eframe::egui;

const PAGE_HINT: &str = "All of this runs on the server. Players need no mod and no download. The weapons \
    come from the map you play; new weapon models need a Workshop mod (see Mods).";

const CHAT_HINT: &str = "Players type !help, !round, !stats, !players, !give NAME POINTS or !stuck.";

/// Quick picks next to the start round.
const START_ROUNDS: [u8; 6] = [1, 5, 10, 15, 20, 30];

const QUICK: [Choice; 8] = [
    ("easy", "Easy start", "Two random upgraded weapons and a 10-point mystery box."),
    ("wall", "Wall to box", "Add wall weapons to a 10-point mystery box that stays put."),
    ("ladder", "Arms Race", "An upgraded weapon every 15 kills."),
    ("wonder", "Wonder Box", "Mystery box wonder weapons for 10 points."),
    ("snipers", "Sniper Night", "Start with two upgraded sniper rifles."),
    ("box", "Box Party", "The mystery box costs 10 points and stays in place."),
    ("rush", "Round 10 Rush", "Start a new game on round 10 with upgraded shotguns."),
    ("roulette", "Roulette", "Get a different weapon every round without upgrades."),
];

fn shuffle(current: &str, continuing: bool) -> Option<&'static str> {
    let choices: Vec<_> =
        QUICK.iter().map(|c| c.0).filter(|&id| id != current && !(continuing && id == "rush")).collect();
    bsm_core::content::random_pick(&choices).copied()
}

// Only restore fields controlled by quick play. Other edits survive switching and undo.
#[derive(PartialEq)]
struct Picks {
    weapon: String,
    upgraded: bool,
    round: u8,
    contents: String,
    cheap: bool,
    stays: bool,
}

impl Picks {
    fn read(r: &Rules) -> Self {
        Self {
            weapon: r.weapon_set.clone(),
            upgraded: r.set_upgraded,
            round: r.start_round,
            contents: r.box_contents.clone(),
            cheap: r.box_cheap,
            stays: r.box_stays,
        }
    }

    fn write(&self, r: &mut Rules) {
        r.weapon_set.clone_from(&self.weapon);
        r.set_upgraded = self.upgraded;
        r.start_round = self.round;
        r.box_contents.clone_from(&self.contents);
        r.box_cheap = self.cheap;
        r.box_stays = self.stays;
    }
}

pub(crate) struct QuickPlay {
    id: String,
    before: Picks,
    applied: Picks,
}

impl QuickPlay {
    fn select(r: &mut Rules, id: String) -> Self {
        let before = Picks::read(r);
        match id.as_str() {
            "easy" => {
                r.weapon_set = "mixed".into();
                r.set_upgraded = true;
                r.box_cheap = true;
            }
            "wall" => {
                r.box_contents = "all".into();
                r.box_cheap = true;
                r.box_stays = true;
            }
            "ladder" | "snipers" => {
                r.weapon_set = if id == "ladder" { "gungame" } else { "sniper" }.into();
                r.set_upgraded = true;
            }
            "wonder" => {
                r.box_contents = "wonder".into();
                r.box_cheap = true;
            }
            "box" => {
                r.box_cheap = true;
                r.box_stays = true;
            }
            "rush" => {
                r.start_round = 10;
                r.weapon_set = "shotgun".into();
                r.set_upgraded = true;
            }
            "roulette" => {
                r.weapon_set = "roulette".into();
                r.set_upgraded = false;
            }
            _ => unreachable!(),
        }
        Self { id, before, applied: Picks::read(r) }
    }

    fn undo(self, r: &mut Rules) {
        if self.applied == Picks::read(r) {
            self.before.write(r);
        }
    }
}

/// Tiles for choices of which one is active; sets `value` to its id.
fn choices(ui: &mut egui::Ui, list: &[Choice], value: &mut String, blocked: impl Fn(&str) -> bool) {
    let (columns, width) = columns_of(ui, 196.0);
    for row in list.chunks(columns) {
        let heights = row.iter().map(|(_, title, hint)| choice_height(ui, title, hint, width));
        let height = heights.fold(50.0, f32::max);
        ui.horizontal(|ui| {
            for (id, title, hint) in row {
                ui.add_enabled_ui(!blocked(id), |ui| {
                    if choice(ui, value == id, title, hint, egui::vec2(width, height)) {
                        *value = id.to_string();
                    }
                });
            }
        });
    }
}

fn current_mode<'a>(quick: &'a mut Option<QuickPlay>, rules: &Rules) -> &'a str {
    if quick.as_ref().is_some_and(|q| q.applied != Picks::read(rules)) {
        *quick = None;
    }
    quick.as_ref().map_or("", |q| &q.id)
}

fn change_mode(quick: &mut Option<QuickPlay>, rules: &mut Rules, next: Option<String>) {
    if let Some(previous) = quick.take() {
        previous.undo(rules);
    }
    *quick = next.map(|id| QuickPlay::select(rules, id));
}

/// Uses the same selection and undo as Game rules. Never starts the server.
pub(super) fn host_modes(
    ui: &mut egui::Ui,
    active: &[String],
    rules: &mut Rules,
    quick: &mut Option<QuickPlay>,
    expanded: &mut bool,
) {
    card(ui, icons::GAME, "Quick play", |ui| {
        let current = current_mode(quick, rules);
        let mut next = None;
        let mut undo = false;
        ui.horizontal_wrapped(|ui| {
            if button_if(ui, current != "easy", icons::STAR, "Easy start").clicked() {
                next = Some("easy".to_owned());
            }
            if button(ui, icons::SWAP, "Shuffle mode").clicked() {
                next = shuffle(current, false).map(str::to_owned);
            }
            let label = if *expanded { "Hide extras" } else { "Game night extras" };
            if button(ui, icons::TUNE, label).clicked() {
                *expanded = !*expanded;
            }
            undo = !current.is_empty() && button(ui, icons::REFRESH, "Undo quick play").clicked();
        });
        if undo || next.is_some() {
            change_mode(quick, rules, next);
        }
        if let Some((_, title, hint)) =
            QUICK.iter().find(|(id, _, _)| quick.as_ref().is_some_and(|q| q.id == *id))
        {
            icon_label(ui, icons::DONE, &tlf("{} · {}", &[&tl(title), &tl(hint)]), 14.0, GOOD);
        } else {
            muted(
                ui,
                "Easy start gives two upgraded weapons and a 10-point box. Shuffle picks a mode for you.",
            );
        }
        if !*expanded && !active.is_empty() {
            muted(ui, &tlf("Active extras: {}", &[&active.join(" · ")]));
        }
    });
}

fn quick_card(ui: &mut egui::Ui, rules: &mut Rules, quick: &mut Option<QuickPlay>, continuing: bool) {
    card(ui, icons::PLAY, "Quick play", |ui| {
        let current = current_mode(quick, rules);
        let mut pick = current.to_owned();
        choices(ui, &QUICK, &mut pick, |id| continuing && id == "rush");
        if continuing {
            icon_label(
                ui,
                icons::INFO,
                "A saved game sets its own round. Clear the save selection to use Round 10 Rush.",
                13.0,
                MUTED,
            );
        }
        let undo = ui
            .horizontal_wrapped(|ui| {
                if button(ui, icons::SWAP, "Shuffle mode").clicked() {
                    if let Some(next) = shuffle(current, continuing) {
                        pick = next.to_owned();
                    }
                }
                !current.is_empty() && button(ui, icons::REFRESH, "Undo quick play").clicked()
            })
            .inner;
        if undo || pick != current {
            change_mode(quick, rules, (!undo).then_some(pick));
        }
    });
}

impl App {
    pub(crate) fn rules_page(&mut self, ui: &mut egui::Ui) {
        let rules = &mut self.settings.rules;
        icon_label(ui, icons::INFO, PAGE_HINT, 13.5, MUTED);
        ui.add_space(8.0);
        quick_card(ui, rules, &mut self.quick_play, !self.settings.continue_save.is_empty());
        card(ui, icons::KILLS, "Weapon set", |ui| {
            choices(ui, &WEAPON_SETS, &mut rules.weapon_set, |_| false);
            ui.add_space(4.0);
            ui.add_enabled_ui(!rules.weapon_set.is_empty(), |ui| {
                let hint = "The weapons of the set are upgraded from the start.";
                switch_row(ui, &mut rules.set_upgraded, "Pack-a-Punched", hint);
            });
        });

        let no_set = rules.weapon_set.is_empty();
        if no_set && rules.box_contents == "set" {
            rules.box_contents.clear();
        }
        card(ui, icons::STAR, "Mystery box", |ui| {
            choices(ui, &BOX_CONTENTS, &mut rules.box_contents, |id| id == "set" && no_set);
            ui.add_space(4.0);
            ui.columns(3, |columns| {
                let [left, middle, right] = columns else { return };
                switch_row(left, &mut rules.box_cheap, "Costs 10", "Instead of 950 points.");
                switch_row(middle, &mut rules.box_stays, "Stays in place", "It never moves away.");
                switch_row(right, &mut rules.box_upgraded, "Pack-a-Punched", "Upgraded weapons.");
            });
        });

        card(ui, icons::TUNE, "Game", |ui| {
            ui.horizontal(|ui| {
                label(ui, "Start in round");
                let mut round = rules.start_round.max(1);
                let input = ui.add(egui::DragValue::new(&mut round).range(1..=100).speed(0.2));
                named(input, "Start in round");
                for quick in START_ROUNDS {
                    if ui.selectable_label(round == quick, quick.to_string()).clicked() {
                        round = quick;
                    }
                }
                rules.start_round = if round > 1 { round } else { 0 };
            });
            ui.add_space(4.0);
            ui.columns(2, |columns| {
                let [left, right] = columns else { return };
                let hint =
                    "How many are left in the round. The In-game page has one too; then only that one shows.";
                switch_row(left, &mut rules.counter, "Zombie counter", hint);
                switch_row(left, &mut rules.no_perk_limit, "No perk limit", "Every perk instead of four.");
                let hint = "Late players do not wait for the next round.";
                switch_row(right, &mut rules.join_at_once, "Join at once", hint);
                let hint = "Points for the rounds they missed.";
                switch_row(right, &mut rules.catch_up, "Help late players", hint);
            });
        });

        card(ui, icons::CHAT, "Players", |ui| {
            field_label(ui, "Welcome text");
            let welcome = egui::TextEdit::singleline(&mut rules.welcome)
                .desired_width(560.0)
                .char_limit(WELCOME_LENGTH)
                .hint_text(example("Shown to everybody who joins"));
            field(ui, true, welcome, "Welcome text");
            muted(ui, "The In-game page has one too. If both are set, both show.");
            ui.add_space(4.0);
            switch_row(ui, &mut rules.chat_commands, "Chat commands", CHAT_HINT);
            let hint = "Starts over in round 1, so nobody joins a half-finished game.";
            switch_row(ui, &mut rules.fresh_game, "New game when everybody has left", hint);
            ui.horizontal(|ui| {
                let mut on = rules.afk_minutes > 0;
                if switch(ui, &mut on, "Remove players who do nothing").changed() {
                    rules.afk_minutes = if on { 10 } else { 0 };
                }
                label(ui, "Remove players who do nothing for");
                let mut minutes = if on { rules.afk_minutes.max(2) } else { 10 };
                number(ui, on, &mut minutes, 2..=240, "Minutes without doing anything");
                if on {
                    rules.afk_minutes = minutes;
                }
                label(ui, "minutes");
            });
        });
        if rules.any() {
            muted(ui, &tlf("On: {}", &[&rules.summary().join(", ")]));
            if button(ui, icons::RESTART, "Back to the normal game").clicked() {
                *rules = Default::default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_and_rules_share_undo_and_preserve_custom_settings() {
        let _en = crate::i18n::in_language("en");
        let mut r = Rules { weapon_set: "smg".into(), welcome: "Welcome".into(), ..Default::default() };
        let original = r.clone();
        let mut quick = None;
        let mut expanded = false;
        click_button("Easy start", |ui| host_modes(ui, &[], &mut r, &mut quick, &mut expanded));
        assert!(r.set_upgraded && r.box_cheap && r.weapon_set == "mixed");
        click_button("Game night extras", |ui| host_modes(ui, &[], &mut r, &mut quick, &mut expanded));
        assert!(expanded);
        click_button("Shuffle mode", |ui| host_modes(ui, &[], &mut r, &mut quick, &mut expanded));
        assert_ne!(quick.as_ref().unwrap().id, "easy");
        click_button("Undo quick play", |ui| quick_card(ui, &mut r, &mut quick, false));
        assert_eq!(r, original);
    }

    #[test]
    fn gui_click_each_tile_and_block_round_override_on_resume() {
        let _en = crate::i18n::in_language("en");
        let mut r = Rules::default();
        let mut quick = None;
        for (id, title, hint) in QUICK {
            let label = format!("{title}. {hint}");
            if id == "rush" {
                let old = r.clone();
                click_button(&label, |ui| quick_card(ui, &mut r, &mut quick, true));
                assert_eq!(r, old);
            }
            click_button(&label, |ui| quick_card(ui, &mut r, &mut quick, false));
            assert_eq!(quick.as_ref().unwrap().id, id);
        }
        click_button("Undo quick play", |ui| quick_card(ui, &mut r, &mut quick, false));
        assert_eq!(r, Rules::default());
    }

    #[test]
    fn gui_click_shuffle_twice_and_undo_while_continuing() {
        let _en = crate::i18n::in_language("en");
        let mut r = Rules { start_round: 5, welcome: "Keep this".into(), ..Default::default() };
        let before = r.clone();
        let mut quick = None;
        click_button("Shuffle mode", |ui| quick_card(ui, &mut r, &mut quick, true));
        let first = quick.as_ref().unwrap().id.clone();
        assert_eq!(r.start_round, 5);
        click_button("Shuffle mode", |ui| quick_card(ui, &mut r, &mut quick, true));
        assert_ne!(quick.as_ref().unwrap().id, first);
        assert_eq!(r.start_round, 5);
        click_button("Undo quick play", |ui| quick_card(ui, &mut r, &mut quick, true));
        assert_eq!(r, before);
        assert!(quick.is_none());
    }

    #[test]
    fn shuffle_skips_the_current_mode_and_saved_round_conflicts() {
        for (current, _, _) in QUICK {
            for _ in 0..20 {
                let next = shuffle(current, true).unwrap();
                assert_ne!(current, next);
                assert_ne!(next, "rush");
            }
        }
    }

    #[test]
    fn quick_play_preserves_other_edits_and_restores_custom_rules() {
        let mut r =
            Rules { weapon_set: "smg".into(), set_upgraded: true, start_round: 5, ..Rules::default() };
        let original = r.clone();
        for (id, _, _) in QUICK {
            let q = QuickPlay::select(&mut r, id.into());
            match id {
                "ladder" => assert!(r.weapon_set == "gungame" && r.set_upgraded),
                "snipers" => assert!(r.weapon_set == "sniper" && r.set_upgraded),
                "wonder" => assert!(r.box_contents == "wonder" && r.box_cheap),
                "easy" => assert!(r.weapon_set == "mixed" && r.set_upgraded && r.box_cheap),
                "wall" => assert!(r.box_contents == "all" && r.box_cheap && r.box_stays),
                "box" => assert!(r.box_cheap && r.box_stays),
                "rush" => assert!(r.start_round == 10 && r.weapon_set == "shotgun" && r.set_upgraded),
                "roulette" => assert!(r.weapon_set == "roulette" && !r.set_upgraded),
                _ => unreachable!(),
            }
            r.welcome = "Hello".into();
            q.undo(&mut r);
            assert_eq!(r, Rules { welcome: "Hello".into(), ..original.clone() });
        }
        let q = QuickPlay::select(&mut r, "rush".into());
        r.start_round = 15;
        q.undo(&mut r);
        assert_eq!(r.start_round, 15);
    }
}
