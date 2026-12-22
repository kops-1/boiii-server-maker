//! The "Style" card of the In-game tab: the look of everything this tool
//! shows in the game, with a preview of a player's screen.

use crate::i18n::{t, tl};
use crate::theme::*;
use crate::widgets::{example, field_label, muted, named};
use crate::App;
use bsm_core::hud_style::{self, Style, POSITIONS, SIZES, STYLES, TITLE_MAX};
use bsm_core::server;
use eframe::egui::{self, Align2, Color32, FontId, Rounding, Stroke};

const PREVIEW_HEIGHT: f32 = 190.0;

impl App {
    pub(crate) fn hud_style_card(&mut self, ui: &mut egui::Ui) {
        muted(
            ui,
            &tl("Colours for the on-screen info, the round banner, the countdown, feed lines and announcements."),
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for style in &STYLES {
                let selected = self.settings.hud_style == style.name;
                if style_chip(ui, style, selected).clicked() {
                    self.settings.hud_style = style.name.to_string();
                }
            }
        });
        let current = hud_style::style(&self.settings.hud_style);
        muted(ui, &tl(current.about));
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            field_label(ui, &t("Position"));
            for (name, label) in POSITIONS {
                ui.selectable_value(&mut self.settings.hud_position, name.to_string(), t(label));
            }
            ui.add_space(16.0);
            field_label(ui, &t("Size"));
            for (name, label, _) in SIZES {
                ui.selectable_value(&mut self.settings.hud_size, name.to_string(), t(label));
            }
        });
        ui.horizontal(|ui| {
            field_label(ui, &t("Title line"));
            let title = egui::TextEdit::singleline(&mut self.settings.hud_title)
                .desired_width(260.0)
                .char_limit(TITLE_MAX)
                .hint_text(example("for example the server's name"));
            named(ui.add(title), "Title line");
            muted(ui, &tl("Above the on-screen info. Empty = none."));
        });
        if let Err(e) = server::hud_title_text(&self.settings.hud_title) {
            ui.label(egui::RichText::new(e.to_string()).color(WARN).size(13.0));
        }
        ui.add_space(6.0);
        self.hud_preview(ui, current);
    }

    /// A sketch of a player's screen with the chosen look.
    fn hud_preview(&self, ui: &mut egui::Ui, style: &Style) {
        let s = &self.settings;
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, PREVIEW_HEIGHT), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect(rect, Rounding::same(10.0), Color32::from_rgb(22, 18, 16), Stroke::new(1.0_f32, LINE));
        // A floor line, so it reads as a game scene rather than a box.
        let horizon = rect.top() + PREVIEW_HEIGHT * 0.62;
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(rect.left(), horizon), rect.right_bottom()),
            Rounding { nw: 0.0, ne: 0.0, sw: 10.0, se: 10.0 },
            Color32::from_rgb(30, 25, 21),
        );

        let scale = SIZES.iter().find(|(n, ..)| *n == s.hud_size).map(|(_, _, f)| *f).unwrap_or(1.2);
        let font = FontId::proportional(11.0 * scale);
        let row = 15.0 * scale;
        let column = 82.0 * scale;
        let block = column + 52.0 * scale;

        // The rows a player would see: the switched-on ones, or all as an example.
        let mut rows: Vec<(&str, &str)> = Vec::new();
        if s.hud_zombies {
            rows.push(("Zombies left", "24"));
        }
        if s.hud_health {
            rows.push(("Health", "100"));
        }
        if s.hud_timers {
            rows.push(("Round time", "1:23"));
            rows.push(("Game time", "18:40"));
        }
        let is_example = rows.is_empty();
        if is_example {
            rows = vec![("Zombies left", "24"), ("Health", "100"), ("Round time", "1:23")];
        }
        let title = s.hud_title.trim();
        let lines = rows.len() + usize::from(!title.is_empty());

        let right = s.hud_position == "right";
        let left = if right { rect.right() - 14.0 - block } else { rect.left() + 14.0 };
        let top = rect.top() + 12.0;
        let dim = if is_example { 0.45 } else { 1.0 };
        if let Some((panel, alpha)) = style.panel {
            let panel_rect = egui::Rect::from_min_size(
                egui::pos2(left - 6.0, top - 4.0),
                egui::vec2(block + 12.0, lines as f32 * row + 8.0),
            );
            painter.rect_filled(panel_rect, Rounding::same(3.0), color(panel, alpha * dim));
        }
        let mut y = top;
        if !title.is_empty() {
            let title_font = FontId::proportional(12.5 * scale);
            painter.text(
                egui::pos2(left, y),
                Align2::LEFT_TOP,
                title,
                title_font,
                color(style.accent, style.alpha),
            );
            y += row;
        }
        for (label, value) in rows {
            painter.text(
                egui::pos2(left, y),
                Align2::LEFT_TOP,
                label,
                font.clone(),
                color(style.label, style.alpha * dim),
            );
            painter.text(
                egui::pos2(left + column, y),
                Align2::LEFT_TOP,
                value,
                font.clone(),
                color(style.value, style.alpha * dim),
            );
            y += row;
        }

        // Round banner in the middle, countdown at the top, a feed line at the bottom.
        let center = rect.center_top() + egui::vec2(0.0, PREVIEW_HEIGHT * 0.42);
        painter.text(
            center,
            Align2::CENTER_CENTER,
            "ROUND 12",
            FontId::proportional(26.0),
            color(style.accent, 1.0),
        );
        painter.text(
            rect.center_top() + egui::vec2(0.0, 14.0),
            Align2::CENTER_TOP,
            "Server restarting in 10",
            FontId::proportional(12.0),
            color(style.accent, 1.0),
        );
        let feed = code_color(style.code);
        let feed_pos = if right {
            egui::pos2(rect.left() + 14.0, rect.bottom() - 30.0)
        } else {
            egui::pos2(rect.right() - 14.0, rect.bottom() - 30.0)
        };
        let feed_align = if right { Align2::LEFT_TOP } else { Align2::RIGHT_TOP };
        painter.text(feed_pos, feed_align, "Alex revived Sam", FontId::proportional(11.0), feed);
        painter.text(
            rect.center_bottom() - egui::vec2(0.0, 12.0),
            Align2::CENTER_BOTTOM,
            "Welcome to the server!",
            FontId::proportional(12.5),
            feed,
        );
        if is_example {
            painter.text(
                rect.right_bottom() - egui::vec2(10.0, 8.0),
                Align2::RIGHT_BOTTOM,
                t("example: no on-screen info is switched on"),
                FontId::proportional(10.5),
                MUTED,
            );
        }
    }
}

/// A selectable chip with the style's name in its accent colour and a swatch.
fn style_chip(ui: &mut egui::Ui, style: &Style, selected: bool) -> egui::Response {
    let fill = if selected { HIGHLIGHT } else { FIELD };
    let stroke = if selected { Stroke::new(1.5_f32, color(style.accent, 1.0)) } else { Stroke::NONE };
    let chip = egui::Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(8.0))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for c in [style.label, style.value, style.accent] {
                    let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.5, color(c, 1.0));
                }
                ui.add_space(4.0);
                ui.label(egui::RichText::new(t(style.title)).strong().color(INK));
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    chip.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), selected, style.title)
    });
    chip
}

/// A game colour (0..1) as an egui colour.
fn color(c: [f32; 3], alpha: f32) -> Color32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(byte(c[0]), byte(c[1]), byte(c[2]), byte(alpha))
}

/// The colour the game shows for a colour code such as "^1".
fn code_color(code: &str) -> Color32 {
    match code {
        "^1" => Color32::from_rgb(255, 70, 70),
        "^2" => Color32::from_rgb(110, 230, 90),
        "^3" => Color32::from_rgb(250, 220, 80),
        "^5" => Color32::from_rgb(90, 220, 250),
        _ => Color32::from_rgb(235, 235, 235),
    }
}
