//! Live commands from this app to a running server, without rcon and without
//! a network port: the in-game script polls a file.
//!
//! All files live next to the saves, in `<server>\boiii\scriptdata\servermaker\`,
//! which BOIII's script file functions can read and write:
//!
//! * `commands.txt`, written by this app (a temporary file renamed over the
//!   old one, so the script never sees half a file):
//!
//!   ```text
//!   BSMCMD;1
//!   <seq>;<command>;<argument>
//!   end
//!   ```
//!
//!   The script checks it once a second and runs, in order, every line whose
//!   number is above the last one it ran. Lines already in the file when the
//!   script starts are taken as done.
//! * `ack.txt`, written by the script after each command: `<seq>;ok` or `<seq>;failed`.
//! * `status.txt`, rewritten by the script every few seconds while it runs:
//!
//!   ```text
//!   BSMSTATUS;1
//!   map;zm_zod
//!   round;4
//!   players;2
//!   ```
//!
//! Every server start deletes all three, so nothing from an old game runs.

use crate::error::{io_ctx, Result};
use crate::settings::Settings;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const HEADER: &str = "BSMCMD;1";
const STATUS_HEADER: &str = "BSMSTATUS;1";
/// Commands kept in the file, so several sent within one second all arrive.
const KEEP: usize = 10;
/// The script rewrites its status every 5 seconds; older than this means it is not running.
pub const STATUS_FRESH: Duration = Duration::from_secs(20);
/// How long to wait for the script to confirm a command.
pub const ACK_TIMEOUT: Duration = Duration::from_secs(6);

/// A command for the in-game script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Show a message to every player.
    Say(String),
    /// Save the game to a slot (1, 2, 3 or auto).
    Save(String),
    /// Show "Server restarting in N" counting down.
    Countdown(u32),
}

impl Command {
    /// Checks the argument; the text of `Say` follows the same rules as the announcements.
    pub fn validate(&self) -> Result<()> {
        match self {
            Command::Say(text) => crate::server::message_text(text, "The message").map(drop),
            Command::Save(slot) if crate::saves::valid_slot(slot) => Ok(()),
            Command::Save(_) => Err(crate::Error::other("The save slot must be 1, 2, 3 or auto.")),
            Command::Countdown(secs) if (1..=crate::settings::MAX_STOP_COUNTDOWN).contains(secs) => Ok(()),
            Command::Countdown(_) => Err(crate::Error::other("The countdown must be 1 to 120 seconds.")),
        }
    }

    fn line(&self, seq: u32) -> String {
        match self {
            Command::Say(text) => format!("{seq};say;{}", text.trim()),
            Command::Save(slot) => format!("{seq};save;{slot}"),
            Command::Countdown(secs) => format!("{seq};countdown;{secs}"),
        }
    }

    fn from_parts(name: &str, arg: &str) -> Option<Command> {
        match name {
            "say" => Some(Command::Say(arg.to_string())),
            "save" => Some(Command::Save(arg.to_string())),
            "countdown" => arg.parse().ok().map(Command::Countdown),
            _ => None,
        }
    }
}

pub fn dir(server_dir: &Path) -> PathBuf {
    crate::saves::dir(server_dir)
}

fn commands_file(server_dir: &Path) -> PathBuf {
    dir(server_dir).join("commands.txt")
}

fn ack_file(server_dir: &Path) -> PathBuf {
    dir(server_dir).join("ack.txt")
}

fn status_file(server_dir: &Path) -> PathBuf {
    dir(server_dir).join("status.txt")
}

/// The text of a commands file.
pub fn format_commands(commands: &[(u32, Command)]) -> String {
    let mut text = format!("{HEADER}\n");
    for (seq, command) in commands {
        text.push_str(&command.line(*seq));
        text.push('\n');
    }
    text.push_str("end\n");
    text
}

/// Reads a commands file; lines that are not commands are skipped.
pub fn parse_commands(text: &str) -> Vec<(u32, Command)> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next() != Some(HEADER) {
        return Vec::new();
    }
    lines
        .filter_map(|line| {
            let mut f = line.splitn(3, ';');
            let seq = f.next()?.parse().ok()?;
            let command = Command::from_parts(f.next()?, f.next()?)?;
            Some((seq, command))
        })
        .collect()
}

/// Hands a command to the script. Returns its number, to wait for with [`wait_for`].
pub fn send(server_dir: &Path, command: Command) -> Result<u32> {
    command.validate()?;
    let path = commands_file(server_dir);
    let mut commands = fs::read_to_string(&path).map(|t| parse_commands(&t)).unwrap_or_default();
    let seq = commands.iter().map(|(s, _)| *s).max().unwrap_or(0) + 1;
    commands.push((seq, command));
    if commands.len() > KEEP {
        commands.drain(..commands.len() - KEEP);
    }
    let folder = dir(server_dir);
    io_ctx(fs::create_dir_all(&folder), "create", &folder)?;
    let temp = folder.join("commands.tmp");
    io_ctx(fs::write(&temp, format_commands(&commands)), "write", &temp)?;
    io_ctx(fs::rename(&temp, &path), "replace", &path)?;
    Ok(seq)
}

/// The script's last confirmation: the command number and whether it worked.
pub fn last_ack(server_dir: &Path) -> Option<(u32, bool)> {
    parse_ack(&fs::read_to_string(ack_file(server_dir)).ok()?)
}

/// `"7;ok"` -> (7, true)
pub fn parse_ack(text: &str) -> Option<(u32, bool)> {
    let mut f = text.trim().split(';');
    let seq = f.next()?.trim().parse().ok()?;
    Some((seq, f.next().map(str::trim) != Some("failed")))
}

/// Waits until the script confirms command `seq`. Some(worked), or None when
/// it did not answer in time.
pub fn wait_for(server_dir: &Path, seq: u32, timeout: Duration) -> Option<bool> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some((done, ok)) = last_ack(server_dir) {
            if done == seq {
                return Some(ok);
            }
            if done > seq {
                return Some(true);
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// What the running script last reported.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LiveStatus {
    pub map: String,
    pub round: u32,
    pub players: u32,
    /// How long ago the script wrote it.
    pub age: Duration,
}

impl LiveStatus {
    /// The script wrote this recently, so it is running.
    pub fn fresh(&self) -> bool {
        self.age < STATUS_FRESH
    }
}

/// Reads a status file's text.
pub fn parse_status(text: &str) -> Option<LiveStatus> {
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r'));
    if lines.next()? != STATUS_HEADER {
        return None;
    }
    let mut status = LiveStatus::default();
    for line in lines {
        match line.split_once(';') {
            Some(("map", v)) => status.map = v.to_string(),
            Some(("round", v)) => status.round = v.parse().unwrap_or(0),
            Some(("players", v)) => status.players = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    Some(status)
}

/// The script's last status, or None if it never wrote one since the server started.
pub fn status(server_dir: &Path) -> Option<LiveStatus> {
    let path = status_file(server_dir);
    let mut status = parse_status(&fs::read_to_string(&path).ok()?)?;
    let written = fs::metadata(&path).and_then(|m| m.modified()).ok()?;
    status.age = SystemTime::now().duration_since(written).unwrap_or_default();
    Some(status)
}

/// True while the in-game script runs and reads commands.
pub fn script_running(server_dir: &Path) -> bool {
    status(server_dir).is_some_and(|s| s.fresh())
}

/// Deletes the command, confirmation and status files (on every server start).
pub fn clear(server_dir: &Path) {
    for path in [commands_file(server_dir), ack_file(server_dir), status_file(server_dir)] {
        let _ = fs::remove_file(path);
    }
}

/// Sends a command and waits for the script to confirm it.
/// Some(worked), or None when the script did not answer.
pub fn send_and_wait(server_dir: &Path, command: Command) -> Result<Option<bool>> {
    let seq = send(server_dir, command)?;
    Ok(wait_for(server_dir, seq, ACK_TIMEOUT))
}

/// Before this app stops or restarts the server: the countdown and the save,
/// if they are switched on and the script is running. `game_over`: the game
/// already ended (map rotation), so there is nothing left to save.
pub fn before_stop(settings: &Settings, server_dir: &Path, game_over: bool, log: &dyn Fn(&str)) {
    if !settings.live || !script_running(server_dir) {
        return;
    }
    if settings.stop_countdown > 0 {
        let secs = settings.stop_countdown;
        match send_and_wait(server_dir, Command::Countdown(secs)) {
            Ok(Some(_)) => {
                log(&format!("Players were told the server restarts in {secs} seconds; waiting."));
                std::thread::sleep(Duration::from_secs(secs.into()));
            }
            Ok(None) => log("The countdown was not confirmed by the game; going on without it."),
            Err(e) => log(&format!("Countdown not sent: {e}")),
        }
    }
    if settings.save_on_stop && !game_over {
        match send_and_wait(server_dir, Command::Save("auto".into())) {
            Ok(Some(true)) => log("Game saved to the slot \"auto\" before stopping."),
            Ok(Some(false)) => log("The game could not save before stopping."),
            Ok(None) => log("The save before stopping was not confirmed by the game."),
            Err(e) => log(&format!("Save not sent: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_file_round_trip() {
        let commands = vec![
            (1, Command::Say("Hello all".into())),
            (2, Command::Save("2".into())),
            (3, Command::Countdown(30)),
        ];
        let text = format_commands(&commands);
        assert_eq!(text, "BSMCMD;1\n1;say;Hello all\n2;save;2\n3;countdown;30\nend\n");
        assert_eq!(parse_commands(&text), commands);
        assert!(parse_commands("something else\n1;say;x\n").is_empty());
        assert_eq!(
            parse_commands("BSMCMD;1\r\nbad\r\n4;jump;1\r\n5;save;auto\r\nend\r\n"),
            vec![(5, Command::Save("auto".into()))]
        );
    }

    #[test]
    fn send_numbers_commands_and_keeps_the_last_ten() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(send(dir.path(), Command::Say("one".into())).unwrap(), 1);
        assert_eq!(send(dir.path(), Command::Save("1".into())).unwrap(), 2);
        for _ in 0..12 {
            send(dir.path(), Command::Countdown(5)).unwrap();
        }
        let text = fs::read_to_string(commands_file(dir.path())).unwrap();
        let commands = parse_commands(&text);
        assert_eq!(commands.len(), KEEP);
        assert_eq!(commands.last().unwrap().0, 14);
        assert!(text.ends_with("end\n"));
        assert!(!dir.path().join("boiii/scriptdata/servermaker/commands.tmp").exists());
    }

    #[test]
    fn bad_commands_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        assert!(send(dir.path(), Command::Say("a;b".into())).is_err());
        assert!(send(dir.path(), Command::Say("line\nbreak".into())).is_err());
        assert!(send(dir.path(), Command::Say("   ".into())).is_err());
        assert!(send(dir.path(), Command::Save("4".into())).is_err());
        assert!(send(dir.path(), Command::Countdown(0)).is_err());
        assert!(send(dir.path(), Command::Countdown(121)).is_err());
        assert!(!commands_file(dir.path()).exists());
    }

    #[test]
    fn acks_and_status() {
        assert_eq!(parse_ack("7;ok\n"), Some((7, true)));
        assert_eq!(parse_ack("8;failed"), Some((8, false)));
        assert_eq!(parse_ack("9"), Some((9, true)));
        assert_eq!(parse_ack("x;ok"), None);

        let status = parse_status("BSMSTATUS;1\nmap;zm_zod\nround;4\nplayers;2\n").unwrap();
        assert_eq!((status.map.as_str(), status.round, status.players), ("zm_zod", 4, 2));
        assert!(parse_status("hello").is_none());

        let dir = tempfile::tempdir().unwrap();
        assert!(!script_running(dir.path()));
        fs::create_dir_all(super::dir(dir.path())).unwrap();
        fs::write(status_file(dir.path()), "BSMSTATUS;1\nmap;zm_town\nround;1\nplayers;0\n").unwrap();
        assert!(script_running(dir.path()));
        fs::write(ack_file(dir.path()), "3;ok").unwrap();
        assert_eq!(wait_for(dir.path(), 3, Duration::ZERO), Some(true));
        assert_eq!(
            wait_for(dir.path(), 2, Duration::ZERO),
            Some(true),
            "a later ack covers earlier commands"
        );
        assert_eq!(wait_for(dir.path(), 4, Duration::ZERO), None);
        clear(dir.path());
        assert!(!script_running(dir.path()) && last_ack(dir.path()).is_none());
    }

    #[test]
    fn nothing_happens_before_stop_without_a_running_script() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings { live: true, stop_countdown: 30, save_on_stop: true, ..Default::default() };
        let start = Instant::now();
        before_stop(&settings, dir.path(), false, &|_| {});
        assert!(start.elapsed() < Duration::from_secs(20));
        assert!(!commands_file(dir.path()).exists());
    }
}
