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

/// Shapes one line and puts it into display order. Text without Arabic
/// letters is returned as it is.
pub fn visual(line: &str) -> String {
    if !line.chars().any(is_rtl) {
        return line.to_string();
    }
    let chars: Vec<char> = shape(line).chars().collect();
    let dirs: Vec<Dir> = chars.iter().map(|&c| dir(c)).collect();
    // A neutral (space, punctuation) between two runs of the same direction
    // takes that direction; otherwise it follows the line (right to left).
    let strong = |from: usize, step: isize| -> Dir {
        let mut i = from as isize + step;
        while i >= 0 && (i as usize) < dirs.len() {
            if dirs[i as usize] != Dir::Neutral {
                return dirs[i as usize];
            }
            i += step;
        }
        Dir::Right
    };
    let resolved: Vec<Dir> = (0..chars.len())
        .map(|i| match dirs[i] {
            Dir::Neutral if strong(i, -1) == Dir::Left && strong(i, 1) == Dir::Left => Dir::Left,
            Dir::Neutral => Dir::Right,
            d => d,
        })
        .collect();
    // Reverse the whole line, then put each left-to-right run back in order.
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = chars.len();
    while i > 0 {
        if resolved[i - 1] == Dir::Left {
            let end = i;
            while i > 0 && resolved[i - 1] == Dir::Left {
                i -= 1;
            }
            out.extend(&chars[i..end]);
        } else {
            out.push(mirror(chars[i - 1]));
            i -= 1;
        }
    }
    out.into_iter().collect()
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

    fn rev(s: &str) -> String {
        s.chars().rev().collect()
    }
}
