//! Graphics tab: changes to how the game looks that every player sees
//! without installing anything.

use crate::i18n::{tl, tlf};
use crate::theme::*;
use crate::widgets::{card, muted, paragraph, pick, switch_row};
use crate::{icons, App};
use bsm_core::boiii;
use bsm_core::content::OFFICIAL_MAPS;
use bsm_core::visuals::{self, Support, LOOKS};
use eframe::egui::{self, RichText};

const INTRO: &str = "A server can only switch on what the game and the map already have. \
Nothing has to be installed by the players.";

const FOG_HINT: &str = "Players see further: the map's fog is turned off in their game.";

const DOF_HINT: &str = "No blur around the edges when aiming down sights; a sharper view.";

const PLAYERS: &str = "Works for players whose BOIII is 3.1 or newer; older versions ignore it. \
Each player's own setting comes back when they leave.";

const NOT_POSSIBLE: &str = "\
Anti-aliasing, sharpening, brightness and ReShade-style filters are settings or programs on each \
player's own PC; a server cannot switch them, so they are not offered. Players set anti-aliasing \
and brightness in the game's own Options menu.";

impl App {
    pub(crate) fn graphics_page(&mut self, ui: &mut egui::Ui) {
        muted(ui, &tl(INTRO));
        ui.add_space(8.0);
        card(ui, icons::GRAPHICS, "Map look", |ui| self.look_card(ui));
        card(ui, icons::IN_GAME, "Player display", |ui| self.display_card(ui));
        card(ui, icons::INFO, "Not possible from a server", |ui| muted(ui, &tl(NOT_POSSIBLE)));
    }

    fn display_card(&mut self, ui: &mut egui::Ui) {
        switch_row(ui, &mut self.settings.fog_off, "Fog off", FOG_HINT);
        switch_row(ui, &mut self.settings.dof_off, "No aiming blur", DOF_HINT);
        ui.add_space(4.0);
        let needed = boiii::CLIENT_DVARS;
        match self.discovery.server_boiii {
            Some(v) if v >= needed => {
                let text = tlf("BOIII on the server: {}. Supported.", &[&v.to_string()]);
                paragraph(ui, &text, 13.5, GOOD);
            }
            found => {
                let found = found.map(|v| v.to_string()).unwrap_or_else(|| tl("not found"));
                let text = tlf(
                    "BOIII on the server: {}. These need {} or newer, so they are left out for now. \
                     BOIII usually updates itself when the server starts; the version is checked again then.",
                    &[&found, &needed.to_string()],
                );
                paragraph(ui, &text, 13.5, WARN);
            }
        }
        muted(ui, &tl(PLAYERS));
    }

    fn look_card(&mut self, ui: &mut egui::Ui) {
        muted(ui, &tl("A colour grade the map itself has, for every player. Only some maps have one."));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            pick(ui, &mut self.settings.map_look, String::new(), "Normal");
            for look in &LOOKS {
                pick(ui, &mut self.settings.map_look, look.name.to_string(), look.title);
            }
        });
        let Some(look) = visuals::look(&self.settings.map_look) else {
            muted(ui, &tl("The map looks as its makers meant it to."));
            return;
        };
        muted(ui, &tl(look.about));
        ui.add_space(4.0);
        let maps = self.settings.play_list();
        muted(ui, &tl(if maps.len() > 1 { "Maps of the rotation:" } else { "This map:" }));
        for map in maps {
            let official = OFFICIAL_MAPS.iter().any(|(name, _)| *name == map);
            let support = visuals::support(look, &map, official);
            let (mark, color) = match support {
                Support::Yes => ("\u{2714}", GOOD),
                Support::Unknown => ("?", WARN),
                Support::No => ("\u{2013}", MUTED),
            };
            let title = self.discovery.map_title(&map);
            ui.horizontal(|ui| {
                ui.label(RichText::new(mark).color(color).strong());
                let name_color = if support == Support::Yes { INK } else { MUTED };
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(title).color(name_color)).truncate());
                    muted(ui, support.reason());
                });
            });
        }
        let with: Vec<String> =
            look.vision_sets.iter().map(|(map, _)| self.discovery.map_title(map)).collect();
        let text = tlf("Official maps with this look: {}.", &[&with.join(", ")]);
        muted(ui, &text);
    }
}
