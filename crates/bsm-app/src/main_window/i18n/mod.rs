//! The window's language: English (the text in the code) or Arabic.
//!
//! Every text shown in the window is written in English in the code and
//! passed through one of these functions. With Arabic chosen they return the
//! translation from the `ar_*` tables, ready for egui (see [`shape`]); a text
//! without a translation stays English.
//!
//! * [`t`]: a short text on one line (titles, buttons, labels).
//! * [`tl`]: a longer text that may wrap. It is returned unshaped, and the
//!   paragraph widgets (`widgets::paragraph`, `muted`, the hint of
//!   `switch_row`) wrap and shape it line by line.
//! * [`tf`] / [`tlf`]: the same with `{}` placeholders filled in order.
//!
//! The widgets look up plain English texts by themselves, so a page only needs
//! these for texts that it draws without a widget or puts together.
//!
//! Errors and log lines from `bsm-core` stay English.

pub mod shape;

mod ar_app;
mod ar_cheats;
mod ar_host;
mod ar_ingame;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Languages of the window: (setting value, name shown in the switch).
pub const LANGUAGES: [(&str, &str); 2] =
    [("en", "English"), ("ar", "\u{0627}\u{0644}\u{0639}\u{0631}\u{0628}\u{064A}\u{0629}")];

static ARABIC: AtomicBool = AtomicBool::new(false);

/// Sets the language for the next frame ("ar" = Arabic, anything else = English).
pub fn set_language(code: &str) {
    ARABIC.store(code == "ar", Ordering::Relaxed);
}

pub fn arabic() -> bool {
    ARABIC.load(Ordering::Relaxed)
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ar_app::AR.iter().chain(ar_host::AR).chain(ar_cheats::AR).chain(ar_ingame::AR).copied().collect()
    })
}

/// The Arabic text for `en`, unshaped, if Arabic is chosen and there is one.
fn arabic_of(en: &str) -> Option<&'static str> {
    if arabic() {
        table().get(en).copied()
    } else {
        None
    }
}

/// A short text, ready to draw on one line.
pub fn t(en: &str) -> String {
    match arabic_of(en) {
        Some(ar) => shape::visual(ar),
        None => en.to_string(),
    }
}

/// A text that may wrap; draw it with a paragraph widget.
pub fn tl(en: &str) -> String {
    arabic_of(en).unwrap_or(en).to_string()
}

/// `{}` in `template` replaced by `args` in order.
fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut args = args.iter();
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        out.push_str(args.next().copied().unwrap_or(""));
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

/// [`t`] with placeholders: `tf("Round {}", &[&round])`.
pub fn tf(en: &str, args: &[&str]) -> String {
    shape::visual(&fill(&tl(en), args))
}

/// [`tl`] with placeholders.
pub fn tlf(en: &str, args: &[&str]) -> String {
    fill(&tl(en), args)
}

/// For tests: this language until the guard is dropped. They run at the same
/// time and share the language, so only one of them has it at once.
#[cfg(test)]
pub fn in_language(code: &str) -> impl Drop {
    struct Turn {
        _one: std::sync::MutexGuard<'static, ()>,
    }
    impl Drop for Turn {
        fn drop(&mut self) {
            set_language("en");
        }
    }
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let turn = Turn { _one: ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) };
    set_language(code);
    turn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_passes_through_and_arabic_is_looked_up() {
        let _turn = in_language("en");
        assert_eq!(t("Host"), "Host");
        assert_eq!(tf("Round {} of {}", &["2", "5"]), "Round 2 of 5");
        set_language("ar");
        assert!(t("Host").chars().any(shape::is_rtl), "the sidebar has a translation");
        assert_eq!(t("No such text"), "No such text");
        assert!(shape::has_logical_arabic(&tl("Host")));
        set_language("en");
    }

    #[test]
    fn every_translation_keeps_its_placeholders() {
        for (en, ar) in table() {
            assert_eq!(en.matches("{}").count(), ar.matches("{}").count(), "{en}");
            assert!(!ar.trim().is_empty(), "{en}");
        }
    }
}

#[cfg(test)]
mod debug_print {
    #[test]
    fn print_codepoints() {
        let _turn = super::in_language("ar");
        for s in [super::t("Host"), super::t("Start server"), super::shape::visual("باب")] {
            let cps: Vec<String> = s.chars().map(|c| format!("{:04X}", c as u32)).collect();
            println!("{s} -> {}", cps.join(" "));
        }
    }
}
