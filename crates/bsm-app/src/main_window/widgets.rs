//! Small building blocks shared by the pages: cards, buttons with icons,
//! switches, chips.
//!
//! They look their texts up in the window's language (see [`crate::i18n`]), so
//! a page can pass plain English. A text that was translated before is no key
//! there and stays as it is.

use crate::i18n::{shape, t, tl, tlf};
use crate::theme::*;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Align, Color32, FontId, Response, RichText, Rounding, Stroke};
use std::ops::RangeInclusive;

/// For what only the mouse uses, so that the Tab key does not stop there.
pub const MOUSE: egui::Sense = egui::Sense { click: true, drag: false, focusable: false };

/// A text on one line, in the window's language and ready to draw.
pub fn line(text: &str) -> String {
    t(text)
}

/// An ordinary label of one line.
pub fn label(ui: &mut egui::Ui, text: &str) -> Response {
    named(ui.label(line(text)), text)
}

/// `on_hover_text` in the window's language.
pub trait OnHover {
    /// Says more when the mouse rests on it.
    fn on_hover(self, text: &str) -> Response;
}

impl OnHover for Response {
    fn on_hover(self, text: &str) -> Response {
        let text = tl(text);
        if !shape::has_logical_arabic(&text) {
            return self.on_hover_text(shape::visual(&text));
        }
        self.on_hover_ui(|ui| {
            const SIZE: f32 = 14.0;
            let widest = ui.available_width().min(420.0);
            let width = |line: &String| line_width(ui, line, SIZE);
            let needed = lines(ui, &text, SIZE, widest).iter().map(width).fold(0.0, f32::max);
            ui.set_width(needed.ceil() + 1.0);
            paragraph(ui, &text, SIZE, INK);
        })
    }
}

/// Gives a widget the words that a screen reader says for it. Icons have
/// none, and an input does not know the text next to it.
pub fn named(widget: Response, words: &str) -> Response {
    widget.ctx.accesskit_node_builder(widget.id, |node| node.set_name(tl(words)));
    widget
}

/// The same for a text that a screen reader says by itself when it changes.
pub fn announced(widget: Response, words: &str) -> Response {
    let polite = egui::accesskit::Live::Polite;
    widget.ctx.accesskit_node_builder(widget.id, |node| node.set_live(polite));
    named(widget, words)
}

/// What a button reacts to. A disabled one may not ask for the keyboard's
/// focus: egui takes it away again, and the Tab key would start over.
pub fn press(enabled: bool) -> egui::Sense {
    match enabled {
        true => egui::Sense::click(),
        false => egui::Sense::hover(),
    }
}

/// A field to type in, greyed out unless `enabled`. `name` says what belongs there.
pub fn field(ui: &mut egui::Ui, enabled: bool, edit: egui::TextEdit, name: &str) -> Response {
    let enabled = enabled && ui.is_enabled();
    named(bordered(ui, |ui| ui.add_enabled(enabled, edit.interactive(enabled))), name)
}

/// One of several values, with a circle that is filled when it is the one.
pub fn radio(ui: &mut egui::Ui, on: bool, text: &str) -> Response {
    named(bordered(ui, |ui| ui.radio(on, line(text))), text)
}

/// Draws a line around what `add` puts there. Buttons do without: they have words.
fn bordered(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> Response) -> Response {
    let before = ui.visuals().widgets.inactive.bg_stroke;
    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0_f32, FIELD_BORDER);
    let response = add(ui);
    ui.visuals_mut().widgets.inactive.bg_stroke = before;
    response
}

/// Adds a button that is greyed out unless `enabled`.
pub fn add_button(ui: &mut egui::Ui, enabled: bool, button: egui::Button) -> Response {
    if enabled && ui.is_enabled() {
        return ui.add(button);
    }
    // It looks like a button although it does not react.
    let usual = ui.visuals().widgets.noninteractive;
    ui.visuals_mut().widgets.noninteractive = ui.visuals().widgets.inactive;
    let response = ui.add_enabled(false, button.sense(press(false)));
    ui.visuals_mut().widgets.noninteractive = usual;
    response
}

/// A number to type or drag, greyed out unless `enabled`.
pub fn number<N: egui::emath::Numeric + ToString>(
    ui: &mut egui::Ui,
    enabled: bool,
    value: &mut N,
    range: RangeInclusive<N>,
    name: &str,
) {
    let shown = if enabled && ui.is_enabled() {
        bordered(ui, |ui| ui.add(egui::DragValue::new(value).range(range).speed(0.2)))
    } else {
        add_button(ui, false, egui::Button::new(value.to_string()))
    };
    named(shown, name);
}

/// Turns while something goes on, four times a second. egui's own asks for a new
/// picture all the time, which keeps the processor busy for a whole download.
/// Behind a dialog there is none: what waits for an answer does not go on.
pub fn spinner(ui: &mut egui::Ui, size: f32) {
    const STEP: f64 = 0.25;
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    if !ui.is_enabled() || !ui.is_rect_visible(rect) {
        return;
    }
    let turn = (ui.input(|i| i.time) / STEP).floor() as f32 * std::f32::consts::FRAC_PI_4;
    let points = (0..=20).map(|n| {
        let angle = turn + n as f32 / 20.0 * 1.5 * std::f32::consts::PI;
        rect.center() + (size / 2.0 - 2.0) * egui::Vec2::angled(angle)
    });
    ui.painter().add(egui::Shape::line(points.collect(), Stroke::new(2.5_f32, INK)));
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(STEP));
}

/// What the keyboard does in a scroll area: PageUp and PageDown scroll it,
/// and what the Tab key reaches comes into view. Belongs at the end of the
/// content.
pub fn keyboard(ui: &mut egui::Ui) {
    if !ui.is_enabled() {
        return; // Something lies on top of it.
    }
    let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    let pages = f32::from(pressed(egui::Key::PageUp)) - f32::from(pressed(egui::Key::PageDown));
    if pages != 0.0 {
        ui.scroll_with_delta(egui::vec2(0.0, pages * ui.clip_rect().height() * 0.85));
    }
    follow_focus(ui);
}

/// What the Tab key reaches in a scroll area comes into view. Belongs at the
/// end of the content.
pub fn follow_focus(ui: &mut egui::Ui) {
    let now = ui.memory(|m| m.focused());
    let before = ui.data_mut(|d| {
        std::mem::replace(d.get_temp_mut_or_default::<Option<egui::Id>>(ui.id().with("focus")), now)
    });
    if now == before || ui.input(|i| i.pointer.any_click()) {
        return;
    }
    let Some(widget) = now.and_then(|id| ui.ctx().read_response(id)) else { return };
    // Anything outside of the scroll area is visible as a whole.
    if widget.interact_rect != widget.rect {
        ui.scroll_to_rect(widget.rect.expand(12.0), None);
    }
}

/// A rounded panel with an icon and a title; every page is a column of these.
pub fn card(ui: &mut egui::Ui, icon: char, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    card_with(ui, icon, title, |_| {}, add);
}

/// The same with something at the right end of the title, such as a button.
pub fn card_with(
    ui: &mut egui::Ui,
    icon: char,
    title: &str,
    right: impl FnOnce(&mut egui::Ui),
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::none()
        .fill(CARD)
        .rounding(Rounding::same(12.0))
        .stroke(Stroke::new(1.0_f32, LINE.gamma_multiply(0.45)))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon_tile(ui, icon, ACCENT);
                ui.label(RichText::new(t(title)).size(17.0).strong().color(Color32::WHITE));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), right);
            });
            ui.add_space(4.0);
            add(ui);
        });
    ui.add_space(12.0);
}

/// An icon on a small tinted square.
fn icon_tile(ui: &mut egui::Ui, icon: char, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(8.0), color.gamma_multiply(0.16));
    paint_icon(ui, rect.center(), icon, 18.0, color);
}

/// An icon in the middle of a place that is painted by hand.
pub fn paint_icon(ui: &egui::Ui, center: egui::Pos2, icon: char, size: f32, color: Color32) {
    let font = FontId::new(size, icon_family());
    ui.painter().text(center, egui::Align2::CENTER_CENTER, icon, font, color);
}

/// Text with an icon in front of it, for labels and buttons.
pub fn with_icon(icon: char, text: &str, size: f32, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let format = |font: FontId, color| TextFormat {
        font_id: font,
        color,
        valign: Align::Center,
        ..Default::default()
    };
    job.append(&icon.to_string(), 0.0, format(FontId::new(size * 1.22, icon_family()), color));
    if !text.is_empty() {
        job.append(&line(text), size * 0.45, format(FontId::proportional(size), color));
    }
    job
}

/// A line of text with an icon in front of it.
pub fn icon_label(ui: &mut egui::Ui, icon: char, text: &str, size: f32, color: Color32) -> Response {
    let arabic = tl(text);
    if shape::has_logical_arabic(&arabic) {
        // A table asks how narrow the text can be, and a few words stay in one line.
        let room = (ui.available_width() - size * 2.0).max(80.0);
        if arabic.contains('\n') || line_width(ui, &shape::visual(&arabic), size) > room {
            let row = ui.horizontal_top(|ui| {
                let icon = ui.label(with_icon(icon, "", size, color));
                ui.vertical(|ui| paragraph(ui, &arabic, size, color));
                icon
            });
            return named(row.inner, text);
        }
    }
    named(ui.label(with_icon(icon, text, size, color)), text)
}

/// An ordinary button.
pub fn button(ui: &mut egui::Ui, icon: char, text: &str) -> Response {
    button_if(ui, true, icon, text)
}

pub fn button_if(ui: &mut egui::Ui, enabled: bool, icon: char, text: &str) -> Response {
    named(add_button(ui, enabled, egui::Button::new(with_icon(icon, text, 14.5, INK))), text)
}

/// A small square button that is only an icon. `hint` says what it does.
pub fn icon_button(ui: &mut egui::Ui, enabled: bool, icon: char, hint: &str) -> Response {
    let button = egui::Button::new(with_icon(icon, "", 14.5, INK)).min_size(egui::vec2(30.0, 28.0));
    let before = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = egui::vec2(5.0, 3.0);
    let response = add_button(ui, enabled, button).on_hover(hint);
    ui.spacing_mut().button_padding = before;
    named(response, hint)
}

/// A filled call-to-action button.
pub fn big_button(ui: &mut egui::Ui, icon: char, text: &str, fill: Color32, enabled: bool) -> Response {
    let button = egui::Button::new(with_icon(icon, text, 15.5, Color32::WHITE))
        .fill(fill)
        .min_size(egui::vec2(38.0, 38.0));
    named(add_button(ui, enabled, button), text)
}

/// A small rounded label: one fact with its icon.
pub fn chip(ui: &mut egui::Ui, icon: char, text: &str, color: Color32) -> Response {
    chip_with_text(ui, icon, text, color).response
}

/// The same; the inner response is that of its text.
pub fn chip_with_text(
    ui: &mut egui::Ui,
    icon: char,
    text: &str,
    color: Color32,
) -> egui::InnerResponse<Response> {
    let fill = color.gamma_multiply(CHIP_FILL);
    let color = chip_text(color);
    // A frame does not go into the next row by itself.
    let width = line_width(ui, &t(text), 13.0) + 13.0 + 6.0 + 18.0;
    let begun = ui.cursor().left() > ui.max_rect().left() + 1.0;
    if ui.layout().main_wrap() && begun && width > ui.available_size_before_wrap().x {
        ui.end_row();
    }
    egui::Frame::none()
        .fill(fill)
        .rounding(Rounding::same(11.0))
        .inner_margin(egui::Margin::symmetric(9.0, 3.0))
        .show(ui, |ui| named(ui.add(egui::Label::new(with_icon(icon, text, 13.0, color)).extend()), text))
}

/// A coloured strip that says something important, with room for a button.
pub fn notice(ui: &mut egui::Ui, icon: char, text: &str, color: Color32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(color.gamma_multiply(0.12))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 9.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let translated = tl(text);
            split(ui, add, |ui| {
                if shape::has_logical_arabic(&translated) {
                    ui.label(with_icon(icon, "", 14.5, color));
                    ui.vertical(|ui| paragraph(ui, &translated, 14.5, color));
                    return;
                }
                named(ui.add(egui::Label::new(with_icon(icon, text, 14.5, color)).wrap()), text);
            });
        });
    ui.add_space(12.0);
}

/// One row: `right` at the right end, and `left` gets what that leaves.
pub fn split(ui: &mut egui::Ui, right: impl FnOnce(&mut egui::Ui), left: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            right(ui);
            ui.with_layout(egui::Layout::left_to_right(Align::Center), left);
        });
    });
}

/// A box inside a card, a little darker than it.
pub fn inset(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(WELL)
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

/// The example in an empty input. Darker than typed text, so it is not
/// mistaken for a value that is already there.
pub fn example(text: &str) -> RichText {
    RichText::new(t(text)).color(MUTED)
}

/// Secondary text: hints and explanations. May wrap; see [`paragraph`].
pub fn muted(ui: &mut egui::Ui, text: &str) {
    paragraph(ui, text, 13.5, MUTED);
}

fn line_width(ui: &egui::Ui, drawn: &str, size: f32) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(drawn.into(), FontId::proportional(size), INK).size().x)
}

/// Arabic text (still unshaped, see `i18n::tl`) broken into lines of this
/// width, each ready to draw. egui would break it from the wrong end.
fn lines(ui: &egui::Ui, text: &str, size: f32, width: f32) -> Vec<String> {
    let fits = |line: &str| line_width(ui, &shape::visual(line), size) <= width;
    let mut lines = Vec::new();
    for source_line in text.split('\n') {
        let mut line = String::new();
        for word in source_line.split(' ') {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if fits(&candidate) {
                line = candidate;
                continue;
            }
            // A name or a command can go on in the next line.
            let goes_on = line.matches(shape::OPEN).count() > line.matches(shape::CLOSE).count();
            let mut next = if goes_on { shape::OPEN.to_string() } else { String::new() };
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            next.push_str(word);
            // A long path has no spaces.
            while !fits(&next) && next.chars().count() > 1 {
                let mut start = String::new();
                for c in next.chars() {
                    start.push(c);
                    if !fits(&start) && start.chars().count() > 1 {
                        start.pop();
                        break;
                    }
                }
                let rest = next[start.len()..].to_string();
                let open = start.contains(shape::OPEN) && !start.contains(shape::CLOSE);
                lines.push(start);
                next = if open { format!("{}{rest}", shape::OPEN) } else { rest };
            }
            line = next;
        }
        lines.push(line);
    }
    lines.iter().map(|line| shape::visual(line)).collect()
}

/// A text that may wrap. Arabic text (still unshaped, see `i18n::tl`) is
/// broken into lines here, each drawn from the right end.
pub fn paragraph(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    let text = &tl(text);
    if !shape::has_logical_arabic(text) {
        ui.label(RichText::new(shape::visual(text)).color(color).size(size));
        return;
    }
    let width = ui.available_width().max(80.0);
    if ui.layout().is_horizontal() {
        // In a row, lines of their own would push the neighbours away.
        let line = shape::visual(text);
        if !text.contains('\n') && line_width(ui, &line, size) <= width {
            ui.label(RichText::new(line).color(color).size(size));
        } else {
            ui.vertical(|ui| paragraph(ui, text, size, color));
        }
        return;
    }
    for line in lines(ui, text, size, width) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.label(RichText::new(line).color(color).size(size));
        });
    }
}

/// The same at the end of a row, where text does not wrap by itself.
pub fn muted_beside(ui: &mut egui::Ui, text: &str) {
    wrapped(ui, text, 13.5, MUTED);
}

/// [`paragraph`] at the end of a row, where text does not wrap by itself.
pub fn wrapped(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    if shape::has_logical_arabic(&tl(text)) {
        ui.vertical(|ui| paragraph(ui, text, size, color));
        return;
    }
    ui.add(egui::Label::new(RichText::new(line(text)).color(color).size(size)).wrap());
}

/// The same for a name of any length: it ends in "..." where the room does.
pub fn muted_short(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(line(text)).color(MUTED).size(13.5)).truncate());
}

/// Workshop items can have very long titles.
pub fn short(title: &str) -> String {
    if title.chars().count() <= 32 {
        return title.to_string();
    }
    title.chars().take(30).collect::<String>().trim_end().to_string() + "..."
}

/// `1 map`, `2 maps`
pub fn count(number: usize, what: &str) -> String {
    let text = format!("{{}} {what}{}", if number == 1 { "" } else { "s" });
    // The Arabic has a form for every number.
    tlf(&text, &[&number.to_string()])
}

/// An on/off switch. `name` says what it switches.
pub fn switch(ui: &mut egui::Ui, on: &mut bool, name: &str) -> Response {
    let size = egui::vec2(42.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, press(ui.is_enabled()));
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, tl(name))
    });
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(response.id, *on);
        let radius = rect.height() / 2.0;
        let fill = Color32::from_rgb(
            egui::lerp(LINE.r() as f32..=ACCENT.r() as f32, t) as u8,
            egui::lerp(LINE.g() as f32..=ACCENT.g() as f32, t) as u8,
            egui::lerp(LINE.b() as f32..=ACCENT.b() as f32, t) as u8,
        );
        let ring = if response.has_focus() { Stroke::new(1.5_f32, INK) } else { Stroke::NONE };
        ui.painter().rect(rect, Rounding::same(radius), fill, ring);
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        ui.painter().circle(egui::pos2(x, rect.center().y), radius - 3.0, Color32::WHITE, Stroke::NONE);
    }
    response
}

/// A switch with a title and a line of explanation. A click on the title
/// works too.
pub fn switch_row(ui: &mut egui::Ui, on: &mut bool, title: &str, hint: &str) {
    ui.horizontal_top(|ui| {
        // A screen reader wants the letters in their usual order.
        named(switch(ui, on, title), &format!("{}. {}", tl(title), tl(hint)));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let title = egui::Label::new(RichText::new(line(title)).size(15.0)).selectable(false);
            if ui.add(title.sense(MOUSE)).clicked() {
                *on = !*on;
            }
            if !hint.is_empty() {
                paragraph(ui, hint, 13.0, MUTED);
            }
        });
    });
}

/// One of several values, as a word to press.
pub fn pick<V: PartialEq>(ui: &mut egui::Ui, value: &mut V, this: V, text: &str) {
    named(ui.selectable_value(value, this, line(text)), text);
}

/// The small caption above an input.
pub fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(t(text)).color(MUTED).size(13.0));
}

const CHOICE_MARGIN: egui::Vec2 = egui::vec2(11.0, 8.0);

fn choice_text(ui: &egui::Ui, title: &str, hint: &str, width: f32) -> [std::sync::Arc<egui::Galley>; 2] {
    let width = width - 2.0 * CHOICE_MARGIN.x;
    let layout = |text: &str, size: f32, color: Color32| {
        let text = tl(text);
        if !shape::has_logical_arabic(&text) {
            return ui.painter().layout(text, FontId::proportional(size), color, width);
        }
        let lines = lines(ui, &text, size, width).join("\n");
        let mut job = LayoutJob::simple(lines, FontId::proportional(size), color, f32::INFINITY);
        job.halign = Align::RIGHT;
        ui.painter().layout_job(job)
    };
    [layout(title, 14.5, INK), layout(hint, 12.0, MUTED)]
}

/// How high a [`choice`] of this width has to be for its text.
pub fn choice_height(ui: &egui::Ui, title: &str, hint: &str, width: f32) -> f32 {
    let [title, hint] = choice_text(ui, title, hint, width);
    title.rect.height() + 2.0 + hint.rect.height() + 2.0 * CHOICE_MARGIN.y
}

/// One of several choices, as a tile with a title and an explanation.
/// Returns true when it was clicked.
pub fn choice(ui: &mut egui::Ui, selected: bool, title: &str, hint: &str, size: egui::Vec2) -> bool {
    let (rect, response) = ui.allocate_exact_size(size, press(ui.is_enabled()));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let words = format!("{}. {}", tl(title), tl(hint));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), selected, &words)
    });
    if ui.is_rect_visible(rect) {
        let fill = match (selected, response.hovered()) {
            (true, _) => HIGHLIGHT,
            (_, true) => HOVER,
            _ => FIELD,
        };
        let stroke = match (response.has_focus(), selected) {
            (true, _) => Stroke::new(1.5_f32, INK),
            (_, true) => Stroke::new(1.5_f32, ACCENT),
            _ => Stroke::NONE,
        };
        ui.painter().rect(rect, Rounding::same(9.0), fill, stroke);
        let [title, hint] = choice_text(ui, title, hint, rect.width());
        let at = rect.min + CHOICE_MARGIN;
        let below = egui::vec2(0.0, title.rect.height() + 2.0);
        for (at, text, color) in [(at, title, INK), (at + below, hint, MUTED)] {
            // Arabic lines end at the point they are drawn at.
            let right = text.job.halign == Align::RIGHT;
            let at = if right { egui::pos2(rect.right() - CHOICE_MARGIN.x, at.y) } else { at };
            ui.painter().galley(at, text, color);
        }
    }
    response.clicked()
}

/// The views of a card, next to each other; one of them is open. `about` says
/// what they are views of.
pub fn views(ui: &mut egui::Ui, open: &mut usize, titles: &[&str], about: &str) {
    const SIDES: f32 = 13.0;
    let texts: Vec<_> = titles
        .iter()
        .map(|title| ui.painter().layout_no_wrap(t(title), FontId::proportional(14.0), INK))
        .collect();
    let width: f32 = texts.iter().map(|text| text.size().x + 2.0 * SIDES).sum();
    let (whole, _) = ui.allocate_exact_size(egui::vec2(width, 30.0), egui::Sense::hover());
    ui.painter().rect_filled(whole, Rounding::same(8.0), FIELD);
    let mut left = whole.left();
    for (n, text) in texts.into_iter().enumerate() {
        let size = egui::vec2(text.size().x + 2.0 * SIDES, whole.height());
        let rect = egui::Rect::from_min_size(egui::pos2(left, whole.top()), size);
        left = rect.right();
        let response = ui.interact(rect, ui.id().with((about, n)), press(ui.is_enabled()));
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let words = format!("{}, {}", tl(titles[n]), tl(about));
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), *open == n, &words)
        });
        if response.clicked() {
            *open = n;
        }
        let fill = match (*open == n, response.hovered()) {
            (true, _) => ACCENT_BUTTON,
            (_, true) => HOVER,
            _ => Color32::TRANSPARENT,
        };
        let ring = if response.has_focus() { Stroke::new(1.5_f32, INK) } else { Stroke::NONE };
        ui.painter().rect(rect, Rounding::same(8.0), fill, ring);
        ui.painter().galley(rect.center() - text.size() / 2.0, text, INK);
    }
}

/// How many tiles of at least `least` fit next to each other, and how wide
/// they are then.
pub fn columns_of(ui: &egui::Ui, least: f32) -> (usize, f32) {
    let gap = ui.spacing().item_spacing.x;
    let width = ui.available_width();
    let count = (((width + gap) / (least + gap)).floor() as usize).max(1);
    (count, ((width - gap * (count as f32 - 1.0)) / count as f32).floor())
}

/// Exercise a real widget by clicking its rendered accessibility bounds.
/// No native window, background workers or game processes are involved.
#[cfg(test)]
pub(crate) fn click_button(label: &str, mut draw: impl FnMut(&mut egui::Ui)) {
    use egui::{Context, Event, Modifiers, PointerButton, RawInput};
    let ctx = Context::default();
    crate::theme::apply_style(&ctx);
    ctx.enable_accesskit();
    let mut frame = |events| {
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 650.0))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| draw(ui));
        })
    };
    let output = frame(vec![]);
    let nodes = output.platform_output.accesskit_update.unwrap().nodes;
    let rect = nodes
        .iter()
        .find_map(|(_, n)| (n.name() == Some(label)).then(|| n.bounds()).flatten())
        .unwrap_or_else(|| panic!("Missing button {label}"));
    let pos = egui::pos2((rect.x0 + rect.x1) as f32 / 2.0, (rect.y0 + rect.y1) as f32 / 2.0);
    for pressed in [true, false] {
        let _ = frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE },
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons;
    use eframe::egui::{accesskit::Role, Context, Event, Id, Key, Modifiers, RawInput};

    fn press_of(key: Key) -> RawInput {
        let modifiers = Modifiers::NONE;
        let event = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        RawInput { events: vec![event], ..RawInput::default() }
    }

    fn context() -> Context {
        let ctx = Context::default();
        crate::theme::apply_style(&ctx);
        ctx.enable_accesskit();
        ctx
    }

    #[test]
    fn a_screen_reader_has_words_for_everything() {
        let _english = crate::i18n::in_language("en");
        let ctx = context();
        let draw = |ctx: &Context| {
            egui::CentralPanel::default().show(ctx, |ui| {
                button(ui, icons::COPY, "Copy");
                button_if(ui, false, icons::SEND, "Send");
                big_button(ui, icons::PLAY, "Start server", ACCENT, true);
                icon_button(ui, true, icons::DELETE, "Delete it");
                switch(ui, &mut true, "Autosave");
                switch_row(ui, &mut false, "God mode", "Nobody takes damage.");
                choice(ui, true, "Shotguns", "Two for everybody.", egui::vec2(200.0, 60.0));
                number(ui, true, &mut 5, 1..=9, "Minutes");
                number(ui, false, &mut 5, 1..=9, "Rounds");
                chip(ui, icons::MAP, "Moon", INK);
                notice(ui, icons::WARNING, "No map", WARN, |_| {});
            });
        };
        let output = ctx.run(RawInput::default(), draw);
        let nodes = output.platform_output.accesskit_update.expect("a tree").nodes;
        let mut names = Vec::new();
        for (_, node) in &nodes {
            let name = node.name().unwrap_or_default().to_string();
            let is_icon = |c: char| ('\u{e000}'..='\u{f8ff}').contains(&c);
            assert!(!name.contains(is_icon), "an icon is no word: {name:?}");
            if matches!(node.role(), Role::Button | Role::CheckBox | Role::RadioButton | Role::SpinButton) {
                names.push(name);
            }
        }
        names.sort();
        let expected = [
            "Autosave",
            "Copy",
            "Delete it",
            "God mode. Nobody takes damage.",
            "Minutes",
            "Rounds",
            "Send",
            "Shotguns. Two for everybody.",
            "Start server",
        ];
        assert_eq!(names, expected);
    }

    /// Every line took the whole width, so a button after Arabic text was
    /// pushed out of the window.
    #[test]
    fn arabic_text_in_a_row_takes_no_more_room_than_it_needs() {
        let _arabic = crate::i18n::in_language("ar");
        let mut widths = (0.0, 0.0);
        let _ = context().run(RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let start = ui.cursor().left();
                    paragraph(ui, "\u{0633}\u{0644}\u{0627}\u{0645}", 14.0, INK);
                    widths = (ui.cursor().left() - start, ui.available_width());
                });
            });
        });
        assert!(widths.0 < 100.0 && widths.1 > 300.0, "{widths:?}");
    }

    /// egui gives the focus to a disabled widget and takes it away again. The
    /// next Tab then began at the top, so nobody came past it.
    #[test]
    fn the_tab_key_comes_past_what_is_greyed_out() {
        let _english = crate::i18n::in_language("en");
        let ctx = context();
        let mut seen: Vec<Option<&str>> = Vec::new();
        for _ in 0..4 {
            let mut ids: Vec<(Id, &str)> = Vec::new();
            let _ = ctx.run(press_of(Key::Tab), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ids.push((button(ui, icons::UP, "first").id, "first"));
                    button_if(ui, false, icons::DOWN, "off");
                    icon_button(ui, false, icons::CLOSE, "off");
                    number(ui, false, &mut 5, 1..=9, "off");
                    ui.add_enabled_ui(false, |ui| {
                        switch(ui, &mut true, "off");
                        choice(ui, true, "off", "", egui::vec2(200.0, 60.0));
                    });
                    let mut on = true;
                    ids.push((switch(ui, &mut on, "second").id, "second"));
                    ids.push((button(ui, icons::DONE, "third").id, "third"));
                });
            });
            let focused = ctx.memory(|m| m.focused());
            seen.push(ids.iter().find(|(id, _)| Some(*id) == focused).map(|(_, name)| *name));
        }
        assert_eq!(seen[..3], [Some("first"), Some("second"), Some("third")]);
    }
}
