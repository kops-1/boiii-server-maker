//! Mods tab: script mods, of which any number run together, and the one
//! Workshop mod the game can load.

use crate::actions::Action;
use crate::i18n::{name, tl, tlf};
use crate::theme::*;
use crate::widgets::*;
use crate::{icons, App};
use bsm_core::content::Item;
use bsm_core::script_mods::{self, ScriptMod};
use bsm_core::{left_out, paths};
use eframe::egui::{self, RichText};

const SCRIPTS_HINT: &str = "Scripts (.gsc) that run on the server. Switch on as many as you like: they run \
    together, they work for every player, and nobody has to download anything. Drop files, folders or \
    .zip archives anywhere on this window to add them.";

const TRUST_HINT: &str = "A script can do everything the server can. Only add scripts from people you trust.";

const WORKSHOP_HINT: &str = "The game loads one Workshop mod at a time, so two of them cannot be put \
    together here. When friends join, BOIII offers them the download and switches the mod on by itself. \
    Subscribe in the Steam Workshop, let Steam finish, then press F5.";

const GET_MODS: &str = "https://steamcommunity.com/app/311210/workshop/";

impl App {
    pub(crate) fn mods_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let (mut add_file, mut add_folder) = (false, false);
        card_with(
            ui,
            icons::CONSOLE,
            "Script mods",
            |ui| {
                add_folder = button(ui, icons::FOLDER, "Add folder").clicked();
                add_file = button(ui, icons::ADD, "Add files").clicked();
            },
            |ui| self.script_mods_card(ui, actions),
        );
        if add_file {
            actions.push(Action::PickScriptFiles);
        }
        if add_folder {
            actions.push(Action::PickScriptFolder);
        }

        let mut open = false;
        card_with(
            ui,
            icons::MOD,
            "Workshop mod",
            |ui| open = button(ui, icons::OPEN, "Steam Workshop").clicked(),
            |ui| self.workshop_mod_card(ui, actions),
        );
        if open {
            actions.push(Action::OpenUrl(GET_MODS.into()));
        }
    }

    fn script_mods_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        muted(ui, SCRIPTS_HINT);
        let mods = self.discovery.script_mods.clone();
        if mods.is_empty() {
            inset(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    ui.label(with_icon(icons::DOWNLOAD, "Drop script mods here", 16.0, MUTED));
                    ui.add_space(8.0);
                });
            });
        }
        for m in &mods {
            self.script_mod_row(ui, m, &mods, actions);
            ui.add_space(1.0);
        }
        for conflict in script_mods::conflicts(&mods, &self.settings) {
            icon_label(ui, icons::WARNING, &conflict, 14.0, WARN);
        }
        // Mistakes that belong to none of the rows above.
        for (error, _) in self.script_errors.iter().filter(|(_, owner)| owner.is_none()) {
            icon_label(ui, icons::ERROR, &error.describe(), 14.0, BAD);
        }
        if !self.discovery.by_hand.is_empty() {
            let files = self.discovery.by_hand.join(", ");
            muted(ui, &format!("Put into the server folder by hand, always on: {files}"));
        }
        ui.add_space(2.0);
        icon_label(ui, icons::SHIELD, TRUST_HINT, 13.0, MUTED);
    }

    fn script_mod_row(
        &mut self,
        ui: &mut egui::Ui,
        m: &ScriptMod,
        all: &[ScriptMod],
        actions: &mut Vec<Action>,
    ) {
        inset(ui, |ui| {
            let buttons = |ui: &mut egui::Ui| {
                let remove = icon_button(ui, true, icons::DELETE, "Remove it from this program");
                if named(remove, &tlf("Remove {} from this program", &[&m.name])).clicked() {
                    actions.push(Action::RemoveScriptMod(m.name.clone()));
                }
                let folder = icon_button(ui, true, icons::FOLDER, "Open its folder");
                if named(folder, &tlf("Open the folder of {}", &[&m.name])).clicked() {
                    actions.push(Action::Open(m.folder.clone()));
                }
            };
            split(ui, buttons, |ui| {
                let before = self.settings.script_mods.contains(&m.name);
                let mut on = before;
                switch(ui, &mut on, &name(&m.name));
                if on != before {
                    self.settings.script_mods.retain(|name| *name != m.name);
                    if on {
                        self.settings.script_mods.push(m.name.clone());
                        // As in the saved settings, or it would look like a change.
                        self.settings.script_mods.sort();
                        // Somebody wants it: another chance.
                        let _ = left_out::forget_mods(&paths::data_dir(), |name| name == m.name);
                    }
                }
                ui.label(RichText::new(line(&name(&short(&m.name)))).size(15.0).strong())
                    .on_hover(&name(&m.name));
                let what = if m.changes.is_empty() {
                    String::new()
                } else {
                    format!("\n\n{}\n{}", tl("Takes the place of:"), m.changes.join("\n"))
                };
                let details = format!("{}{what}", m.files.join("\n"));
                ui.label(RichText::new(line(&count(m.files.len(), "script"))).color(MUTED).size(13.5))
                    .on_hover(&details);
            });
            if self.settings.script_mods.contains(&m.name) {
                for file in script_mods::missing(m, all, &self.settings, &self.discovery.server_dir) {
                    icon_label(ui, icons::WARNING, &file, 13.5, WARN);
                }
            }
            for (error, _) in self.script_errors.iter().filter(|(_, o)| o.as_deref() == Some(&m.name)) {
                icon_label(ui, icons::ERROR, &error.describe(), 13.5, BAD);
            }
        });
    }

    fn workshop_mod_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        muted(ui, WORKSHOP_HINT);
        let mods = self.discovery.mods.clone();
        let chosen = self.settings.mod_id.clone();
        if !chosen.is_empty() && !mods.iter().any(|m| m.id == chosen) && self.discovered {
            let text = format!("The mod {chosen} is not on this PC. The server cannot start with it.");
            icon_label(ui, icons::WARNING, &text, 14.0, WARN);
        }
        // The dots would be hard to see in the colour of the buttons.
        ui.visuals_mut().widgets.inactive.bg_fill = HIGHLIGHT;
        if radio(ui, chosen.is_empty(), "No Workshop mod").clicked() {
            self.settings.mod_id.clear();
        }
        for Item { id, title, .. } in &mods {
            let page = |ui: &mut egui::Ui| {
                let page = icon_button(ui, true, icons::OPEN, "Its page in the Steam Workshop");
                if named(page, &tlf("The page of {} in the Steam Workshop", &[title])).clicked() {
                    actions.push(Action::OpenWorkshop(id.clone()));
                }
            };
            split(ui, page, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                if radio(ui, chosen == *id, &name(title)).clicked() {
                    self.settings.mod_id = id.clone();
                }
            });
        }
        if mods.is_empty() && self.discovered {
            muted(ui, "No Workshop mods were found on this PC.");
        }
    }

    /// Title of the chosen Workshop mod, if one is chosen.
    pub(super) fn workshop_mod_title(&self) -> Option<String> {
        let id = &self.settings.mod_id;
        let found = self.discovery.mods.iter().find(|m| m.id == *id);
        (!id.is_empty()).then(|| found.map_or_else(|| tlf("{} (not on this PC)", &[id]), |m| m.title.clone()))
    }
}
