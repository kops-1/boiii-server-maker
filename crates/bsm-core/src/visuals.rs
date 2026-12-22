//! The Graphics tab: changes to how the game looks that the server makes and
//! every player sees, without installing anything.
//!
//! What a server can change is limited (see `docs/research/serverside-features.md`):
//!
//! * A vision set (a colour grade) that the map itself registered, on both
//!   the server and the players' side. Two official maps have some.
//! * With BOIII 3.1 on the server and on the player's PC, a few display
//!   settings of the player's game: fog and the blur when aiming.
//!
//! Anti-aliasing, sharpening and ReShade-style filters are settings or
//! programs on each player's own PC, so they are not offered.

/// A colour grade: its name in the config, its title, and the vision sets
/// that give it, with the official map that registers each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub name: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// (map, vision set). The script tries them in order on any map and
    /// skips quietly when the map registered none of them.
    pub vision_sets: &'static [(&'static str, &'static str)],
}

pub const LOOKS: [Look; 4] = [
    Look {
        name: "bw",
        title: "Black and white",
        about: "The map's own black-and-white film look.",
        vision_sets: &[("zm_zod", "zombie_noire"), ("zm_theater", "cheat_bw_contrast")],
    },
    Look {
        name: "negative",
        title: "Negative",
        about: "Inverted black and white, like a photo negative.",
        vision_sets: &[("zm_theater", "cheat_bw_invert_contrast")],
    },
    Look {
        name: "flare",
        title: "Flare",
        about: "Kino der Toten's bright, washed-out flash look.",
        vision_sets: &[("zm_theater", "flare")],
    },
    Look {
        name: "turned",
        title: "Turned",
        about: "The red-tinted vision of the Turned game mode.",
        vision_sets: &[("zm_theater", "zombie_turned")],
    },
];

/// The look with this name.
pub fn look(name: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|l| l.name == name)
}

/// Whether a map can show a look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Yes,
    No,
    /// A Workshop map: the script checks when the map loads.
    Unknown,
}

impl Support {
    /// A short reason for the Graphics tab.
    pub fn reason(self) -> &'static str {
        match self {
            Support::Yes => "has this look",
            Support::No => "does not have this look; stays as it is",
            Support::Unknown => "Workshop map: checked when it loads, skipped if it has none",
        }
    }
}

/// Whether `map` has `look`. `official` = an official map.
pub fn support(look: &Look, map: &str, official: bool) -> Support {
    if look.vision_sets.iter().any(|(m, _)| *m == map) {
        Support::Yes
    } else if official {
        Support::No
    } else {
        Support::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_are_known_for_their_official_maps() {
        let bw = look("bw").unwrap();
        assert_eq!(support(bw, "zm_zod", true), Support::Yes);
        assert_eq!(support(bw, "zm_theater", true), Support::Yes);
        assert_eq!(support(bw, "zm_factory", true), Support::No);
        assert_eq!(support(bw, "zm_somemap", false), Support::Unknown);
        assert_eq!(support(look("negative").unwrap(), "zm_zod", true), Support::No);
        assert!(look("sepia").is_none() && look("").is_none());
        for (i, a) in LOOKS.iter().enumerate() {
            assert!(!a.vision_sets.is_empty());
            assert!(LOOKS[i + 1..].iter().all(|b| b.name != a.name));
        }
    }
}
