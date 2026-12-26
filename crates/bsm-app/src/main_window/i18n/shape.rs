//! Arabic text for egui, which draws glyphs but does not join Arabic letters
//! or lay out right-to-left text by itself.
//!
//! * [`shape`] replaces each Arabic letter with its joined form (isolated,
//!   final, initial or medial, from the Unicode "Arabic Presentation
//!   Forms-B" block), including the lam-alef ligatures.
//! * [`visual`] does that and puts one line into display order: the line
//!   reads right to left, while runs of Latin letters and digits ("BOIII
//!   3.1.0", "27017") keep their own left-to-right order.
//!
//! * [`isolated`] marks a part that has a direction of its own, such as a
//!   command with signs at its ends.
//!
//! This covers the text of this program's own interface, not every rule of
//! the Unicode bidirectional algorithm.

/// Isolated, final, initial and medial forms of an Arabic letter. Letters
/// that only join to the letter before them have no initial/medial form.
fn forms(c: char) -> Option<[Option<char>; 4]> {
    let f = |iso: u32, fin: u32, ini: u32, med: u32| -> [Option<char>; 4] {
        let ch = |v: u32| if v == 0 { None } else { char::from_u32(v) };
        [ch(iso), ch(fin), ch(ini), ch(med)]
    };
    Some(match c {
        '\u{0621}' => f(0xFE80, 0, 0, 0),
        '\u{0622}' => f(0xFE81, 0xFE82, 0, 0),
        '\u{0623}' => f(0xFE83, 0xFE84, 0, 0),
        '\u{0624}' => f(0xFE85, 0xFE86, 0, 0),
        '\u{0625}' => f(0xFE87, 0xFE88, 0, 0),
        '\u{0626}' => f(0xFE89, 0xFE8A, 0xFE8B, 0xFE8C),
        '\u{0627}' => f(0xFE8D, 0xFE8E, 0, 0),
        '\u{0628}' => f(0xFE8F, 0xFE90, 0xFE91, 0xFE92),
        '\u{0629}' => f(0xFE93, 0xFE94, 0, 0),
        '\u{062A}' => f(0xFE95, 0xFE96, 0xFE97, 0xFE98),
        '\u{062B}' => f(0xFE99, 0xFE9A, 0xFE9B, 0xFE9C),
        '\u{062C}' => f(0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0),
        '\u{062D}' => f(0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4),
        '\u{062E}' => f(0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8),
        '\u{062F}' => f(0xFEA9, 0xFEAA, 0, 0),
        '\u{0630}' => f(0xFEAB, 0xFEAC, 0, 0),
        '\u{0631}' => f(0xFEAD, 0xFEAE, 0, 0),
        '\u{0632}' => f(0xFEAF, 0xFEB0, 0, 0),
        '\u{0633}' => f(0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4),
        '\u{0634}' => f(0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8),
        '\u{0635}' => f(0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC),
        '\u{0636}' => f(0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0),
        '\u{0637}' => f(0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4),
        '\u{0638}' => f(0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8),
        '\u{0639}' => f(0xFEC9, 0xFECA, 0xFECB, 0xFECC),
        '\u{063A}' => f(0xFECD, 0xFECE, 0xFECF, 0xFED0),
        '\u{0641}' => f(0xFED1, 0xFED2, 0xFED3, 0xFED4),
        '\u{0642}' => f(0xFED5, 0xFED6, 0xFED7, 0xFED8),
        '\u{0643}' => f(0xFED9, 0xFEDA, 0xFEDB, 0xFEDC),
        '\u{0644}' => f(0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0),
        '\u{0645}' => f(0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4),
        '\u{0646}' => f(0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8),
        '\u{0647}' => f(0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC),
        '\u{0648}' => f(0xFEED, 0xFEEE, 0, 0),
        '\u{0649}' => f(0xFEEF, 0xFEF0, 0, 0),
        '\u{064A}' => f(0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4),
        _ => return None,
    })
}

/// Harakat and other marks: drawn on the letter, ignored for joining.
fn transparent(c: char) -> bool {
    matches!(c, '\u{064B}'..='\u{065F}' | '\u{0670}')
}

const TATWEEL: char = '\u{0640}';
const LAM: char = '\u{0644}';

/// Joins to the letter after it (initial/medial forms exist).
fn joins_forward(c: char) -> bool {
    c == TATWEEL || forms(c).is_some_and(|f| f[2].is_some())
}

/// Joins to the letter before it.
fn joins_backward(c: char) -> bool {
    c == TATWEEL || forms(c).is_some_and(|f| f[1].is_some())
}

/// Lam followed by this alef forms a ligature: (isolated, final).
fn lam_alef(alef: char) -> Option<(char, char)> {
    match alef {
        '\u{0622}' => Some(('\u{FEF5}', '\u{FEF6}')),
        '\u{0623}' => Some(('\u{FEF7}', '\u{FEF8}')),
        '\u{0625}' => Some(('\u{FEF9}', '\u{FEFA}')),
        '\u{0627}' => Some(('\u{FEFB}', '\u{FEFC}')),
        _ => None,
    }
}

/// True for letters written right to left (Arabic, in either form).
pub fn is_rtl(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

/// True if the text has Arabic letters that are not shaped yet.
pub fn has_logical_arabic(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{0600}'..='\u{06FF}'))
}

/// Replaces Arabic letters with their joined forms; everything else is kept.
pub fn shape(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let neighbour = |from: usize, step: isize| -> Option<char> {
        let mut i = from as isize + step;
        while i >= 0 && (i as usize) < chars.len() {
            let c = chars[i as usize];
            if !transparent(c) {
                return Some(c);
            }
            i += step;
        }
        None
    };
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let Some(f) = forms(c) else {
            out.push(c);
            i += 1;
            continue;
        };
        let prev_joins = neighbour(i, -1).is_some_and(joins_forward);
        // Lam + alef: one ligature glyph.
        if c == LAM {
            let next = (i + 1..chars.len()).find(|&j| !transparent(chars[j]));
            if let Some((iso, fin)) = next.and_then(|j| lam_alef(chars[j])) {
                out.push(if prev_joins { fin } else { iso });
                // Keep marks between the two, drop the alef itself.
                let j = next.unwrap_or(i);
                out.extend(chars[i + 1..j].iter());
                i = j + 1;
                continue;
            }
        }
        let next_joins = f[2].is_some() && neighbour(i, 1).is_some_and(joins_backward);
        let form = match (prev_joins && f[1].is_some(), next_joins) {
            (true, true) => f[3],
            (true, false) => f[1],
            (false, true) => f[2],
            (false, false) => f[0],
        };
        out.push(form.unwrap_or(c));
        i += 1;
    }
    out
}

/// Text direction of one character for ordering a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Left,
    Right,
    Neutral,
}

fn dir(c: char) -> Dir {
    if is_rtl(c) && !c.is_ascii_digit() {
        Dir::Right
    } else if c.is_alphanumeric() {
        Dir::Left
    } else {
        Dir::Neutral
    }
}

/// Brackets swap sides in right-to-left text.
fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '\u{00AB}' => '\u{00BB}',
        '\u{00BB}' => '\u{00AB}',
        other => other,
    }
}

/// Around a part of a text with a direction of its own, such as a name, a path
/// or a command (Unicode: first strong isolate, pop directional isolate).
/// [`visual`] takes both out; egui has no picture for them.
pub const OPEN: char = '\u{2068}';
pub const CLOSE: char = '\u{2069}';

/// `text` as a part of its own in a line of the other direction.
pub fn isolated(text: &str) -> String {
    format!("{OPEN}{text}{CLOSE}")
}

/// The text without the marks of [`isolated`].
fn without_marks(text: &str) -> String {
    text.chars().filter(|c| !matches!(*c, OPEN | CLOSE)).collect()
}

/// One place in a line: a letter, or an isolated part that is in order already.
struct Piece {
    text: String,
    dir: Dir,
    /// The letter, if it is one.
    letter: Option<char>,
}

fn pieces(shaped: &str) -> Vec<Piece> {
    let chars: Vec<char> = shaped.chars().collect();
    let mut all = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            OPEN => {
                let (start, mut depth) = (i, 1);
                while i < chars.len() {
                    depth += i32::from(chars[i] == OPEN) - i32::from(chars[i] == CLOSE);
                    if depth == 0 {
                        break;
                    }
                    i += 1;
                }
                let inside: String = chars[start..i].iter().collect();
                i += 1;
                all.push(Piece { text: ordered(&inside), dir: Dir::Neutral, letter: None });
            }
            CLOSE => {}
            c => all.push(Piece { text: c.to_string(), dir: dir(c), letter: Some(c) }),
        }
    }
    all
}

/// Signs that belong to the Latin word or number they touch: `!save`, `-1`,
/// `C:\Games\`, `50%`. By themselves they would go to its other end.
fn attach_signs(all: &mut [Piece]) {
    let is = |piece: Option<&Piece>, set: &str| piece.and_then(|p| p.letter).is_some_and(|c| set.contains(c));
    let left = |piece: Option<&Piece>| piece.is_some_and(|p| p.dir == Dir::Left);
    let apart = |piece: Option<&Piece>| match piece {
        None => true,
        Some(p) => p.letter.is_some_and(|c| c.is_whitespace() || "\"(['".contains(c)),
    };
    for i in 0..all.len() {
        let (before, after) = (i.checked_sub(1).and_then(|b| all.get(b)), all.get(i + 1));
        let in_front = is(all.get(i), "!+-/\\.@#^$~") && left(after) && apart(before);
        let behind = is(all.get(i), "%+/\\") && left(before) && !left(after);
        if in_front || behind {
            all[i].dir = Dir::Left;
        }
    }
}

/// Both brackets of a pair go the same way: with the Latin text in front of
/// them if there is only such text inside, else with the line.
fn pair_brackets(all: &mut [Piece]) {
    let mut open: Vec<(char, usize)> = Vec::new();
    for i in 0..all.len() {
        match all[i].letter {
            Some(c @ ('(' | '[' | '{')) => open.push((mirror(c), i)),
            Some(c @ (')' | ']' | '}')) => {
                let Some(at) = open.iter().rposition(|(closing, _)| *closing == c) else { continue };
                let start = open[at].1;
                open.truncate(at);
                let has = |dir| all[start + 1..i].iter().any(|p| p.dir == dir);
                let before = all[..start].iter().rev().map(|p| p.dir).find(|d| *d != Dir::Neutral);
                let dir = match (has(Dir::Right), has(Dir::Left)) {
                    (false, true) if before == Some(Dir::Left) => Dir::Left,
                    (false, false) => continue,
                    _ => Dir::Right,
                };
                all[start].dir = dir;
                all[i].dir = dir;
            }
            _ => {}
        }
    }
}

/// Shapes a text and puts each of its lines into display order. Text without
/// Arabic letters keeps its order.
pub fn visual(text: &str) -> String {
    text.split('\n').map(|line| ordered(&shape(line))).collect::<Vec<_>>().join("\n")
}

/// Puts one shaped line into display order.
fn ordered(line: &str) -> String {
    if !line.chars().any(is_rtl) {
        return without_marks(line);
    }
    let mut all = pieces(line);
    attach_signs(&mut all);
    pair_brackets(&mut all);
    // A neutral (space, punctuation) between two runs of the same direction
    // takes that direction; otherwise it follows the line (right to left).
    let strong = |mut places: Box<dyn Iterator<Item = &Piece> + '_>| -> Dir {
        places.find(|p| p.dir != Dir::Neutral).map_or(Dir::Right, |p| p.dir)
    };
    let resolved: Vec<Dir> = (0..all.len())
        .map(|i| match all[i].dir {
            Dir::Neutral
                if strong(Box::new(all[..i].iter().rev())) == Dir::Left
                    && strong(Box::new(all[i + 1..].iter())) == Dir::Left =>
            {
                Dir::Left
            }
            Dir::Neutral => Dir::Right,
            d => d,
        })
        .collect();
    // Reverse the whole line, then put each left-to-right run back in order.
    let mut out = String::with_capacity(line.len());
    let mut i = all.len();
    while i > 0 {
        if resolved[i - 1] == Dir::Left {
            let end = i;
            while i > 0 && resolved[i - 1] == Dir::Left {
                i -= 1;
            }
            all[i..end].iter().for_each(|piece| out.push_str(&piece.text));
        } else {
            match all[i - 1].letter {
                Some(c) => out.push(mirror(c)),
                None => out.push_str(&all[i - 1].text),
            }
            i -= 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_take_their_joined_forms() {
        // "سلام": seen initial, lam-alef ligature (final), meem isolated after alef.
        assert_eq!(shape("سلام"), "\u{FEB3}\u{FEFC}\u{FEE1}");
        // "باب": beh initial, alef final, beh isolated (alef does not join forward).
        assert_eq!(shape("باب"), "\u{FE91}\u{FE8E}\u{FE8F}");
        // "لا" alone: the isolated ligature.
        assert_eq!(shape("لا"), "\u{FEFB}");
        // "بيت": initial, medial, final.
        assert_eq!(shape("بيت"), "\u{FE91}\u{FEF4}\u{FE96}");
        assert_eq!(shape("BOIII 3.1"), "BOIII 3.1");
    }

    #[test]
    fn lines_read_right_to_left_with_latin_runs_kept() {
        // Two words: the first word ends up on the right.
        let v = visual("باب بيت");
        assert_eq!(v, format!("{} {}", rev(&shape("بيت")), rev(&shape("باب"))));
        // A Latin name and a number keep their order inside the Arabic line.
        let v = visual("نسخة BOIII 3.1.0 جاهزة");
        assert!(v.contains("BOIII 3.1.0"), "{v}");
        assert!(v.starts_with(&rev(&shape("جاهزة"))), "{v}");
        // Brackets are mirrored.
        assert_eq!(visual("(باب)"), format!("({})", rev(&shape("باب"))));
        // English stays as it is.
        assert_eq!(visual("Start server"), "Start server");
    }

    /// What stands in the middle of an Arabic line, as somebody sees it.
    fn seen(part: &str) -> String {
        let (before, after) = (rev(&shape("باب")), rev(&shape("بيت")));
        let line = visual(&format!("باب {part} بيت"));
        let inside = line.strip_prefix(&after).and_then(|rest| rest.strip_suffix(&before));
        inside.expect("the Arabic words are at the ends").trim().to_string()
    }

    #[test]
    fn commands_paths_keys_and_numbers_read_from_left_to_right() {
        for part in [
            "!save 1",
            "connect 1.2.3.4:27017",
            "password brains; connect 1.2.3.4:27017",
            r"C:\Program Files (x86)\Steam",
            r"C:\Games\",
            "Ctrl+V",
            "BOIII 3.1.0 (beta)",
            "Social > Friends",
            "50%",
            "-5",
            "1-3",
            "zm_zod",
            "box.gsc",
            "4G/5G",
            "/w",
        ] {
            assert_eq!(seen(part), part);
        }
        // The line ends with it, or begins.
        assert_eq!(visual("باب !save 1"), format!("!save 1 {}", rev(&shape("باب"))));
        assert_eq!(visual("!save 1 باب"), format!("{} !save 1", rev(&shape("باب"))));
        // A bracket around a Latin word stays around it.
        assert_eq!(visual("باب (DLC)."), format!(".(DLC) {}", rev(&shape("باب"))));
        // Marks at the end of a sentence belong to the Arabic text.
        assert_eq!(visual("باب BOIII!"), format!("!BOIII {}", rev(&shape("باب"))));
    }

    #[test]
    fn an_isolated_part_keeps_its_own_order_and_its_place() {
        let (one, two) = (isolated("~ Alex (2)!"), isolated("5: x"));
        let line = visual(&format!("باب {one}: {two}"));
        assert_eq!(line, format!("5: x :~ Alex (2)! {}", rev(&shape("باب"))));
        assert_eq!(visual(&isolated("Alex")), "Alex", "no mark is drawn");
        // An Arabic name in it, and a mark that was cut off by the end of a line.
        assert_eq!(visual(&isolated("باب 1")), format!("1 {}", rev(&shape("باب"))));
        assert_eq!(visual(&format!("باب {OPEN}a b")), format!("a b {}", rev(&shape("باب"))));
    }

    #[test]
    fn every_line_is_put_into_order_for_itself() {
        assert_eq!(visual("باب\nAlex"), format!("{}\nAlex", rev(&shape("باب"))));
    }

    fn rev(s: &str) -> String {
        s.chars().rev().collect()
    }
}
