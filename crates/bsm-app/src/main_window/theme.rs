//! Colours, fonts and spacing of the main window.

use eframe::egui::{self, Color32, Rounding, Stroke};
use std::path::PathBuf;

// Surfaces, from the darkest (sidebar) to the lightest (input fields).
pub const BG: Color32 = Color32::from_rgb(18, 22, 30);
pub const SIDE: Color32 = Color32::from_rgb(13, 16, 23);
/// Lists and boxes inside a card.
pub const WELL: Color32 = Color32::from_rgb(20, 25, 34);
pub const CARD: Color32 = Color32::from_rgb(27, 33, 44);
pub const FIELD: Color32 = Color32::from_rgb(38, 46, 61);
/// Around what can be typed into: FIELD alone is hardly seen on a card.
pub const FIELD_BORDER: Color32 = Color32::from_rgb(110, 122, 146);
pub const LINE: Color32 = Color32::from_rgb(58, 68, 88);

// Text.
pub const INK: Color32 = Color32::from_rgb(232, 236, 242);
pub const MUTED: Color32 = Color32::from_rgb(150, 160, 176);

// Meaning.
pub const ACCENT: Color32 = Color32::from_rgb(58, 134, 255);
pub const GOOD: Color32 = Color32::from_rgb(52, 199, 123);
pub const WARN: Color32 = Color32::from_rgb(240, 180, 60);
pub const BAD: Color32 = Color32::from_rgb(235, 87, 87);
/// How much of its colour is behind the text of a chip.
pub const CHIP_FILL: f32 = 0.15;

/// The colour of a chip's text. Red and blue are too dark on their own tint.
pub fn chip_text(color: Color32) -> Color32 {
    match color {
        BAD => Color32::from_rgb(245, 115, 115),
        ACCENT => Color32::from_rgb(90, 155, 255),
        other => other,
    }
}
// Darker ones for buttons, so that white text on them can be read.
pub const ACCENT_BUTTON: Color32 = Color32::from_rgb(38, 106, 218);
pub const GOOD_BUTTON: Color32 = Color32::from_rgb(24, 128, 74);
pub const BAD_BUTTON: Color32 = Color32::from_rgb(196, 58, 58);
/// What the mouse is on, in lists made of tiles.
pub const HOVER: Color32 = Color32::from_rgb(47, 57, 76);
/// Selected sidebar entry, and the toast.
pub const HIGHLIGHT: Color32 = Color32::from_rgb(34, 54, 92);

// The Favorites star and the medals of the top three games.
pub const GOLD: Color32 = Color32::from_rgb(240, 196, 60);
pub const SILVER: Color32 = Color32::from_rgb(190, 198, 210);
pub const BRONZE: Color32 = Color32::from_rgb(205, 133, 80);

/// The icons (see [`crate::icons`]); the only font that comes with the program.
pub const ICON_FONT: &[u8] = include_bytes!("../../../../assets/icons/MaterialIconsRound-Regular.otf");

pub fn icon_family() -> egui::FontFamily {
    egui::FontFamily::Name("icons".into())
}

/// Reads one of Windows' own fonts.
fn system_font(name: &str) -> Option<Vec<u8>> {
    let dir = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("Fonts"))?;
    std::fs::read(dir.join(name)).ok()
}

/// Sets the dark look of the whole window: fonts, colours, spacing.
pub fn apply_style(ctx: &egui::Context) {
    // Letters come from Windows' own fonts, read from the PC.
    let mut fonts = egui::FontDefinitions::default();
    if let Some(bytes) = system_font("segoeui.ttf") {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(bytes));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
    }
    if let Some(bytes) = system_font("consola.ttf") {
        fonts.font_data.insert("consolas".into(), egui::FontData::from_owned(bytes));
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "consolas".into());
    }
    // Arabic letters (the Arabic window language, or Arabic in names and the
    // log): Segoe UI has them; Tahoma is the fallback if Segoe is missing.
    let arabic = if fonts.font_data.contains_key("segoe") {
        Some("segoe")
    } else if let Some(bytes) = system_font("tahoma.ttf") {
        fonts.font_data.insert("tahoma".into(), egui::FontData::from_owned(bytes));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().push("tahoma".into());
        Some("tahoma")
    } else {
        None
    };
    if let Some(name) = arabic {
        fonts.families.entry(egui::FontFamily::Monospace).or_default().push(name.into());
    }
    fonts.font_data.insert("icons".into(), egui::FontData::from_static(ICON_FONT));
    // Letters as a fallback, so that a missing icon is no reason to stop.
    let mut icons = vec!["icons".to_string()];
    icons.extend(fonts.families.get(&egui::FontFamily::Proportional).into_iter().flatten().cloned());
    fonts.families.insert(icon_family(), icons);
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.window_rounding = Rounding::same(12.0);
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = CARD;
    v.override_text_color = Some(INK);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = Color32::from_rgb(40, 84, 160);
    v.selection.stroke = Stroke::new(1.0_f32, INK);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::same(7.0);
        w.fg_stroke = Stroke::new(1.0_f32, INK);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.inactive.bg_fill = FIELD;
    v.widgets.inactive.weak_bg_fill = FIELD;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_fill = Color32::from_rgb(50, 60, 80);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(50, 60, 80);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.bg_fill = Color32::from_rgb(58, 70, 94);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(58, 70, 94);
    v.widgets.open.bg_fill = FIELD;
    v.widgets.open.weak_bg_fill = FIELD;
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        use egui::{FontFamily, FontId, TextStyle};
        s.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(10.0, 9.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.combo_width = 260.0;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How bright it is, as the WCAG counts it.
    fn luminance(color: Color32) -> f64 {
        let part = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(color.r()) + 0.7152 * part(color.g()) + 0.0722 * part(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// `top`, partly see-through, on `below`.
    fn over(top: Color32, below: Color32) -> Color32 {
        let rest = 1.0 - f64::from(top.a()) / 255.0;
        let mix = |top: u8, under: u8| (f64::from(top) + f64::from(under) * rest).round() as u8;
        Color32::from_rgb(mix(top.r(), below.r()), mix(top.g(), below.g()), mix(top.b(), below.b()))
    }

    #[test]
    fn text_can_be_read_and_fields_can_be_seen() {
        let readable = |what: &str, text: Color32, ground: Color32| {
            let contrast = contrast(text, ground);
            assert!(contrast >= 4.5, "{what}: {contrast:.2}");
        };
        for (what, color) in [
            ("ink", INK),
            ("muted", MUTED),
            ("blue", ACCENT),
            ("green", GOOD),
            ("yellow", WARN),
            ("red", BAD),
        ] {
            for ground in [CARD, WELL] {
                let chip = over(color.gamma_multiply(CHIP_FILL), ground);
                readable(&format!("chip, {what}"), chip_text(color), chip);
            }
        }
        for ground in [BG, SIDE, WELL, CARD, FIELD, HIGHLIGHT] {
            readable("text", INK, ground);
        }
        for ground in [BG, SIDE, WELL, CARD, FIELD] {
            readable("hints and examples", MUTED, ground);
        }
        for button in [ACCENT_BUTTON, GOOD_BUTTON, BAD_BUTTON] {
            readable("buttons", Color32::WHITE, button);
        }
        for ground in [CARD, WELL, BG] {
            let contrast = contrast(FIELD_BORDER, ground);
            assert!(contrast >= 3.0, "fields: {contrast:.2}");
        }
    }
}
