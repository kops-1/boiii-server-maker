//! Setup: server files, the BOIII client, Zombies files, workshop content
//! and the config, in that order. Every step is skipped when already done.

use super::*;

#[derive(Debug, Clone, Copy)]
pub struct SetupOptions {
    /// Download `boiii.exe` when no copy is found on this PC.
    pub download_client: bool,
    /// Compare the content of the game files with their source (the Steam
    /// server install and the game) and copy damaged ones again. Slower: it
    /// reads every file. Without it only missing files and wrong sizes are
    /// noticed.
    pub repair: bool,
}

impl Default for SetupOptions {
    fn default() -> Self {
        SetupOptions { download_client: true, repair: false }
    }
}

/// Files whose content never changes after install, so a difference from
/// the source means damage. Logs, player data and `boiii.exe` (which updates
/// itself) are not in this group.
pub(super) fn is_static_game_file(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name == CLIENT_EXE {
        return false;
    }
    matches!(
        path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(),
        Some("ff" | "fd" | "xpak" | "exe" | "dll" | "bmp" | "sabs" | "sabl")
    )
}

/// Game files in the server folder that are plainly damaged (they start with
/// zero bytes, as after a power loss during or right after a copy). A quick
/// look at the files this start needs; `Repair` does the full comparison.
pub fn damaged_files(env: &Env, map_file: Option<&Path>) -> Vec<PathBuf> {
    let zone = env.zone_dir();
    let mut candidates: Vec<PathBuf> = ZM_REQUIRED.iter().map(|f| zone.join(f)).collect();
    candidates.push(env.server_dir.join(SERVER_EXE));
    candidates.push(env.client_exe());
    if let Some(m) = map_file {
        candidates.push(m.to_path_buf());
    }
    candidates.into_iter().filter(|p| fsutil::looks_zeroed(p)).collect()
}

/// Where the `.ff` of the selected map is read from by the server.
pub fn map_file(env: &Env, sel: &Selection) -> PathBuf {
    match sel.map.kind {
        content::Kind::OfficialMap => env.zone_dir().join(format!("{}.ff", sel.map.name)),
        // Through the link, which can lead to a folder of the user's choice.
        _ => {
            let file = content::server_link(&env.server_dir, &sel.map).join(sel.map.main_file());
            if file.is_file() {
                file
            } else {
                sel.map.path.join(sel.map.main_file())
            }
        }
    }
}

/// Says in the log how far a long copy is, every few seconds.
struct Progress<'a> {
    log: &'a dyn Fn(&str),
    /// Bytes to copy; 0 if that is not known.
    total: u64,
    copied: u64,
    files: u64,
    last: Instant,
}

impl<'a> Progress<'a> {
    fn new(total: u64, log: &'a dyn Fn(&str)) -> Progress<'a> {
        Progress { log, total, copied: 0, files: 0, last: Instant::now() }
    }

    fn step(&mut self, file: &Path, bytes: u64) {
        self.copied += bytes;
        self.files += u64::from(bytes == 0);
        if self.last.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last = Instant::now();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let how_far = match self.total {
            0 => format!("{} files", self.files),
            total => format!("{} of {}", size_text(self.copied.min(total)), size_text(total)),
        };
        (self.log)(&format!("  ... {how_far}, now {name}"));
    }
}

/// The Zombies files of the game, as (in the game, in the server folder).
pub(super) fn zombies_files(env: &Env) -> Vec<(PathBuf, PathBuf)> {
    let Some(game_zone) = env.game_dir.as_ref().map(|g| g.join("zone")) else { return Vec::new() };
    let names = list_zm_files(&game_zone);
    names.iter().map(|n| (game_zone.join(n), env.zone_dir().join(n))).collect()
}

fn zombies_bytes_missing(env: &Env) -> u64 {
    zombies_files(env).iter().map(|(from, to)| fsutil::bytes_missing(from, to)).sum()
}

/// Says so before a copy that would fill the drive.
pub(crate) fn need_room(folder: &Path, needed: u64, free: Option<u64>) -> Result<()> {
    /// Windows itself and the server's logs need some too.
    const RESERVE: u64 = 500 * 1024 * 1024;
    match free {
        Some(free) if needed > 0 && free < needed + RESERVE => Err(Error::Other(format!(
            "There is not enough room on the drive of the server folder ({}): {} are needed and {} are free. \
             Make room there, or choose a server folder on another drive, then try again.",
            folder.display(),
            size_text(needed + RESERVE),
            size_text(free)
        ))),
        _ => Ok(()),
    }
}

/// An error if setup cannot get the server files into place, because they are
/// nowhere on this PC, or not completely. The game comes first: without it,
/// these 5 GB are of no use.
pub fn server_files_at_hand(env: &Env) -> Result<()> {
    let missing = missing_required(&env.zone_dir());
    if env.game_dir.is_none() && !missing.is_empty() {
        return Err(need_game(&missing));
    }
    if env.has_server_files() {
        return Ok(());
    }
    if let Some(unfinished) = steam::unfinished_app(&env.libraries, steam::APP_BO3_SERVER) {
        let in_there = |src: &PathBuf| norm(src).starts_with(&norm(&unfinished));
        if env.steam_server_dir.as_ref().is_none_or(in_there) {
            return Err(Error::Other(
                "Steam has not finished installing the dedicated server yet. Look at Downloads in Steam, wait until it is done, then try again."
                    .into(),
            ));
        }
    }
    if env.steam_server_dir.is_some() {
        return Ok(());
    }
    Err(Error::NeedServerFiles(if env.steamcmd_stopped_early() {
        "The download of the server files with steamcmd did not finish. Press \"Download with steamcmd\" again: it goes on where it stopped."
            .into()
    } else {
        "The dedicated server files (Steam tool \"Call of Duty: Black Ops III - Unranked Dedicated Server\", \
         app 545990) are not on this PC."
            .into()
    }))
}

/// Step 1: the dedicated server files.
pub fn ensure_server_files(env: &Env, opts: SetupOptions, log: &dyn Fn(&str)) -> Result<()> {
    if let Some(g) = &env.game_dir {
        if norm(g) == norm(&env.server_dir) {
            return Err(Error::Other("The server folder must not be the Black Ops III game folder.".into()));
        }
    }
    if env.has_server_files() && !opts.repair {
        log(&format!("Server files present: {}", env.server_dir.display()));
        return Ok(());
    }
    server_files_at_hand(env)?;
    let Some(src) = &env.steam_server_dir else {
        log("Repair: the Steam install of the dedicated server is not on this PC, so the server's own files cannot be compared with it. The Zombies files are still compared with the game.");
        return Ok(());
    };
    if norm(src) == norm(&env.server_dir) {
        return Ok(());
    }
    let repairing = opts.repair && env.has_server_files();
    if repairing {
        log(&format!("Repair: comparing the server's game files with the Steam install at {} (this reads every file and can take a few minutes)...", src.display()));
    } else {
        log(&format!("Copying server files from the Steam install: {}", src.display()));
        log("Linked folders (workshop content, sounds) are linked again, not duplicated.");
    }
    let server_bytes = if repairing { 0 } else { fsutil::tree_bytes_missing(src, &env.server_dir) };
    if !repairing {
        let needed = server_bytes + zombies_bytes_missing(env);
        need_room(&env.server_dir, needed, fsutil::free_space(&env.server_dir))?;
    }
    let mut progress = Progress::new(server_bytes, log);
    // Behind a link the sounds are those of the game, and not to be written to.
    let snd = src.join("zone").join("snd");
    let snd_linked = fsutil::is_reparse_point(&env.zone_dir().join("snd"));
    let must_match = |file: &Path| is_static_game_file(file) && !(snd_linked && file.starts_with(&snd));
    let verify: Option<&dyn Fn(&Path) -> bool> = if opts.repair { Some(&must_match) } else { None };
    let stats = fsutil::copy_tree(src, &env.server_dir, verify, &mut |p, bytes| progress.step(p, bytes))?;
    for w in &stats.warnings {
        log(&format!("  note: {w}"));
    }
    if repairing {
        log(&format!(
            "Repair: {} damaged file{} replaced, {} missing file{} copied ({}).",
            stats.files_repaired,
            if stats.files_repaired == 1 { "" } else { "s" },
            stats.files_copied - stats.files_repaired,
            if stats.files_copied - stats.files_repaired == 1 { "" } else { "s" },
            size_text(stats.bytes_copied)
        ));
    } else {
        log(&format!(
            "Copied {} files ({}), {} already there, {} linked folders.",
            stats.files_copied,
            size_text(stats.bytes_copied),
            stats.files_skipped,
            stats.junctions_created
        ));
    }
    if let Some(root) = env.server_dir.parent() {
        crate::steamcmd::forget_download(root);
    }
    if !env.has_server_files() {
        return Err(Error::Other(format!(
            "{SERVER_EXE} is still missing in {} after the copy.",
            env.server_dir.display()
        )));
    }
    Ok(())
}

/// Step 2: `boiii.exe` inside the server folder. It is always started from
/// there by its full path, never through PATH (a stray copy in System32 would
/// otherwise win).
pub fn ensure_client(env: &Env, opts: SetupOptions, log: &dyn Fn(&str)) -> Result<()> {
    let dest = env.client_exe();
    end_broken_update(env, log);
    if dest.is_file() {
        if !fsutil::looks_zeroed(&dest) {
            log(&format!("BOIII client present: {}", dest.display()));
            note_client(env);
            return Ok(());
        }
        // Zero-filled: it can never start, so replace it.
        log("The BOIII client in the server folder is damaged; replacing it.");
        io_ctx(fs::remove_file(&dest), "remove", &dest)?;
    }
    // A scanner that took it away once does so again, a moment after it is back.
    let taken = client_is_gone(env);
    let patience = if taken { SCANNER } else { Duration::ZERO };
    if taken {
        log("boiii.exe was in the server folder and is gone. An antivirus program may have removed it.");
    }
    if let Some(src) = client_source(env).filter(|p| !fsutil::looks_zeroed(p)) {
        log(&format!("Copying the BOIII client from {}", src.display()));
        fsutil::copy_file(&src, &dest, &mut |_| {})?;
        antivirus::stays(&dest, patience)?;
        note_client(env);
        return Ok(());
    }
    if !opts.download_client {
        return Err(Error::NeedClient(format!(
            "boiii.exe was not found. Download it from {} and put it in {}.",
            crate::download::CLIENT_PAGE,
            env.server_dir.display()
        )));
    }
    crate::download::fetch_client(&dest, &env.data_dir.join("tmp"), log)?;
    log(&format!("BOIII client saved to {}", dest.display()));
    antivirus::stays(&dest, patience)?;
    note_client(env);
    Ok(())
}

/// How long a scanner gets to take the program away again.
const SCANNER: Duration = Duration::from_secs(4);

/// Holds the path of `boiii.exe` once it was in the server folder.
fn client_note(env: &Env) -> PathBuf {
    env.data_dir.join("boiii-was-here.txt")
}

/// Only helps to say later what went wrong, so an error is no reason to stop.
pub(super) fn note_client(env: &Env) {
    let (note, exe) = (client_note(env), env.client_exe().display().to_string());
    if !fs::read_to_string(&note).is_ok_and(|before| before == exe) {
        let _ = fs::create_dir_all(&env.data_dir).map(|()| fsutil::write_whole(&note, &exe));
    }
}

/// `boiii.exe` was in the server folder, which is still there without it.
pub(super) fn client_is_gone(env: &Env) -> bool {
    let exe = env.client_exe();
    let was_here = fs::read_to_string(client_note(env)).is_ok_and(|note| note == exe.display().to_string());
    was_here && env.has_server_files() && !exe.exists() && !outdated_exe(env).exists()
}

/// Step 3: Zombies fast files (`*zm_*.ff`, `*zm_*.fd`) from the user's own
/// game install, plus a link to the game's sound folder.
pub fn copy_zombies_files(env: &Env, opts: SetupOptions, log: &dyn Fn(&str)) -> Result<()> {
    let zone = env.zone_dir();
    io_ctx(fs::create_dir_all(&zone), "create", &zone)?;
    match &env.game_dir {
        Some(game) => {
            let game_zone = game.join("zone");
            let files = zombies_files(env);
            if files.is_empty() {
                log(&format!(
                    "No Zombies files in {}. Is the Zombies content installed in Steam?",
                    game_zone.display()
                ));
            }
            let (mut copied, mut bytes) = (0u32, 0u64);
            let missing = zombies_bytes_missing(env);
            need_room(&zone, missing, fsutil::free_space(&zone))?;
            let mut progress = Progress::new(missing, log);
            for (from, to) in &files {
                let name = from.file_name().unwrap_or_default().to_string_lossy();
                let len = fs::metadata(from).map(|m| m.len()).unwrap_or(0);
                let present = fs::metadata(to).map(|m| m.is_file() && m.len() == len).unwrap_or(false);
                // A file that starts with zeros is damaged whatever its size says.
                let check_content = opts.repair || (present && fsutil::looks_zeroed(to));
                if fsutil::copy_if_different(from, to, check_content, &mut |n| progress.step(from, n))? {
                    log(&format!(
                        "  {} {name} ({})",
                        if present { "replaced damaged" } else { "copied" },
                        size_text(len)
                    ));
                    copied += 1;
                    bytes += len;
                }
            }
            log(&format!(
                "Zombies files: {} found in the game, {copied} copied ({}).",
                files.len(),
                size_text(bytes)
            ));

            let snd_src = game_zone.join("snd");
            let snd_dst = zone.join("snd");
            // A link left pointing at a game folder that was moved is made again.
            if snd_src.is_dir() && fsutil::remove_dangling_link(&snd_dst).unwrap_or(false) {
                log("Replacing the broken link to the game's sound folder.");
            }
            if snd_src.is_dir() && fs::symlink_metadata(&snd_dst).is_err() {
                match fsutil::make_junction(&snd_src, &snd_dst) {
                    Ok(()) => log("Linked the game's sound folder into the server."),
                    Err(e) => {
                        log(&format!("  note: could not link the sound folder ({e}). The server still runs."))
                    }
                }
            }
        }
        None => log("Black Ops III was not found, so no Zombies files were copied."),
    }
    let missing = missing_required(&zone);
    if !missing.is_empty() {
        let msg = zombies_files_missing(&missing);
        return Err(match env.game_dir {
            Some(_) if steam::unfinished_app(&env.libraries, steam::APP_BO3).is_some() => Error::Other(format!("{msg} Steam has not finished installing Black Ops III yet. Look at Downloads in Steam, wait until it is done, then try again.")),
            Some(_) => Error::Other(format!("{msg} Verify the Black Ops III files in Steam (Properties > Installed Files) and make sure Zombies is installed.")),
            None => need_game(&missing),
        });
    }
    Ok(())
}

fn zombies_files_missing(missing: &[&str]) -> String {
    format!("Zombies files missing in the server folder: {}.", missing.join(", "))
}

fn need_game(missing: &[&str]) -> Error {
    Error::NeedGame(format!(
        "{} Black Ops III was not found on this PC: install it in Steam or choose its folder.",
        zombies_files_missing(missing)
    ))
}

/// Sound banks every Zombies map loads.
const ZM_COMMON_SOUNDS: [&str; 3] = ["zm_common", "zm_levelcommon", "zm_patch"];

/// The dedicated server brings its own `zone\snd` folder, which has only the
/// common banks; a map whose banks are missing stops loading with "sound bank
/// ... failed to load". This copies the game's banks for the maps the server
/// plays when they are missing or not the same there, and the common ones when
/// they are missing or zero-filled.
/// When `snd` is a link, nothing is copied into the folder it leads to: if
/// banks are missing there, the link is made to lead to the game's folder.
pub fn ensure_map_sounds(env: &Env, log: &dyn Fn(&str)) -> Result<()> {
    map_sounds(env, false, log)
}

/// `repair`: compares all of the content of the maps' banks, not only size and end.
fn map_sounds(env: &Env, repair: bool, log: &dyn Fn(&str)) -> Result<()> {
    let Some(game) = &env.game_dir else { return Ok(()) };
    let src = game.join("zone").join("snd");
    let dst = env.zone_dir().join("snd");
    let linked = fsutil::is_reparse_point(&dst);
    if !src.is_dir() || !(linked || dst.is_dir()) {
        return Ok(());
    }
    let mut wanted: Vec<String> = ZM_COMMON_SOUNDS.iter().map(|s| s.to_string()).collect();
    for map in env.settings.play_list().into_iter().chain(map_of_the_save(env)) {
        let map = map.to_ascii_lowercase();
        wanted.push(format!("{map}_patch"));
        wanted.push(map);
    }
    if linked {
        if fsutil::link_target(&dst).is_some_and(|to| norm(&to) == norm(&src)) {
            return Ok(());
        }
        return if lacks_sounds(&src, &dst, &wanted, repair) {
            relink_sounds(&src, &dst, log)
        } else {
            Ok(())
        };
    }
    let (copied, bytes) = copy_zm_sounds(&src, &dst, &wanted, repair, log)?;
    if copied > 0 {
        log(&format!("Zombies sound files: {copied} copied ({}).", fsutil::size_text(bytes)));
    }
    Ok(())
}

/// Whether a bank in `src` (and its language folders) that is in `wanted` is
/// missing or zero-filled in `dst`, or one of a map that has another size there
/// (with `repair`: other content).
fn lacks_sounds(src: &Path, dst: &Path, wanted: &[String], repair: bool) -> bool {
    fs::read_dir(src).into_iter().flatten().flatten().any(|entry| {
        let Ok(kind) = entry.file_type() else { return false };
        let (from, to) = (entry.path(), dst.join(entry.file_name()));
        if kind.is_dir() {
            return lacks_sounds(&from, &to, wanted, repair);
        }
        if !kind.is_file() || !is_wanted_bank(&entry.file_name(), wanted) {
            return false;
        }
        let size = |file: &Path| fs::metadata(file).map(|m| m.len()).ok();
        let another =
            || size(&from) != size(&to) || (repair && !fsutil::files_equal(&from, &to).unwrap_or(true));
        !to.is_file()
            || (!fsutil::looks_zeroed(&from)
                && (fsutil::looks_zeroed(&to) || (!is_common_bank(&entry.file_name()) && another())))
    })
}

/// The dedicated server has common banks of its own, which need not be the
/// ones of the game.
fn is_common_bank(name: &std::ffi::OsStr) -> bool {
    is_wanted_bank(name, &ZM_COMMON_SOUNDS.map(String::from))
}

/// Makes the link `dst` lead to `src`. It can still lead to a copy of the
/// game that was used before and has only some of the banks. That folder is
/// left as it is; only the link to it is removed.
fn relink_sounds(src: &Path, dst: &Path, log: &dyn Fn(&str)) -> Result<()> {
    let before = fsutil::link_target(dst);
    io_ctx(fs::remove_dir(dst), "remove the old link", dst)?;
    match fsutil::make_junction(src, dst) {
        Ok(()) => log(&format!(
            "The server's sound folder was a link to {}, where sounds of the map are missing or of another version. It leads to {} now.",
            before.as_deref().unwrap_or(Path::new("another folder")).display(),
            src.display()
        )),
        Err(e) => {
            if let Some(before) = before {
                let _ = fsutil::make_junction(&before, dst);
            }
            log(&format!("  note: could not link the sound folder ({e})."));
        }
    }
    Ok(())
}

/// Whether the name of a sound file before its first dot is in `wanted`.
fn is_wanted_bank(name: &std::ffi::OsStr, wanted: &[String]) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    let bank = name.split('.').next().unwrap_or("");
    wanted.iter().any(|w| w == bank)
}

/// Copies the banks in `src` (and its language folders) whose name before the
/// first dot is in `wanted`, when missing or zero-filled in `dst`, and those of
/// maps also when they differ. Returns (files copied, bytes).
fn copy_zm_sounds(
    src: &Path,
    dst: &Path,
    wanted: &[String],
    repair: bool,
    log: &dyn Fn(&str),
) -> Result<(u32, u64)> {
    let (mut copied, mut bytes) = (0u32, 0u64);
    for entry in fs::read_dir(src).into_iter().flatten().flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let name = entry.file_name();
        let from = entry.path();
        let to = dst.join(&name);
        if kind.is_dir() {
            let (c, b) = copy_zm_sounds(&from, &to, wanted, repair, log)?;
            copied += c;
            bytes += b;
        } else if kind.is_file() && is_wanted_bank(&name, wanted) {
            let present = to.is_file();
            let zeroed = present && fsutil::looks_zeroed(&to);
            // A damaged bank of the game is not worth it either.
            if present && !zeroed && (is_common_bank(&name) || fsutil::looks_zeroed(&from)) {
                continue;
            }
            let len = fs::metadata(&from).map(|m| m.len()).unwrap_or(0);
            if fsutil::copy_if_different(&from, &to, repair || zeroed, &mut |_| {})? {
                log(&format!(
                    "  {} sound {} ({})",
                    if present { "replaced" } else { "copied" },
                    name.to_string_lossy(),
                    fsutil::size_text(len)
                ));
                copied += 1;
                bytes += len;
            }
        }
    }
    Ok((copied, bytes))
}

/// The map of the saved game that this start goes on with. A save can only be
/// loaded on its own map.
fn map_of_the_save(env: &Env) -> Option<String> {
    let slot = &env.settings.continue_save;
    let save = crate::saves::list(&env.server_dir).into_iter().find(|save| save.slot == *slot)?;
    // Without the menu's script nothing is loaded.
    let out = config::is_out(&left_out::list(&env.data_dir, &env.settings), &Part::Menu);
    (!out).then(|| save.map.to_lowercase())
}

/// Puts the map of a saved game first, for this one start. The rotation goes on
/// after it.
fn begin_with_the_save(
    env: &Env,
    found: &Content,
    sel: Selection,
    map: &str,
    log: &dyn Fn(&str),
) -> Result<Selection> {
    let saved = content::select(found, map, "")?.map;
    let mut all: Vec<content::Item> = sel.all_maps().cloned().collect();
    log(&format!("The saved game is on {}, so this start begins there.", saved.label()));
    let now = rotation_index(env) % all.len();
    // A map can be in the rotation twice: then it is the one that was played.
    let at =
        if all[now].name == saved.name { Some(now) } else { all.iter().position(|m| m.name == saved.name) };
    let by_tool = tool_rotates(&sel);
    match at {
        Some(at) if by_tool => {
            set_rotation_index(env, at)?;
            return Ok(sel);
        }
        Some(at) => all.rotate_left(at),
        // The game can only go on from one of its own maps, see `tool_rotates`.
        None if all.len() > 1 && !by_tool && saved.kind == content::Kind::OfficialMap => all.insert(0, saved),
        None => {
            if all.len() > 1 {
                log(if by_tool {
                    "It is not in the rotation, which goes on after this game."
                } else {
                    "It is not in the rotation, which goes on when the server is started again."
                });
            }
            all = vec![saved];
        }
    }
    let first = all.remove(0);
    Ok(Selection { map: first, more: all, ..sel })
}

/// Finds the chosen map and mod and links all workshop content into the
/// server folder.
pub fn prepare_content(env: &Env, log: &dyn Fn(&str)) -> Result<Selection> {
    let found = env.content();
    let linked = content::link_workshop(&env.server_dir, &found, log);
    if linked > 0 {
        log(&format!(
            "Linked {linked} workshop item{} into the server folder (nothing copied).",
            if linked == 1 { "" } else { "s" }
        ));
    }
    let mut sel = content::select_list(&found, &env.settings.play_list(), &env.settings.mod_id)?;
    for name in &sel.missing {
        log(&format!("The map {name} of the rotation is not on this PC any more, so it is left out."));
    }
    if let Some(map) = map_of_the_save(env) {
        sel = begin_with_the_save(env, &found, sel, &map, log)?;
    }
    if !sel.more.is_empty() {
        log(&format!(
            "Rotation: {}",
            sel.all_maps().map(|m| m.name.as_str()).collect::<Vec<_>>().join(" > ")
        ));
    }
    if tool_rotates(&sel) {
        // The game crashes when it changes away from a workshop map, so the
        // server is given one map at a time and restarted for the next.
        let all: Vec<content::Item> = sel.all_maps().cloned().collect();
        let index = rotation_index(env) % all.len();
        log(&format!("Map {} of {} in the rotation. This program restarts the server on the next map when a game ends.", index + 1, all.len()));
        sel = Selection {
            map: all[index].clone(),
            mod_item: sel.mod_item,
            more: Vec::new(),
            missing: Vec::new(),
        };
    }
    log(&format!(
        "Map: {}{}",
        sel.map.label(),
        sel.mod_item.as_ref().map(|m| format!("   Mod: {}", m.label())).unwrap_or_default()
    ));
    Ok(sel)
}

/// Step 4: write the config files. Returns the password of the server's
/// remote console: the one from the user's own config, or a new one.
pub fn write_config(env: &Env, sel: &Selection, log: &dyn Fn(&str)) -> Result<String> {
    let zone = env.zone_dir();
    let own = fs::read(zone.join(CUSTOM_CFG_NAME)).unwrap_or_default();
    let console_password = match crate::rcon::password_in(&String::from_utf8_lossy(&own)) {
        Some(own) => own,
        None => crate::rcon::new_password()?,
    };
    let mut settings = env.settings.clone();
    if config::is_out(&left_out::list(&env.data_dir, &settings), &Part::Players) {
        // Without the script, the game has room for no more.
        settings.max_players = 4;
    }
    let text = config_text(&settings, sel, &console_password, crate::public::is_announced(env))?;
    io_ctx(fs::create_dir_all(&zone), "create", &zone)?;
    let path = env.cfg_path();
    io_ctx(fs::write(&path, text), "write", &path)?;
    let custom = zone.join(CUSTOM_CFG_NAME);
    if !custom.exists() || wiped_text(&custom) {
        fsutil::write_whole(&custom, "// Your own server settings. Boiii Server Maker never overwrites this file.\n// Example:  set scr_firstGumFree \"0\"\n")?;
    } else if let Some(why) = unreadable_config(env) {
        log(&format!("WARNING: {why}"));
    }
    log(&format!(
        "Config written: {} (map {}, port {})",
        path.display(),
        env.settings.map,
        env.settings.port
    ));
    Ok(console_password)
}

pub(super) fn damaged_error(damaged: &[PathBuf]) -> Error {
    Error::Other(format!(
        "These files in the server folder are damaged (empty content, usually after a power cut or a full disk): {}. \
         Use \"Repair files\" (command line: bsm setup --repair). For a workshop map, let Steam verify or download it again.",
        damaged.iter().map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).collect::<Vec<_>>().join(", ")
    ))
}

/// True if a small text file has been wiped by a power cut: nothing but zero
/// bytes. Single ones say nothing, a text in UTF-16 has them too.
pub(super) fn wiped_text(path: &Path) -> bool {
    fs::read(path).is_ok_and(|b| !b.is_empty() && b.iter().all(|b| *b == 0))
}

/// Why BOIII does not read the user's own settings, if it does not. Windows
/// PowerShell adds lines in UTF-16, and Notepad can save a file that way. For
/// the game, a text ends at the first zero byte.
pub(super) fn unreadable_config(env: &Env) -> Option<String> {
    let path = env.zone_dir().join(CUSTOM_CFG_NAME);
    let text = fs::read(&path).ok()?;
    let utf16 = text.contains(&0) || text.starts_with(b"\xFF\xFE") || text.starts_with(b"\xFE\xFF");
    (utf16 && !wiped_text(&path)).then(|| {
        format!(
            "BOIII cannot read all of your own settings in {}, because the file or a part of it is saved as \
             UTF-16. Open it in Notepad, remove what looks odd, and save it with File > Save as, Encoding: UTF-8.",
            path.display()
        )
    })
}

/// BOIII can launch without this file but cannot start a game.
pub(super) fn ensure_playlist(env: &Env, log: &dyn Fn(&str)) -> Result<()> {
    let relative = Path::new("machinecfg").join("playlists.info");
    let target = env.server_dir.join(&relative);
    let present = |p: &Path| p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0);
    if present(&target) {
        return Ok(());
    }
    let source = env.steam_server_dir.as_ref().map(|root| root.join(&relative));
    let Some(source) = source.filter(|p| present(p)) else {
        return Err(Error::other("Missing machinecfg/playlists.info. Verify the Black Ops III Unranked Dedicated Server files in Steam and start again."));
    };
    let folder = env.server_dir.join("machinecfg");
    io_ctx(fs::create_dir_all(&folder), "create", &folder)?;
    fsutil::copy_file(&source, &target, &mut |_| {})?;
    log("Restored playlists.info from the Steam dedicated server.");
    Ok(())
}

/// Runs all setup steps, skipping finished work.
pub fn run_setup(env: &Env, opts: SetupOptions, log: &dyn Fn(&str)) -> Result<()> {
    log(&format!("Server folder: {}", env.server_dir.display()));
    if opts.repair && status(env).state != State::Stopped {
        return Err(Error::Other(
            "Stop the server first, then repair: files in use cannot be replaced safely.".into(),
        ));
    }
    ensure_server_files(env, opts, log)?;
    ensure_client(env, opts, log)?;
    copy_zombies_files(env, opts, log)?;
    map_sounds(env, opts.repair, log)?;
    let sel = prepare_content(env, log)?;
    let damaged = damaged_files(env, Some(&map_file(env, &sel)));
    if !damaged.is_empty() {
        return Err(damaged_error(&damaged));
    }
    install_scripts(env, log)?;
    write_config(env, &sel, log)?;
    if opts.download_client {
        // The next start tries again, and cannot go on without.
        if let Err(e) = fetch_boiii_files(env, log) {
            log(&format!("Note: {e}"));
        }
    }
    log("Setup complete.");
    Ok(())
}

pub(super) fn fetch_boiii_files(env: &Env, log: &dyn Fn(&str)) -> Result<()> {
    let own = env.server_dir.join(LOBBY_SCRIPT_REL);
    let own = own.is_file() && !wiped_text(&own);
    boiii_files::fetch_if_missing(&env.boiii_dir, &env.data_dir.join("tmp"), own, log)?;
    remove_old_lobby_script(env, log);
    Ok(())
}

/// SHA-256 of the lobby script that versions before 1.0 put into the server's
/// folder, with line ends of one and of two characters.
const OLD_LOBBY_SCRIPT: [&str; 2] = [
    "73a61ac7fb13fdbb24fb624ea6819f7457eba3d59dcf2bb8de73379a8bc1607c",
    "a4b861faa144f5ccc7132b921cbd3f65fa4f0941c753f141fb2d49a5c762246f",
];

pub(super) fn is_old_lobby_script(text: &[u8]) -> bool {
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(text).iter().map(|b| format!("{b:02x}")).collect();
    OLD_LOBBY_SCRIPT.contains(&hash.as_str())
}

/// Takes that script away, or what a power cut has left of it, once BOIII's own
/// is there. One that the user changed stays.
/// It does no harm either, so an error is no reason to stop.
fn remove_old_lobby_script(env: &Env, log: &dyn Fn(&str)) {
    let old = env.server_dir.join(LOBBY_SCRIPT_REL);
    let ours = || fs::read(&old).is_ok_and(|text| is_old_lobby_script(&text)) || wiped_text(&old);
    if !boiii_files::has_lobby_script(&env.boiii_dir) || !ours() || fs::remove_file(&old).is_err() {
        return;
    }
    // Its folders too, if nothing else is in them.
    for folder in old.ancestors().skip(1).take(2) {
        let _ = fs::remove_dir(folder);
    }
    log("The old lobby script was removed from the server folder: BOIII brings its own.");
}

/// Unpacks a BOIII data archive (such as `boiii-server-files.zip`) into
/// `%LOCALAPPDATA%\boiii`, for PCs where BOIII cannot download it itself.
pub fn import_boiii_data(zip_path: &Path, boiii_dir: &Path, work_dir: &Path) -> Result<u64> {
    let tmp = work_dir.join("boiii-data-import");
    if tmp.exists() {
        io_ctx(fs::remove_dir_all(&tmp), "clear", &tmp)?;
    }
    fsutil::extract_zip_file(zip_path, &tmp)?;
    let root = if tmp.join("boiii").join("data").is_dir() {
        tmp.join("boiii")
    } else if tmp.join("data").is_dir() {
        tmp.clone()
    } else {
        let _ = fs::remove_dir_all(&tmp);
        return Err(Error::Other("This archive does not contain a BOIII \"data\" folder.".into()));
    };
    let stats = fsutil::copy_tree(&root, boiii_dir, None, &mut |_, _| {})?;
    let _ = fs::remove_dir_all(&tmp);
    Ok(stats.files_copied)
}
