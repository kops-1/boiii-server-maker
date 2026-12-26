//! Reads the texts out of the program's own source, for two tests: every text
//! of the window has Arabic, and nothing is translated that is not there any
//! more.

use super::*;
use std::path::{Path, PathBuf};

/// Not one text in the code, but put together there.
const PUT_TOGETHER: [&str; 27] = [
    // widgets::count
    "{} player",
    "{} players",
    "{} weapon",
    "{} weapons",
    "{} perk",
    "{} perks",
    "{} script mod",
    "{} script mods",
    "{} script",
    "{} scripts",
    // rules::summary, where two values stand side by side
    "weapon set: {}",
    // left_out::what
    "the mod menu (with start options, autosave and scoreboard)",
    // server::checks, the line "Selected"
    "{} then {}",
    "{} + mod {}",
    "{} (without {}: not on this PC any more)",
    // server::lifecycle
    "BOIII warns: {}",
    "BOIII warns: {} ({} more in the log.)",
    "UDP port {} is already in use on this PC",
    "UDP port {} is already in use on this PC by {}",
    "boiii.exe exited right after starting.",
    // error::io_ctx
    "write {}: {}",
    "read {}: {}",
    "create {}: {}",
    "remove {}: {}",
    "replace {}: {}",
    "start {}: {}",
    "open {}: {}",
];

/// Texts in the code of the window that nobody reads there in Arabic.
const ENGLISH: [(&str, &str); 36] = [
    ("Discord", "a name"),
    ("Boiii", "the name of this program"),
    ("Server Maker", "the name of this program"),
    ("Steam", "a name"),
    ("Black Ops III", "a name"),
    ("Turned", "the name of a mode in the game"),
    ("AIM + MELEE", "a key of the game"),
    ("FIRE", "a key of the game"),
    ("AIM", "a key of the game"),
    ("USE", "a key of the game"),
    ("MELEE", "a key of the game"),
    ("ROUND 12", "the sketch shows what the game shows, and that is in English"),
    ("Server restarting in 10", "the sketch"),
    ("Alex revived Sam", "the sketch"),
    ("Welcome to the server!", "the sketch"),
    ("Round time", "the sketch"),
    ("Game time", "the sketch"),
    ("Server restarts in 5 minutes", "sent to the players, and the game has no Arabic letters"),
    ("Last round, then we change the map", "sent to the players"),
    ("Good game!", "sent to the players"),
    ("header height", "a key in egui's memory"),
    ("SystemRoot", "a variable of Windows"),
    ("ComSpec", "a variable of Windows"),
    ("Fonts", "a folder of Windows"),
    ("IF A FRIEND CANNOT GET IN, WHAT DOES BOIII SAY?", "the output of bsm"),
    ("[ Workshop ] WARNING: '", "a line of BOIII's log"),
    (") is older than", "a line of BOIII's log"),
    ("set sv_lanonly 0", "a command"),
    ("set sv_lanonly 1", "a command"),
    ("not looked at", "only for a plan that leaves the firewall alone and says nothing of it"),
    ("{} {} - data folder: {}", "a line of the log"),
    ("The main window could not be shown.", "a line of the log"),
    ("The classic window was started instead.", "a line of the log"),
    ("DirectX 12", "a name, for the log"),
    ("Vulkan", "a name, for the log"),
    ("OpenGL", "a name, for the log"),
];

fn sources() -> Vec<PathBuf> {
    fn add(dir: &Path, all: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                add(&path, all);
            } else if path.extension().is_some_and(|e| e == "rs") {
                all.push(path);
            }
        }
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = Vec::new();
    add(&here.join("src/main_window"), &mut all);
    add(&here.join("../bsm-core/src"), &mut all);
    all.retain(|path| {
        !path.components().any(|part| part.as_os_str() == "i18n") && !path.ends_with("tests.rs")
    });
    all
}

/// A text in the code, and the code in front of it up to the last statement.
struct Text {
    words: String,
    before: String,
}

/// The code of a file without its tests.
fn code_of(path: &Path) -> String {
    let all = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    // `mod tests;` is a file of its own.
    let tests = all.match_indices("\n#[cfg(test)]\nmod ").find(|(at, start)| {
        let line = all[at + start.len()..].lines().next().unwrap();
        line.ends_with('{')
    });
    let end = tests.map_or(all.len(), |(at, _)| at);
    all[..end].to_string()
}

/// The texts of a file as the window gets them, one for each line, with `{}`
/// for every value.
fn texts(path: &Path) -> Vec<Text> {
    let code = code_of(path);
    let mut found = Vec::new();
    let mut before = String::new();
    let mut rest = code.as_str();
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            continue;
        }
        // A letter, and not the name of a lifetime.
        let letter = rest.strip_prefix('\'').and_then(|r| {
            let end = if r.starts_with('\\') { r[2..].find('\'')? + 2 } else { r.chars().next()?.len_utf8() };
            r[end..].strip_prefix('\'')
        });
        if let Some(after) = letter {
            rest = after;
            continue;
        }
        let raw = ["r\"", "r#\""].into_iter().find(|start| rest.starts_with(start));
        if let Some(start) = raw {
            let end = if start.contains('#') { "\"#" } else { "\"" };
            rest = &rest[start.len()..];
            let (words, after) = rest.split_once(end).unwrap();
            add_lines(words, &before, &mut found);
            rest = after;
            continue;
        }
        if c == '"' {
            let (words, after) = unescaped(&rest[1..]);
            add_lines(&words, &before, &mut found);
            before.push('"');
            rest = after;
            continue;
        }
        match c {
            ';' | '{' | '}' => before.clear(),
            _ => before.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
    found
}

fn add_lines(words: &str, before: &str, found: &mut Vec<Text>) {
    let with_values = without_names(words);
    let lines = with_values.lines().map(|line| line.trim().trim_start_matches("- "));
    // What stands in front of a new sentence ends with a line of its own.
    let lines = lines.map(|line| {
        let after = line.strip_prefix("{}").filter(|after| after.starts_with(|c: char| c.is_uppercase()));
        after.unwrap_or(line)
    });
    found.extend(
        lines
            .filter(|line| !line.is_empty())
            .map(|line| Text { words: line.to_string(), before: before.to_string() }),
    );
}

/// The text after an opening quote, and the code behind the closing one.
fn unescaped(code: &str) -> (String, &str) {
    let mut words = String::new();
    let mut letters = code.char_indices();
    while let Some((at, c)) = letters.next() {
        match c {
            '"' => return (words, &code[at + 1..]),
            '\\' => match letters.next().unwrap().1 {
                '\n' => {
                    let after = letters.as_str();
                    letters = code[code.len() - after.trim_start().len()..].char_indices();
                    let done = code.len() - letters.as_str().len();
                    let (more, end) = unescaped(&code[done..]);
                    return (words + &more, end);
                }
                'n' => words.push('\n'),
                'r' => {}
                other => words.push(other),
            },
            _ => words.push(c),
        }
    }
    panic!("a text without an end");
}

/// `{port}` and `{:02}` as `{}`.
fn without_names(words: &str) -> String {
    let mut out = String::new();
    let mut rest = words;
    while let Some(at) = rest.find('{') {
        let end = rest[at..].find('}').map_or(rest.len(), |end| at + end + 1);
        out.push_str(&rest[..at]);
        out.push_str("{}");
        rest = &rest[end..];
    }
    out + rest
}

#[test]
fn nothing_is_translated_that_is_not_there_any_more() {
    let files = sources();
    let there: std::collections::HashSet<String> =
        files.iter().flat_map(|path| texts(path)).map(|text| text.words).collect();
    let old: Vec<&str> = TABLES
        .iter()
        .copied()
        .flatten()
        .map(|(en, _)| *en)
        .filter(|en| !there.contains(*en) && !PUT_TOGETHER.contains(en))
        .collect();
    assert!(old.is_empty(), "take these rows out of the ar_* tables: {old:#?}");
}

/// Whether somebody reads this text in the window: not a name in the code, an
/// address or a line of the log.
fn is_read(text: &Text) -> bool {
    let words = text.words.replace("{}", "");
    let letters = words.chars().filter(|c| c.is_alphabetic()).count();
    let one_word = words.chars().all(|c| c.is_ascii_alphabetic());
    let sentence = words.trim().contains(' ') || (one_word && words.starts_with(|c: char| c.is_uppercase()));
    let for_the_log = ["log(", "log.push(", ".expect(", "panic!(", "set_title("];
    letters >= 3 && sentence && !for_the_log.iter().any(|call| text.before.contains(call))
}

#[test]
fn every_text_in_the_code_of_the_window_has_arabic() {
    // Of `bsm-core`, the files whose texts are for the window more than for `bsm`.
    const CORE: [&str; 11] = [
        "joining.rs",
        "visuals.rs",
        "hud_style.rs",
        "left_out.rs",
        "newer.rs",
        "public.rs",
        "script_mods.rs",
        "checks.rs",
        "antivirus.rs",
        "update.rs",
        "saves.rs",
    ];
    let _turn = in_language("ar");
    let mut missing = Vec::new();
    for path in sources() {
        let core = path.components().any(|part| part.as_os_str() == "bsm-core");
        if core && !CORE.iter().any(|name| path.ends_with(name)) {
            continue;
        }
        for text in texts(&path) {
            let known = table().contains_key(text.words.as_str())
                || ENGLISH.iter().any(|(en, _)| *en == text.words)
                || PUT_TOGETHER.iter().any(|en| en.contains(&text.words));
            if !known && is_read(&text) {
                missing.push(format!("{}: {}", path.file_name().unwrap().to_string_lossy(), text.words));
            }
        }
    }
    assert!(missing.is_empty(), "{} texts without Arabic: {missing:#?}", missing.len());
}

#[test]
fn a_page_says_nothing_past_the_translation() {
    // egui's own way to do what `widgets` does in both languages.
    for path in sources() {
        let page = path.components().any(|part| part.as_os_str() == "pages");
        let code = code_of(&path);
        for call in [".on_hover_text(", "ui.label(\"", "Label::new(\""] {
            assert!(!page || !code.contains(call), "{call} in {}", path.display());
        }
    }
}
