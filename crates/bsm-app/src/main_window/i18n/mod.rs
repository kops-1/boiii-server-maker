//! The window's language: English (the text in the code) or Arabic.
//!
//! Every text shown in the window is written in English in the code and
//! looked up in the `ar_*` tables when Arabic is chosen; a text without a
//! translation stays English.
//!
//! * [`t`]: a short text on one line (titles, buttons, labels), ready for egui
//!   (see [`shape`]).
//! * [`tl`]: a longer text that may wrap. It is returned unshaped, and the
//!   paragraph widgets (`widgets::paragraph`, `muted`, the hint of
//!   `switch_row`) wrap and shape it line by line.
//! * [`tf`] / [`tlf`]: the same with `{}` placeholders filled in order.
//! * [`name`]: a name that is somebody's own (a player, a map), so it is never
//!   looked up.
//!
//! The widgets look up plain English texts by themselves, so a page only needs
//! these for texts that it draws without a widget or puts together.
//!
//! A text that was put together already (`format!`, or by `bsm-core`) is found
//! too: by the row whose English has `{}` where the values are, line by line,
//! or sentence by sentence. So `bsm-core` knows nothing of languages.
//!
//! In the Arabic of a row:
//!
//! * `{}` is a value as it is: a name, a path, a number. It keeps its own
//!   direction.
//! * `{t}` is a value that is a text itself, or a list of texts, and is looked
//!   up as well.
//! * `{-}` leaves a value out, such as the English plural "s".
//! * Forms for a number, with `{n}` in the place of the first number, stand
//!   next to each other with `¦` in between: for 1, 2, 3 to 10, 11 to 99, and
//!   round hundreds and 0.
//!
//! # Words
//!
//! One word for one thing, in simple standard Arabic:
//!
//! | English | Arabic |
//! |---|---|
//! | server | السيرفر |
//! | to host | الاستضافة |
//! | saved game, to save it | اللعبة المحفوظة، حفظ اللعبة |
//! | save slot | الخانة |
//! | settings (saved by themselves) | الإعدادات |
//! | preset | الإعداد الجاهز |
//! | map, map rotation | الخريطة، تدوير الخرائط |
//! | mod, script mod | المود، مود السكربت |
//! | mod menu | قائمة المود |
//! | round | الجولة |
//! | perk | البيرك، البيركات |
//! | weapon set, mystery box | طقم الأسلحة، الصندوق العشوائي |
//! | invite, friend code | الدعوة، رمز الصديق |
//! | go public, close to the internet | فتح للعامة، إغلاق عن الإنترنت |
//! | password | كلمة المرور |
//! | start, stop, restart | تشغيل، إيقاف، إعادة التشغيل |
//! | firewall, router, port | جدار الحماية، الراوتر، المنفذ |
//! | tunnel | النفق |
//! | console (the key below Esc, ~) | الكونسول (الزر تحت Esc، وهو ~) |
//! | launcher of BOIII | مشغّل BOIII |
//! | Workshop | ورشة Steam |
//!
//! Names stay in Latin letters: Black Ops III, BOIII, Steam, Windows, Radmin
//! VPN, Discord, Zombies, Pack-a-Punch. Buttons are nouns ("تشغيل السيرفر"), and
//! a hint that names a button uses the button's own words.
//!
//! Log lines, the output of `bsm` and the classic window stay English, and so
//! do the details of rare errors.

pub mod shape;

mod ar_app;
mod ar_cheats;
mod ar_core;
mod ar_friends;
mod ar_host;
mod ar_ingame;
mod ar_setup;
#[cfg(test)]
mod source;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// Languages of the window: (setting value, name shown in the switch).
pub const LANGUAGES: [(&str, &str); 2] =
    [("en", "English"), ("ar", "\u{0627}\u{0644}\u{0639}\u{0631}\u{0628}\u{064A}\u{0629}")];

type Row = (&'static str, &'static str);

const TABLES: [&[Row]; 7] =
    [ar_app::AR, ar_host::AR, ar_friends::AR, ar_setup::AR, ar_cheats::AR, ar_ingame::AR, ar_core::AR];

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
    TABLE.get_or_init(|| TABLES.iter().copied().flatten().copied().collect())
}

/// So many letters of its own tell a row from any other sentence.
const ENOUGH_LETTERS: usize = 8;

fn letters(row: &Row) -> usize {
    row.0.replace("{}", "").chars().filter(|c| c.is_alphabetic()).count()
}

/// The rows with values in them that a finished text can be told by: those
/// with the most words of their own first, and those with few last.
fn templates() -> &'static [Row] {
    static TEMPLATES: OnceLock<Vec<Row>> = OnceLock::new();
    TEMPLATES.get_or_init(|| {
        let mut rows: Vec<Row> = TABLES
            .iter()
            .copied()
            .flatten()
            .copied() // "{} of {}" is in "Call of Duty" too, and in many a path.
            .filter(|row| row.0.contains("{}") && (letters(row) >= 3 || !row.0.starts_with("{}")))
            .collect();
        rows.sort_by_key(|row| {
            let few = letters(row) < ENOUGH_LETTERS;
            // Of those with few words, one that begins with its own says more.
            (few, few && row.0.starts_with("{}"), std::cmp::Reverse(letters(row)))
        });
        rows
    })
}

/// The values in `text` where `template` has `{}`, if the rest is the same.
fn values_in<'a>(template: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let mut parts = template.split("{}");
    let mut rest = text.strip_prefix(parts.next()?)?;
    let mut parts: Vec<&str> = parts.collect();
    let end = parts.pop()?;
    let mut values = Vec::new();
    for part in parts {
        let (value, after) = rest.split_once(part).filter(|_| !part.is_empty())?;
        values.push(value);
        rest = after;
    }
    values.push(rest.strip_suffix(end)?);
    Some(values)
}

/// `{}` in `template` replaced by `args` in order.
fn fill(template: &str, args: &[&str]) -> String {
    let mut args = args.iter();
    replaced(template, |_| args.next().copied().unwrap_or_default().to_string())
}

/// Every `{}`, `{t}`, `{-}` and `{n}` replaced by what `value` says for it.
fn replaced(template: &str, mut value: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        let Some(mark) = ["{}", "{t}", "{-}", "{n}"].into_iter().find(|mark| rest[at..].starts_with(mark))
        else {
            out.push_str(&rest[..=at]);
            rest = &rest[at + 1..];
            continue;
        };
        out.push_str(&rest[..at]);
        out.push_str(&value(mark));
        rest = &rest[at + mark.len()..];
    }
    out.push_str(rest);
    out
}

/// Which of the five forms goes with a number.
fn form_for(number: u64) -> usize {
    match (number, number % 100) {
        (1, _) => 0,
        (2, _) => 1,
        (_, 3..=10) => 2,
        (_, 11..) => 3,
        _ => 4,
    }
}

/// The same for the Arabic of a row, see the top of this file.
fn fill_arabic(row: &str, args: &[&str]) -> String {
    let mut args: Vec<&str> = args.to_vec();
    let (mut row, mut number) = (row, "");
    if row.contains('¦') {
        let known =
            args.iter().enumerate().find_map(|(at, arg)| Some((at, arg.replace(',', "").parse().ok()?)));
        let form = known.map_or(4, |(at, n)| {
            number = args.remove(at);
            form_for(n)
        });
        row = row.split('¦').nth(form).unwrap_or(row);
    }
    let mut args = args.into_iter();
    replaced(row, |mark| match mark {
        "{n}" => number.to_string(),
        "{-}" => {
            args.next();
            String::new()
        }
        "{t}" => {
            let arg = args.next().unwrap_or_default();
            text_or_list(arg).unwrap_or_else(|| name(arg))
        }
        _ => name(args.next().unwrap_or_default()),
    })
}

/// Somebody's own words, which are not looked up. They keep their direction in
/// an Arabic line.
pub fn name(text: &str) -> String {
    let plain = text.bytes().all(|b| b.is_ascii_digit());
    if !arabic() || plain || text.is_empty() || text.contains(['\n', shape::OPEN]) {
        return text.to_string();
    }
    shape::isolated(text)
}

/// A text that is a value in another one: with a small letter perhaps, a space
/// in front, or several with "and" or a comma in between.
fn text_or_list(text: &str) -> Option<String> {
    let trimmed = text.trim_start();
    if trimmed.len() < text.len() {
        return Some(format!(" {}", text_or_list(trimmed)?));
    }
    if let Some(found) = table().get(text) {
        return Some(found.to_string());
    }
    let all = |parts: Vec<&str>| parts.into_iter().map(text_or_list).collect::<Option<Vec<_>>>();
    if let Some(parts) =
        Some(text.split(" and ").collect::<Vec<_>>()).filter(|parts| parts.len() > 1).and_then(all)
    {
        return Some(parts.join(" و"));
    }
    let mut letters = text.chars();
    let capital: String = letters.next()?.to_uppercase().chain(letters).collect();
    let found = look_up(text).or_else(|| table().get(capital.as_str()).map(|found| found.to_string()));
    let parts = list_parts(text);
    if found.is_some() || parts.len() < 2 {
        return found;
    }
    // Names may be among them.
    let parts: Vec<_> = parts.into_iter().map(|part| (part, text_or_list(part))).collect();
    parts.iter().any(|(_, found)| found.is_some()).then(|| {
        let parts = parts.into_iter().map(|(part, found)| found.unwrap_or_else(|| name(part)));
        parts.collect::<Vec<_>>().join("، ")
    })
}

/// The parts of `a, b (with c, d), e`: three.
fn list_parts(text: &str) -> Vec<&str> {
    let (mut parts, mut start, mut depth) = (Vec::new(), 0, 0);
    for (at, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 && text[at..].starts_with(", ") => {
                parts.push(&text[start..at]);
                start = at + 2;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// The Arabic for a whole text, unshaped.
fn look_up(text: &str) -> Option<String> {
    if let Some(found) = table().get(text) {
        return Some(found.to_string());
    }
    let by_template =
        |rows: &[Row]| rows.iter().find_map(|(en, ar)| Some(fill_arabic(ar, &values_in(en, text)?)));
    let (sure, short) =
        templates().split_at(templates().partition_point(|row| letters(row) >= ENOUGH_LETTERS));
    if text.contains('\n') {
        let mut any = false;
        let lines: Vec<String> = text
            .split('\n')
            .map(|line| {
                let words = line.trim().trim_start_matches("- ");
                let found = Some(words).filter(|words| !words.is_empty()).and_then(look_up);
                any |= found.is_some();
                found.map_or_else(|| line.to_string(), |found| line.replace(words, &found))
            })
            .collect();
        return any.then(|| lines.join("\n"));
    }
    if let Some(found) = by_template(sure) {
        return Some(found);
    }
    // Sentence by sentence: all of them, or it would be half in English.
    let ends = text.match_indices(". ").chain(text.match_indices(") "));
    let mut ends: Vec<usize> = ends.map(|(at, _)| at + 1).collect();
    ends.sort_unstable();
    ends.into_iter()
        .find_map(|at| Some(format!("{} {}", look_up(&text[..at])?, look_up(&text[at + 1..])?)))
        // A list is told by its parts, not by the end of the last one.
        .or_else(|| {
            let list = text.contains(", ");
            let rows: Vec<Row> = short.iter().copied().filter(|row| !list || row.0.contains(", ")).collect();
            by_template(&rows)
        })
}

/// [`look_up`] if Arabic is chosen. The same texts are asked for again with
/// every picture of the window, so the answers are kept.
fn arabic_of(en: &str) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
    const MOST: usize = 4000;
    if !arabic()
        || !en.contains(|c: char| c.is_ascii_alphabetic())
        || en.contains([shape::OPEN, shape::CLOSE])
    {
        return None;
    }
    let mut known = KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let known = known.get_or_insert_with(HashMap::new);
    if let Some(answer) = known.get(en) {
        return answer.clone();
    }
    if known.len() >= MOST {
        known.clear();
    }
    let answer = look_up(en).or_else(|| text_or_list(en));
    known.insert(en.to_string(), answer.clone());
    answer
}

/// A short text, ready to draw on one line.
pub fn t(en: &str) -> String {
    shape::visual(&tl(en))
}

/// A text that may wrap; draw it with a paragraph widget.
pub fn tl(en: &str) -> String {
    arabic_of(en).unwrap_or_else(|| en.to_string())
}

/// [`t`] with placeholders: `tf("Round {}", &[&round])`.
pub fn tf(en: &str, args: &[&str]) -> String {
    shape::visual(&tlf(en, args))
}

/// [`tl`] with placeholders.
pub fn tlf(en: &str, args: &[&str]) -> String {
    match table().get(en).filter(|_| arabic()) {
        Some(row) => fill_arabic(row, args),
        None => tl(&fill(en, args)),
    }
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
    static ONE: Mutex<()> = Mutex::new(());
    let turn = Turn { _one: ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) };
    set_language(code);
    turn
}

#[cfg(test)]
mod tests;
