//! Saved games. The menu script writes them through BOIII's own file
//! functions into `<server>\boiii\scriptdata\servermaker\save_<slot>.txt`:
//!
//! ```text
//! BSMSAVE;1
//! map;zm_zod
//! round;12
//! power;1
//! player;<points>;<perk,perk,...|->;<weapon:clip:stock,...|->;<name>
//! ```
//!
//! This module only reads, lists and deletes them; loading happens inside the
//! game (the host app tells the script which slot to continue from).

use crate::error::{io_ctx, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SLOTS: [&str; 5] = ["1", "2", "3", "auto", BEFORE];
/// The last autosave of the game before. This program puts it there when a new
/// game starts.
pub const BEFORE: &str = "before";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPlayer {
    pub name: String,
    pub points: u32,
    pub perks: usize,
    pub weapons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    pub slot: String,
    pub map: String,
    pub round: u32,
    pub power: bool,
    pub players: Vec<SavedPlayer>,
    /// When the file was last written (seconds since 1970; 0 if unknown).
    pub when: u64,
}

pub fn dir(server_dir: &Path) -> PathBuf {
    server_dir.join("boiii").join("scriptdata").join("servermaker")
}

pub fn file(server_dir: &Path, slot: &str) -> PathBuf {
    dir(server_dir).join(format!("save_{slot}.txt"))
}

pub fn valid_slot(slot: &str) -> bool {
    SLOTS.contains(&slot)
}

/// Reads one save file's text. None if it is not a save.
pub fn parse(slot: &str, text: &str) -> Option<Save> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next()? != "BSMSAVE;1" {
        return None;
    }
    let mut save = Save {
        slot: slot.to_string(),
        map: String::new(),
        round: 0,
        power: false,
        players: Vec::new(),
        when: 0,
    };
    let mut have_power = false;
    for line in lines {
        let f: Vec<&str> = line.split(';').collect();
        match f.as_slice() {
            ["map", map, ..] => save.map = map.to_string(),
            ["round", round] => save.round = round.parse().ok()?,
            ["power", power @ ("0" | "1")] => {
                have_power = true;
                save.power = *power == "1";
            }
            ["player", points, perks, weapons, name @ ..] if !name.is_empty() => {
                let list = |s: &str| -> Vec<String> {
                    if s == "-" {
                        Vec::new()
                    } else {
                        s.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect()
                    }
                };
                save.players.push(SavedPlayer {
                    name: name.join(";"),
                    points: points.parse().unwrap_or(0),
                    perks: list(perks).len(),
                    weapons: list(weapons)
                        .iter()
                        .map(|w| w.split(':').next().unwrap_or_default().to_string())
                        .collect(),
                });
            }
            ["player" | "power" | "round", ..] => return None,
            _ => {}
        }
    }
    (!save.map.is_empty() && save.round > 0 && (save.players.is_empty() || have_power)).then_some(save)
}

/// Quick resume is stricter than the manual slot browser. Avoid offering a
/// partial autosave while the game is still writing it.
pub fn latest(saves: &[Save], installed: impl Fn(&str) -> bool) -> Option<&Save> {
    saves
        .iter()
        .filter(|s| {
            valid_slot(&s.slot) && s.when > 0 && s.round > 0 && !s.players.is_empty() && installed(&s.map)
        })
        .max_by_key(|s| s.when)
}

pub fn compatible(settings: &crate::settings::Settings, save: &Save) -> bool {
    settings.rotation.first().is_none_or(|first| first == &save.map)
        && (settings.continue_save.is_empty() || settings.continue_save == save.slot)
}

/// Re-read the previewed slot before changing the host settings. The game
/// can overwrite auto on the next round, so keep a copy outside its slot list.
pub fn backup_resume(server: &Path, selected: &Save) -> Result<PathBuf> {
    let changed =
        || crate::Error::other("The save changed or is incomplete. Check Saved games and try again.");
    if !valid_slot(&selected.slot) || selected.players.is_empty() || selected.round == 0 {
        return Err(changed());
    }
    let path = file(server, &selected.slot);
    let text = io_ctx(fs::read_to_string(&path), "read", &path)?;
    let mut current = parse(&selected.slot, &text).ok_or_else(changed)?;
    current.when = selected.when;
    if &current != selected {
        return Err(changed());
    }
    let backup = dir(server).join(format!("before_resume_{}.txt", selected.slot));
    crate::fsutil::write_whole(&backup, &text)?;
    Ok(backup)
}

/// All saves in the server folder, slot 1, 2, 3, then the autosave and the one
/// before it, unless that is the same.
///
/// One that another program holds for longer is left out: for a look only.
pub fn list(server_dir: &Path) -> Vec<Save> {
    in_order(SLOTS.iter().filter_map(|slot| read(server_dir, slot).ok().flatten()).collect())
}

/// The same for whoever goes on from the newest: an error if one of them
/// cannot be read, because that may be the newest.
pub fn list_all(server_dir: &Path) -> Result<Vec<Save>> {
    let saves = SLOTS.iter().map(|slot| read(server_dir, slot)).collect::<Result<Vec<_>>>()?;
    Ok(in_order(saves.into_iter().flatten().collect()))
}

/// None: there is none, or it is not a save.
fn read(server_dir: &Path, slot: &str) -> Result<Option<Save>> {
    let path = file(server_dir, slot);
    let Some(text) = text_of(&path)? else { return Ok(None) };
    let Some(mut save) = parse(slot, &text) else { return Ok(None) };

    save.when = fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Ok(Some(save))
}

/// None if there is no such file.
fn text_of(path: &Path) -> Result<Option<String>> {
    match crate::fsutil::read(path) {
        Ok(text) => Ok(Some(String::from_utf8_lossy(&text).into_owned())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => io_ctx(Err(e), "read", path),
    }
}

fn in_order(mut saves: Vec<Save>) -> Vec<Save> {
    let auto = saves.iter().find(|save| save.slot == "auto").cloned();
    saves.retain(|save| save.slot != BEFORE || auto != Some(Save { slot: "auto".into(), ..save.clone() }));
    saves
}

/// Copies the autosave to the slot [`BEFORE`]. None if there is none, or if it
/// is there already.
pub(crate) fn keep_auto(server_dir: &Path) -> Result<Option<Save>> {
    let (auto, before) = (file(server_dir, "auto"), file(server_dir, BEFORE));
    let Some(save) = text_of(&auto)?.and_then(|text| parse(BEFORE, &text)) else {
        return Ok(None);
    };
    // The copy has the time of the original.
    Ok(crate::fsutil::copy_if_different(&auto, &before, true, &mut |_| {})?.then_some(save))
}

pub fn delete(server_dir: &Path, slot: &str) -> Result<bool> {
    let path = file(server_dir, slot);
    if !valid_slot(slot) || !path.exists() {
        return Ok(false);
    }
    io_ctx(fs::remove_file(&path), "delete", &path)?;
    Ok(true)
}

/// "3 minutes ago" style text for when a save was made.
pub fn age_text(when: u64) -> String {
    if when == 0 {
        return "-".into();
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(when);
    let s = now.saturating_sub(when);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        _ => crate::scores::date_text(when),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: &str = "BSMSAVE;1\nmap;zm_zod\nround;12\npower;1\nplayer;18450;specialty_armorvest,specialty_fastreload,;ar_standard_upgraded:30:240,pistol_standard:12:80,;kops\nplayer;500;-;-;a;b\n";

    #[test]
    fn reads_a_save() {
        let s = parse("1", SAVE).unwrap();
        assert_eq!((s.map.as_str(), s.round, s.power, s.players.len()), ("zm_zod", 12, true, 2));
        assert_eq!(
            s.players[0],
            SavedPlayer {
                name: "kops".into(),
                points: 18450,
                perks: 2,
                weapons: vec!["ar_standard_upgraded".into(), "pistol_standard".into()]
            }
        );
        assert_eq!(s.players[1].name, "a;b", "a ';' in a name is kept");
        assert_eq!((s.players[1].perks, s.players[1].weapons.len()), (0, 0));
        assert!(parse("1", "not a save").is_none());
        assert!(parse("1", "BSMSAVE;1\nround;3\n").is_none(), "a save needs a map");
    }

    #[test]
    fn resume_skips_unavailable_maps_and_protects_the_previous_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let server = tmp.path();
        fs::create_dir_all(dir(server)).unwrap();
        fs::write(file(server, "auto"), SAVE).unwrap();
        let mut saves = list(server);
        let mut missing = saves[0].clone();
        missing.map = "missing".into();
        missing.when += 1;
        saves.push(missing);
        let selected = latest(&saves, |m| m == "zm_zod").unwrap();
        let copy = backup_resume(server, selected).unwrap();
        assert_eq!(list(server).len(), 1);
        fs::write(file(server, "auto"), SAVE.replace("round;12", "round;13")).unwrap();
        assert!(backup_resume(server, selected).is_err());
        assert_eq!(fs::read_to_string(copy).unwrap(), SAVE);
        assert!(parse("1", "BSMSAVE;1\nmap;zm_zod\nround;bad\n").is_none());
        assert!(latest(&saves, |_| false).is_none());
    }

    /// Or an old save would be taken for the newest, and the new game would
    /// write over the autosave.
    #[test]
    fn a_save_that_is_held_is_not_taken_for_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let server = tmp.path();
        fs::create_dir_all(dir(server)).unwrap();
        fs::write(file(server, "1"), SAVE).unwrap();
        assert_eq!(list_all(server).unwrap().len(), 1);
        fs::write(file(server, "auto"), SAVE).unwrap();
        let held = crate::fsutil::open_alone(&file(server, "auto")).unwrap();
        assert!(list_all(server).is_err() && keep_auto(server).is_err());
        assert_eq!(list(server).len(), 1);
        drop(held);
        assert!(keep_auto(server).unwrap().is_some());
    }

    #[test]
    fn lists_and_deletes_in_slot_order() {
        let tmp = tempfile::tempdir().unwrap();
        let server = tmp.path();
        assert!(list(server).is_empty());
        fs::create_dir_all(dir(server)).unwrap();
        fs::write(file(server, "auto"), SAVE.replace("round;12", "round;14")).unwrap();
        fs::write(file(server, "2"), SAVE).unwrap();
        fs::write(dir(server).join("save_evil.txt"), SAVE).unwrap();
        fs::write(file(server, "3"), "garbage").unwrap();
        let saves = list(server);
        assert_eq!(
            saves.iter().map(|s| (s.slot.as_str(), s.round)).collect::<Vec<_>>(),
            vec![("2", 12), ("auto", 14)]
        );
        assert!(saves.iter().all(|s| s.when > 0));
        assert!(delete(server, "2").unwrap());
        assert!(!delete(server, "2").unwrap());
        assert!(!delete(server, "evil").unwrap(), "only the known slots can be deleted");
        assert!(dir(server).join("save_evil.txt").exists());
        assert_eq!(list(server).len(), 1);
        assert_eq!(age_text(0), "-");
    }
}
