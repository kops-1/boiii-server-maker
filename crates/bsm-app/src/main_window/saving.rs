//! Brings what the user changes in the window to the disk, and what other
//! programs (`bsm`, a job, the part in the background) changed there into the
//! window.
//!
//! `shown` are the settings in the window. `saved` are the same when they were
//! last in line with the file (see [`bsm_core::settings::merged`]).

use bsm_core::settings::{merged, OnDisk, Settings};
use bsm_core::{crash, Error};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Saving waits until the user has stopped typing or moving a slider.
const PAUSE: Duration = Duration::from_millis(500);
/// Before the next try after one that failed.
const RETRY: Duration = Duration::from_secs(5);

/// Settings on their way to the disk, on a thread of their own: a file that
/// another program holds must not stop the window.
struct Writing {
    shown: Settings,
    answer: Receiver<Result<Settings, Error>>,
}

pub struct Saver {
    /// What the user has changed, and when to save it.
    changed: Option<(Settings, Instant)>,
    writing: Option<Writing>,
    /// The last look at the file, or the last save. What was read before that
    /// is out of date.
    in_line: Instant,
    /// The file was damaged while the window was open: write it again.
    damaged: bool,
    /// The window knows all that was in the file. If it was damaged from the
    /// start, only what the user does writes it again. Otherwise the next start
    /// with Windows would open a server to the internet that lost its password.
    knows_all: bool,
    /// Why the last try failed.
    pub error: Option<String>,
}

impl Default for Saver {
    fn default() -> Self {
        Saver {
            changed: None,
            writing: None,
            in_line: Instant::now(),
            damaged: false,
            knows_all: true,
            error: None,
        }
    }
}

impl Saver {
    /// The window begins with this file.
    pub fn new(disk: &OnDisk) -> Saver {
        Saver { knows_all: disk.damage.is_none(), ..Saver::default() }
    }

    /// Whether the file is not the way it should be.
    pub fn has_work(&self, shown: &Settings, saved: &Settings) -> bool {
        // While something is on its way, `saved` is not what the file will say.
        self.writing.is_some() || self.damaged || shown != saved
    }

    /// Takes in what became of the last save. False: it is still on its way.
    pub fn has_arrived(&mut self, shown: &mut Settings, saved: &mut Settings, now: Instant) -> bool {
        let Some(writing) = &self.writing else { return true };
        let answer = match writing.answer.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(Error::other("Saving was cut off.")),
            Ok(answer) => answer,
        };
        self.arrived(answer, shown, saved, now);
        true
    }

    fn arrived(
        &mut self,
        answer: Result<Settings, Error>,
        shown: &mut Settings,
        saved: &mut Settings,
        now: Instant,
    ) {
        let Some(writing) = self.writing.take() else { return };
        match answer {
            Ok(all) => {
                *saved = writing.shown;
                self.done(&all, shown, saved, now);
            }
            Err(e) => {
                self.error = Some(e.to_string());
                if let Some((_, due)) = &mut self.changed {
                    *due = now + RETRY;
                }
            }
        }
    }

    fn done(&mut self, all: &Settings, shown: &mut Settings, saved: &mut Settings, now: Instant) {
        (self.error, self.damaged, self.knows_all) = (None, false, true);
        self.in_line = now;
        take_over(&OnDisk::with(all), shown, saved);
    }

    /// How long to wait before `shown` is saved. A new change starts it again.
    pub fn wait(&mut self, shown: &Settings, saved: &Settings, now: Instant) -> Option<Duration> {
        if shown == saved {
            (self.changed, self.error) = (None, None);
            return None;
        }
        if self.changed.as_ref().is_none_or(|(last, _)| last != shown) {
            self.changed = Some((shown.clone(), now + PAUSE));
        }
        self.changed.as_ref().map(|(_, due)| due.saturating_duration_since(now))
    }

    /// Saves without waiting for it. `wake` is called when it is done.
    pub fn begin(
        &mut self,
        shown: &Settings,
        saved: &Settings,
        data: &Path,
        wake: impl FnOnce() + Send + 'static,
    ) {
        let (tx, answer) = channel();
        self.writing = Some(Writing { shown: shown.clone(), answer });
        let (shown, saved, data) = (shown.clone(), saved.clone(), data.to_path_buf());
        std::thread::spawn(move || {
            let answer = crash::contained(|| shown.save_changes(&saved, &data)).and_then(|answer| answer);
            let _ = tx.send(answer);
            wake();
        });
    }

    /// Saves and waits for it: before a job, and before the window closes.
    pub fn save_now(&mut self, shown: &mut Settings, saved: &mut Settings, data: &Path) -> Result<(), Error> {
        if let Some(writing) = &self.writing {
            let answer = writing.answer.recv().unwrap_or_else(|_| Err(Error::other("Saving was cut off.")));
            self.arrived(answer, shown, saved, Instant::now());
        }
        let all = shown.save_changes(saved, data)?;
        *saved = shown.clone();
        self.done(&all, shown, saved, Instant::now());
        Ok(())
    }

    /// Somebody has read the file, and began with that at this time.
    pub fn found(&mut self, at: Instant, disk: &OnDisk, shown: &mut Settings, saved: &mut Settings) {
        // From before or during a save of this window: it would bring back
        // what the user has just changed. The next look comes in a moment.
        if self.writing.is_some() || at < self.in_line {
            return;
        }
        self.in_line = at;
        self.knows_all |= disk.damage.is_none();
        self.damaged = disk.damage.is_some() && self.knows_all;
        take_over(disk, shown, saved);
    }
}

fn take_over(disk: &OnDisk, shown: &mut Settings, saved: &mut Settings) {
    *shown = merged(shown, saved, disk);
    *saved = merged(saved, saved, disk);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Desk {
        saver: Saver,
        shown: Settings,
        saved: Settings,
        dir: std::path::PathBuf,
    }

    impl Desk {
        fn new(name: &str) -> Desk {
            let dir = std::env::temp_dir().join(format!("bsm-saving-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let settings = Settings { password: "made-up".into(), ..Settings::default() };
            settings.save(&dir).unwrap();
            Desk { saver: Saver::default(), shown: settings.clone(), saved: settings, dir }
        }

        fn begin(&mut self) {
            self.saver.begin(&self.shown, &self.saved, &self.dir, || ());
        }

        fn wait_for_it(&mut self) {
            while !self.saver.has_arrived(&mut self.shown, &mut self.saved, Instant::now()) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn save_now(&mut self) -> Result<(), Error> {
            self.saver.save_now(&mut self.shown, &mut self.saved, &self.dir)
        }

        fn found(&mut self, at: Instant, disk: &OnDisk) {
            self.saver.found(at, disk, &mut self.shown, &mut self.saved);
        }

        fn on_disk(&self) -> Settings {
            Settings::read(&self.dir).unwrap().0
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn saving_waits_for_the_last_key_and_for_a_while_after_a_failure() {
        let mut desk = Desk::new("pause");
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let wait = |desk: &mut Desk, ms| desk.saver.wait(&desk.shown, &desk.saved, at(ms));
        assert_eq!(wait(&mut desk, 0), None, "nothing has changed");
        desk.shown.server_name = "A".into();
        assert_eq!(wait(&mut desk, 0), Some(PAUSE));
        desk.shown.server_name = "Ab".into();
        assert_eq!(wait(&mut desk, 400), Some(PAUSE));
        assert_eq!(wait(&mut desk, 900), Some(Duration::ZERO));

        let held = bsm_core::fsutil::open_alone(&Settings::file(&desk.dir)).unwrap();
        desk.begin();
        while !desk.saver.has_arrived(&mut desk.shown, &mut desk.saved, at(1000)) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(desk.saver.error.as_ref().is_some_and(|e| e.contains("settings.json")));
        assert_eq!(wait(&mut desk, 1000), Some(RETRY), "not at every frame");
        drop(held);
        assert_eq!(desk.on_disk().password, "made-up", "nothing was saved over it");
        desk.save_now().unwrap();
        assert_eq!((desk.saver.error.clone(), desk.on_disk().server_name.as_str()), (None, "Ab"));
    }

    #[test]
    fn what_is_typed_during_a_save_is_kept() {
        let mut desk = Desk::new("typing");
        Settings::change(&desk.saved, &desk.dir, |s| s.rules.counter = true).unwrap();
        desk.shown.server_name = "Friday ".into();
        desk.begin();
        desk.shown.server_name = "Friday night".into();
        desk.shown.port = 27040;
        desk.wait_for_it();
        assert_eq!((desk.shown.server_name.as_str(), desk.shown.port), ("Friday night", 27040));
        assert!(desk.shown.rules.counter, "what bsm changed meanwhile is here too");
        assert_eq!(desk.on_disk().server_name, "Friday ");
        desk.save_now().unwrap();
        assert_eq!(desk.on_disk(), desk.shown);
        assert!(!desk.saver.has_work(&desk.shown, &desk.saved));
    }

    #[test]
    fn a_change_that_is_taken_back_during_a_save_stays_taken_back() {
        let mut desk = Desk::new("back");
        desk.shown.menu = true;
        desk.begin();
        while !desk.on_disk().menu {
            std::thread::sleep(Duration::from_millis(5));
        }
        // Saved, but the window has not heard of it yet.
        desk.shown.menu = false;
        let disk = OnDisk::read(&desk.dir).unwrap();
        desk.found(Instant::now(), &disk);
        assert!(!desk.shown.menu);
        assert!(desk.saver.has_work(&desk.shown, &desk.saved), "the file will say something else");
        desk.save_now().unwrap();
        assert!(!desk.shown.menu && !desk.on_disk().menu);
    }

    #[test]
    fn an_old_look_at_the_file_does_not_bring_back_what_was_changed() {
        let mut desk = Desk::new("old");
        let (before, disk) = (Instant::now(), OnDisk::read(&desk.dir).unwrap());
        desk.shown.menu = true;
        desk.begin();
        desk.found(Instant::now(), &disk);
        assert!(desk.shown.menu, "read while it was being saved");
        desk.wait_for_it();
        desk.found(before, &disk);
        assert!(desk.shown.menu, "read before it was saved");

        Settings::change(&desk.saved, &desk.dir, |s| s.port = 27050).unwrap();
        desk.found(Instant::now(), &OnDisk::read(&desk.dir).unwrap());
        assert!(desk.shown.menu && desk.shown.port == 27050);
        assert_eq!(desk.shown, desk.saved);
    }

    #[test]
    fn a_file_that_is_damaged_while_the_window_is_open_is_written_again() {
        let mut desk = Desk::new("damaged");
        std::fs::write(Settings::file(&desk.dir), "{").unwrap();
        desk.found(Instant::now(), &OnDisk::read(&desk.dir).unwrap());
        assert_eq!(desk.shown.password, "made-up");
        assert!(desk.saver.has_work(&desk.shown, &desk.saved));
        desk.save_now().unwrap();
        assert_eq!(desk.on_disk(), desk.shown);
    }

    #[test]
    fn a_file_that_was_damaged_before_is_left_alone_until_the_user_does_something() {
        let mut desk = Desk::new("before");
        std::fs::write(Settings::file(&desk.dir), r#"{"password": 5}"#).unwrap();
        let disk = OnDisk::read(&desk.dir).unwrap();
        (desk.shown, desk.saved, desk.saver) = (disk.settings(), disk.settings(), Saver::new(&disk));
        desk.found(Instant::now(), &disk);
        assert!(!desk.saver.has_work(&desk.shown, &desk.saved));
        desk.shown.password = "again".into();
        assert!(desk.saver.has_work(&desk.shown, &desk.saved));
        desk.save_now().unwrap();
        assert_eq!(desk.on_disk().password, "again");
        assert!(Settings::read(&desk.dir).unwrap().1.is_none());
    }
}
