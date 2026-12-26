//! Puts the files of a new version into the program folder: all of them or
//! none, also while the old version is open. Used by the setup program.

use crate::error::{io_ctx, Error, Result};
use crate::proc::{self, ProcInfo};
use crate::signal::{self, Signal};
use crate::{background, fsutil, paths, APP_NAME, APP_TITLE};
use std::fs;
use std::io::{Read, Seek};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};
use winreg::RegKey;

/// The entry in Settings > Apps, in the user's part of the registry.
pub const APPS_ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\BoiiiServerMaker";
const LIST: &str = "install-manifest.txt";
/// A copy of the setup program. It is not on the list, because it cannot
/// delete itself like the others.
pub const UNINSTALLER: &str = "uninstall.exe";
/// The new files are unpacked here first, inside the program folder.
const NEW: &str = "new-version.tmp";
/// Windows cannot delete a program that runs, but it can rename it.
const REPLACED: &str = ".old-version";
/// Up while the setup program closes windows.
const CLOSING: &str = "BoiiiServerMaker-setup";

/// What the setup program put on the PC, kept in the program folder.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Relative to the program folder.
    pub files: Vec<PathBuf>,
    pub shortcuts: Vec<PathBuf>,
}

impl Installed {
    /// None if the folder is not one that the setup program made.
    pub fn load(dir: &Path) -> Option<Installed> {
        let text = fs::read_to_string(dir.join(LIST)).ok()?;
        let paths =
            |kind: &str| text.lines().filter_map(|l| l.strip_prefix(kind)).map(PathBuf::from).collect();
        let (mut files, mut shortcuts): (Vec<PathBuf>, Vec<PathBuf>) = (paths("file:"), paths("shortcut:"));
        // Everything in here gets deleted one day, so only what can be ours.
        files.retain(|f| f.components().all(|c| matches!(c, Component::Normal(_))) && f != Path::new(""));
        shortcuts.retain(|l| l.is_absolute() && l.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")));
        Some(Installed { files, shortcuts })
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let line = |kind: &str, path: &PathBuf| format!("{kind}:{}\r\n", path.display());
        let files = self.files.iter().map(|f| line("file", f));
        let text: String = files.chain(self.shortcuts.iter().map(|l| line("shortcut", l))).collect();
        fsutil::write_whole(&dir.join(LIST), &text)
    }

    /// Path of the list itself.
    pub fn list(dir: &Path) -> PathBuf {
        dir.join(LIST)
    }

    /// The installed programs that run at the moment.
    pub fn open_programs(&self, dir: &Path) -> Vec<ProcInfo> {
        let is_program = |f: &&PathBuf| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        self.files.iter().filter(is_program).flat_map(|f| proc::running_from(&dir.join(f))).collect()
    }
}

/// The copy of this program that Settings > Apps shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub dir: PathBuf,
    pub version: String,
    pub installed: Installed,
}

impl Copy {
    /// `user` is the user's part of the registry. None if there is no copy, or
    /// if its folder is gone.
    pub fn find(user: &RegKey) -> Option<Copy> {
        let entry = user.open_subkey(APPS_ENTRY).ok()?;
        let dir = PathBuf::from(entry.get_value::<String, _>("InstallLocation").ok()?);
        let installed = Installed::load(&dir).filter(|_| dir.is_absolute())?;
        Some(Copy { dir, version: entry.get_value("DisplayVersion").unwrap_or_default(), installed })
    }

    pub fn is_in(&self, dir: &Path) -> bool {
        proc::same_file(&self.dir, dir)
    }
}

/// Asks programs to close their windows, as a click on the X does, and waits
/// for them. The one that looks after the server in the background ends too.
/// Returns those that are still there: they have no window, or are in the
/// middle of something.
pub fn close(programs: &[ProcInfo], data_dir: &Path, patience: Duration) -> Vec<ProcInfo> {
    let _sign = Signal::put_up(CLOSING);
    let is_open = |p: &ProcInfo| proc::info(p.pid).is_some_and(|now| now.created == p.created);
    let is_tool =
        |p: &ProcInfo| p.exe.file_name().is_some_and(|name| name.eq_ignore_ascii_case(background::PROGRAM));
    let relieved = programs.iter().any(is_tool) && background::relieve(data_dir);
    let asked: Vec<&ProcInfo> =
        programs.iter().filter(|p| proc::ask_to_close(p.pid) || relieved && is_tool(p)).collect();
    let deadline = Instant::now() + patience;
    while asked.iter().any(|p| is_open(p)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    programs.iter().filter(|p| is_open(p)).cloned().collect()
}

/// The setup program closes the windows at the moment, and does what is needed
/// for a running server itself. A window does not ask about it then.
pub fn is_closing_windows() -> bool {
    signal::is_up(CLOSING)
}

/// Whether the program can be moved from one folder to the other. The error
/// says why not: it would open with other settings there.
pub fn can_move(old: &Path, new: &Path) -> Result<()> {
    let (before, after) = (paths::data_dir_of(old), paths::data_dir_of(new));
    if paths::norm(&before) == paths::norm(&after) {
        return Ok(());
    }
    Err(Error::Other(if before.starts_with(old) {
        format!(
            "The copy in {} is portable: its settings and its server are in {}, and Setup does not move those. \
             Nothing was changed.\r\n\r\nTo update it, choose the folder it is in. To move it, stop the server, close \
             the program and move the whole folder yourself. Then run Setup again and choose the new place.",
            old.display(),
            before.display()
        )
    } else {
        format!(
            "In {} is a file portable.txt. The program would look for its settings in {} there, and not find \
             yours. Nothing was changed.\r\n\r\nChoose another folder.",
            new.display(),
            after.display()
        )
    }))
}

/// Replaces the files in `dir` with those of the archive, and with them the
/// uninstaller (a copy of `setup`) and the list. If one of them cannot be
/// replaced, all of the old ones are put back. Returns the files of the
/// archive, relative to `dir`.
pub fn replace_files<R: Read + Seek>(archive: R, setup: &Path, dir: &Path) -> Result<Vec<PathBuf>> {
    io_ctx(fs::create_dir_all(dir), "create", dir)?;
    let new = dir.join(NEW);
    let _ = fs::remove_dir_all(&new);
    let files = fsutil::extract_zip(archive, &new).and_then(|files| {
        let before = Installed::load(dir);
        let mut all = files.clone();
        if !proc::same_file(setup, &dir.join(UNINSTALLER)) {
            fsutil::copy_file(setup, &new.join(UNINSTALLER), &mut |_| {})?;
            all.push(UNINSTALLER.into());
        }
        keep_out_of_others(&all, &new, dir, before.as_ref())?;
        let shortcuts = before.unwrap_or_default().shortcuts;
        Installed { files: files.clone(), shortcuts }.save(&new)?;
        all.push(LIST.into());
        all.iter().for_each(|f| fsutil::flush_to_disk(&new.join(f)));
        swap(&all, &new, dir)?;
        Ok(files)
    });
    let _ = fs::remove_dir_all(&new);
    remove_replaced(dir, Duration::ZERO);
    files
}

/// What is replaced here is deleted, now or when the program is removed. So a
/// file with one of our names that is not ours stops it, such as the user's
/// own README.txt. The same content is ours: from a zip, or from an
/// installation that was interrupted.
fn keep_out_of_others(files: &[PathBuf], new: &Path, dir: &Path, before: Option<&Installed>) -> Result<()> {
    let is_ours = |file: &PathBuf| {
        let listed = |b: &Installed| {
            file == Path::new(UNINSTALLER) || b.files.iter().any(|f| paths::norm(f) == paths::norm(file))
        };
        before.is_some_and(listed) || fsutil::files_equal(&new.join(file), &dir.join(file)).unwrap_or(false)
    };
    let there = |file: &&PathBuf| fs::symlink_metadata(dir.join(file)).is_ok();
    let Some(file) = files.iter().filter(there).find(|file| !is_ours(file)) else { return Ok(()) };
    let what_to_do = if before.is_some() {
        "Move it somewhere else, or give it another name, and run Setup again.".to_string()
    } else if dir.join("portable.txt").exists() {
        "The folder has a portable copy. To update that one, unpack the new zip over it. To install the program, \
         choose another folder."
            .into()
    } else {
        format!("Choose a folder of its own, for example {}", dir.join(APP_NAME).display())
    };
    Err(Error::Other(format!(
        "There is a file {} in {} already that Setup did not put there, and it would be replaced.\r\n\r\n{what_to_do}",
        file.display(),
        dir.display()
    )))
}

fn swap(files: &[PathBuf], new: &Path, dir: &Path) -> Result<()> {
    // (file, the old one)
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let result = files.iter().try_for_each(|file| {
        let target = dir.join(file);
        if let Some(parent) = target.parent() {
            io_ctx(fs::create_dir_all(parent), "create", parent)?;
        }
        let old = if target.exists() {
            let old = free_name(&target)?;
            io_ctx(fsutil::replace(&target, &old), "replace", &target).map_err(|e| match e {
                Error::Other(e) => Error::Other(format!("{e}\r\n\r\nClose {APP_TITLE} and try again.")),
                e => e,
            })?;
            Some(old)
        } else {
            None
        };
        done.push((target.clone(), old));
        io_ctx(fsutil::replace(&new.join(file), &target), "write", &target)
    });
    if result.is_err() {
        for (target, old) in done.iter().rev() {
            let _ = match old {
                Some(old) => fsutil::replace(old, target),
                None => fs::remove_file(target),
            };
        }
    }
    result
}

/// A version before the last one may be open too, and have its name still.
fn free_name(target: &Path) -> Result<PathBuf> {
    let name = |n: u32| {
        let mut name = target.as_os_str().to_owned();
        name.push(format!("{REPLACED}{n}"));
        PathBuf::from(name)
    };
    (1..100).map(name).find(|p| !p.exists()).ok_or_else(|| {
        Error::Other(format!("Too many old versions of {} are open. Restart Windows.", target.display()))
    })
}

/// Deletes files. Windows holds on to a program for a moment after it was
/// closed, so this is tried for a while. Returns those that are still there.
pub fn remove(files: Vec<PathBuf>, patience: Duration) -> Vec<PathBuf> {
    let deadline = Instant::now() + patience;
    let mut left = files;
    loop {
        left.retain(|f| fs::remove_file(f).is_err() && fs::symlink_metadata(f).is_ok());
        if left.is_empty() || Instant::now() >= deadline {
            return left;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Deletes the files of old versions, except those still in use.
pub fn remove_replaced(dir: &Path, patience: Duration) {
    let mut replaced = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let number = name.rsplit_once(REPLACED).map(|(_, number)| number);
        if number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            replaced.push(entry.path());
        }
    }
    remove(replaced, patience);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use std::process::{Child, Command, Stdio};

    fn archive(files: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap()
    }

    /// A folder with a `setup.exe`.
    fn setup_program() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("setup.exe"), "MZ setup").unwrap();
        folder
    }

    fn names(dir: &Path) -> Vec<String> {
        let entries = fs::read_dir(dir).unwrap().flatten();
        let mut names: Vec<String> = entries.map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        names
    }

    /// A small Windows program that runs for a while, from `exe`.
    fn running(exe: &Path) -> Child {
        fs::copy(crate::paths::system32().unwrap().join("PING.EXE"), exe).unwrap();
        let mut ping = Command::new(exe);
        ping.args(["-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null());
        ping.spawn().unwrap()
    }

    #[test]
    fn a_program_is_replaced_while_it_runs() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("readme.txt"), "old").unwrap();
        fs::write(dir.join("notes.old-version"), "the user's own").unwrap();
        let mut old = running(&dir.join("tool.exe"));
        let link = PathBuf::from(r"C:\Users\me\Boiii.lnk");
        let installed =
            Installed { files: vec!["tool.exe".into(), "readme.txt".into()], shortcuts: vec![link.clone()] };
        installed.save(dir).unwrap();
        fs::write(dir.join(UNINSTALLER), "old").unwrap();
        let setup = setup_program();
        assert_eq!(installed.open_programs(dir)[0].pid, old.id());

        let new: [(&str, &[u8]); 3] = [("readme.txt", b"new"), ("tool.exe", b"MZ new"), ("more/x.txt", b"x")];
        let files = replace_files(archive(&new), &setup.path().join("setup.exe"), dir).unwrap();
        assert_eq!(files, [Path::new("readme.txt"), Path::new("tool.exe"), Path::new("more/x.txt")]);
        assert_eq!(fs::read(dir.join("tool.exe")).unwrap(), b"MZ new");
        assert_eq!(fs::read(dir.join("readme.txt")).unwrap(), b"new");
        assert_eq!(fs::read(dir.join(UNINSTALLER)).unwrap(), b"MZ setup");
        assert_eq!(Installed::load(dir), Some(Installed { files, shortcuts: vec![link] }));
        assert!(old.try_wait().unwrap().is_none(), "the old one still runs");
        // It has no window that could be closed.
        assert_eq!(close(&[proc::info(old.id()).unwrap()], dir, Duration::from_secs(5)).len(), 1);
        let kept = [LIST, "more", "notes.old-version", "readme.txt", "tool.exe", UNINSTALLER];
        let mut all = [&kept[..], &["tool.exe.old-version1"]].concat();
        all.sort();
        assert_eq!(names(dir), all);

        old.kill().unwrap();
        old.wait().unwrap();
        remove_replaced(dir, Duration::from_secs(10));
        assert_eq!(names(dir), kept);
    }

    #[test]
    fn if_one_file_cannot_be_replaced_all_stay_as_they_are() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("a.txt"), "old a").unwrap();
        fs::write(dir.join("c.txt"), "old c").unwrap();
        fs::write(dir.join(UNINSTALLER), "old").unwrap();
        let before = Installed { files: vec!["a.txt".into(), "c.txt".into()], ..Default::default() };
        before.save(dir).unwrap();
        let (setup, there) = (setup_program(), names(dir));
        let setup = setup.path().join("setup.exe");
        // Another program has it open and lets nobody rename it.
        let held = fsutil::open_alone(&dir.join("c.txt")).unwrap();
        let new: [(&str, &[u8]); 3] = [("a.txt", b"new a"), ("b.txt", b"new b"), ("c.txt", b"new c")];
        let error = replace_files(archive(&new), &setup, dir).unwrap_err().to_string();
        assert!(error.contains("c.txt"), "{error}");
        let both = || vec![dir.join("c.txt"), dir.join("missing.txt")];
        assert_eq!(remove(both(), Duration::from_millis(150)), [dir.join("c.txt")]);
        drop(held);
        let unchanged = || {
            assert_eq!(names(dir), there);
            assert_eq!(fs::read(dir.join(UNINSTALLER)).unwrap(), b"old");
            assert_eq!(Installed::load(dir).as_ref(), Some(&before));
        };
        unchanged();
        assert_eq!(fs::read(dir.join("a.txt")).unwrap(), b"old a");
        assert_eq!(fs::read(dir.join("c.txt")).unwrap(), b"old c");

        // An installer that is broken changes nothing either.
        assert!(replace_files(Cursor::new(b"no archive".to_vec()), &setup, dir).is_err());
        assert_eq!(fs::read(dir.join("a.txt")).unwrap(), b"old a");

        // The uninstaller belongs to them: without it, none is replaced.
        assert!(replace_files(archive(&new), &dir.join("no setup.exe"), dir).is_err());
        assert_eq!(fs::read(dir.join("a.txt")).unwrap(), b"old a");
        unchanged();
    }

    #[test]
    fn a_file_of_the_user_is_never_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = setup_program();
        let setup = setup.path().join("setup.exe");
        let new: [(&str, &[u8]); 2] = [("README.txt", b"ours"), ("bsm.exe", b"MZ")];
        let install = |dir: &Path| replace_files(archive(&new), &setup, dir);

        for own in ["readme.txt", UNINSTALLER] {
            let dir = tmp.path().join(own);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(own), "the user's own").unwrap();
            let error = install(&dir).unwrap_err().to_string();
            assert!(error.contains("for example") && error.contains(APP_NAME), "{error}");
            assert_eq!(names(&dir), [own]);
            assert_eq!(fs::read(dir.join(own)).unwrap(), b"the user's own");
        }

        // Other files do no harm, nor do ours without a list.
        let dir = tmp.path().join("mixed");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("notes.txt"), "the user's own").unwrap();
        fs::write(dir.join("README.txt"), "ours").unwrap();
        install(&dir).unwrap();
        fs::write(dir.join("README.txt"), "of an older version").unwrap();
        install(&dir).unwrap();
        assert_eq!(names(&dir), ["README.txt", "bsm.exe", LIST, "notes.txt", UNINSTALLER]);

        // A new version has a file more, and the user has one of that name.
        let more: [(&str, &[u8]); 2] = [("README.txt", b"newer"), ("notes.txt", b"ours")];
        let error = replace_files(archive(&more), &setup, &dir).unwrap_err().to_string();
        assert!(error.contains("notes.txt") && error.contains("another name"), "{error}");
        assert_eq!(fs::read(dir.join("notes.txt")).unwrap(), b"the user's own");
        assert_eq!(fs::read(dir.join("README.txt")).unwrap(), b"ours");
    }

    #[test]
    fn a_copy_is_only_moved_where_it_finds_its_settings() {
        if std::env::var_os("BSM_DATA_DIR").is_some() {
            return; // then every copy has the same settings
        }
        let tmp = tempfile::tempdir().unwrap();
        let (portable, plain) = (tmp.path().join("stick"), tmp.path().join("plain"));
        fs::create_dir_all(&portable).unwrap();
        fs::write(portable.join("portable.txt"), "").unwrap();
        assert!(can_move(&plain, &tmp.path().join("other")).is_ok());
        assert!(can_move(&portable, &plain).unwrap_err().to_string().contains("is portable"));
        assert!(can_move(&plain, &portable).unwrap_err().to_string().contains("Choose another folder"));
    }

    #[test]
    fn an_update_finds_the_copy_that_is_there() {
        let tmp = tempfile::tempdir().unwrap();
        // In a registry file of its own: the real list of apps is not touched.
        let user = RegKey::load_app_key(tmp.path().join("hive"), true).unwrap();
        assert_eq!(Copy::find(&user), None);
        let dir = tmp.path().join("Games").join("Boiii");
        fs::create_dir_all(&dir).unwrap();
        let (entry, _) = user.create_subkey(APPS_ENTRY).unwrap();
        entry.set_value("InstallLocation", &dir.display().to_string()).unwrap();
        entry.set_value("DisplayVersion", &"0.50.0").unwrap();
        assert_eq!(Copy::find(&user), None, "the folder is not ours any more");

        let installed = Installed { files: vec!["bsm.exe".into()], ..Default::default() };
        installed.save(&dir).unwrap();
        let copy = Copy::find(&user).unwrap();
        assert_eq!((&copy.dir, copy.version.as_str(), &copy.installed), (&dir, "0.50.0", &installed));
        assert!(copy.is_in(&tmp.path().join("games").join("BOIII")));
        assert!(!copy.is_in(tmp.path()));
    }

    #[test]
    fn the_list_names_only_what_can_be_ours() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(Installed::load(tmp.path()), None);
        let mine = Installed {
            files: vec!["bsm.exe".into(), r"docs\a.txt".into()],
            shortcuts: vec![r"C:\Users\me\Boiii.lnk".into()],
        };
        mine.save(tmp.path()).unwrap();
        assert_eq!(Installed::load(tmp.path()), Some(mine.clone()));

        let text = fs::read_to_string(tmp.path().join(LIST)).unwrap();
        let more =
            "file:..\\x\r\nfile:C:\\x\r\nfile:\\x\r\nfile:\r\nshortcut:C:\\x.txt\r\nshortcut:x.lnk\r\n";
        fs::write(tmp.path().join(LIST), text + more).unwrap();
        assert_eq!(Installed::load(tmp.path()), Some(mine));
    }
}
