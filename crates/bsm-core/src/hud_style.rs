//! Looks for what this tool shows in the game: the on-screen info, the
//! round banner, the countdown and the feed and announcement lines.
//!
//! The colours are written into the in-game scripts as well (one `case`
//! per style); a unit test keeps both in step.

/// One look. Colours are red, green, blue from 0 to 1, as the game uses them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Name in the config and the scripts.
    pub name: &'static str,
    /// Name for people.
    pub title: &'static str,
    pub about: &'static str,
    /// Labels ("Zombies left").
    pub label: [f32; 3],
    /// Numbers.
    pub value: [f32; 3],
    /// Title line, round banner and countdown.
    pub accent: [f32; 3],
    /// Panel behind the info, with its opacity; None = no panel.
    pub panel: Option<([f32; 3], f32)>,
    /// Opacity of the text.
    pub alpha: f32,
    /// Colour code put in front of feed lines and announcements ("^1" = red).
    pub code: &'static str,
}

pub const STYLES: [Style; 6] = [
    Style {
        name: "classic",
        title: "Classic",
        about: "Grey and white text, red banner. The game's own colours.",
        label: [0.75, 0.75, 0.75],
        value: [1.0, 1.0, 1.0],
        accent: [0.85, 0.1, 0.1],
        panel: None,
        alpha: 0.9,
        code: "",
    },
    Style {
        name: "blood",
        title: "Blood",
        about: "Deep red on a dark panel.",
        label: [0.85, 0.25, 0.2],
        value: [1.0, 0.9, 0.85],
        accent: [0.9, 0.05, 0.05],
        panel: Some(([0.08, 0.0, 0.0], 0.55)),
        alpha: 0.95,
        code: "^1",
    },
    Style {
        name: "neon",
        title: "Neon",
        about: "Cyan and pink, like an arcade.",
        label: [0.2, 0.85, 1.0],
        value: [0.85, 1.0, 1.0],
        accent: [1.0, 0.25, 0.85],
        panel: Some(([0.0, 0.04, 0.12], 0.55)),
        alpha: 0.95,
        code: "^5",
    },
    Style {
        name: "gold",
        title: "Gold",
        about: "Warm gold, for a classy server.",
        label: [0.85, 0.7, 0.3],
        value: [1.0, 0.95, 0.8],
        accent: [1.0, 0.8, 0.2],
        panel: Some(([0.06, 0.05, 0.0], 0.5)),
        alpha: 0.95,
        code: "^3",
    },
    Style {
        name: "toxic",
        title: "Toxic",
        about: "Acid green on a dark panel.",
        label: [0.45, 1.0, 0.3],
        value: [0.9, 1.0, 0.85],
        accent: [0.55, 1.0, 0.15],
        panel: Some(([0.0, 0.08, 0.0], 0.5)),
        alpha: 0.95,
        code: "^2",
    },
    Style {
        name: "ghost",
        title: "Ghost",
        about: "Faint white text and nothing else; hardly in the way.",
        label: [1.0, 1.0, 1.0],
        value: [1.0, 1.0, 1.0],
        accent: [1.0, 1.0, 1.0],
        panel: None,
        alpha: 0.55,
        code: "^7",
    },
];

pub const DEFAULT_STYLE: &str = "classic";

/// Where the on-screen info sits: name and label.
pub const POSITIONS: [(&str, &str); 2] = [("left", "Top left"), ("right", "Top right")];

/// Text sizes: name, label and the game's font scale.
pub const SIZES: [(&str, &str, f32); 3] =
    [("small", "Small", 1.0), ("normal", "Normal", 1.2), ("large", "Large", 1.5)];

/// Longest title line above the on-screen info.
pub const TITLE_MAX: usize = 32;

/// The style with this name, or the classic one.
pub fn style(name: &str) -> &'static Style {
    STYLES.iter().find(|s| s.name == name).unwrap_or(&STYLES[0])
}

pub fn valid_style(name: &str) -> bool {
    STYLES.iter().any(|s| s.name == name)
}

pub fn valid_position(name: &str) -> bool {
    POSITIONS.iter().any(|(n, _)| *n == name)
}

pub fn valid_size(name: &str) -> bool {
    SIZES.iter().any(|(n, _, _)| *n == name)
}

/// A colour the way the scripts write it: `(0.85, 0.1, 0.1)`.
pub fn gsc_color(c: [f32; 3]) -> String {
    format!("({}, {}, {})", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_are_complete_and_distinct() {
        assert_eq!(style("neon").title, "Neon");
        assert_eq!(style("nope").name, DEFAULT_STYLE);
        assert!(valid_style("gold") && !valid_style("Gold"));
        assert!(valid_position("right") && !valid_position("middle"));
        assert!(valid_size("large") && !valid_size("huge"));
        assert_eq!(gsc_color([0.85, 0.1, 0.0]), "(0.85, 0.1, 0)");
        for (i, a) in STYLES.iter().enumerate() {
            for b in &STYLES[i + 1..] {
                assert_ne!(a.name, b.name);
                assert_ne!(
                    (a.label, a.accent),
                    (b.label, b.accent),
                    "{} and {} look the same",
                    a.name,
                    b.name
                );
            }
            assert!(a.code.is_empty() || (a.code.len() == 2 && a.code.starts_with('^')));
        }
    }
}
