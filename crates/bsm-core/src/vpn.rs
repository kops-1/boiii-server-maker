//! VPN port forwarding. Proton VPN gives a P2P connection one forwarded port
//! of its own choosing and may give another one after a reconnect. Friends
//! only reach the server when it listens on that port, so the app reads the
//! port from the Proton VPN log and uses it. Read-only: nothing in Proton VPN
//! is changed.

use crate::settings::Settings;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// A port the VPN forwards to this PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forwarded {
    /// The port friends connect to (on the VPN's public address).
    pub external: u16,
    /// The port on this PC the traffic arrives at: the server's port.
    pub internal: u16,
}

/// Proton VPN renews the port every few seconds while forwarding is on. An
/// entry older than this means forwarding (or the VPN) is off.
const FRESH_SECS: u64 = 180;
/// Only the end of the log is read; it grows to several MB.
const TAIL_BYTES: u64 = 256 * 1024;

/// The Proton VPN client log of the current user.
pub fn proton_log_path() -> PathBuf {
    crate::paths::local_app_data().join("Proton").join("Proton VPN").join("Logs").join("client-logs.txt")
}

/// The port Proton VPN forwards right now, if any.
pub fn proton_forwarded() -> Option<Forwarded> {
    let text = read_tail(&proton_log_path())?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    parse_proton_log(&text, now)
}

fn read_tail(path: &std::path::Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES))).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Finds the newest "Port pair A->B" entry and returns it when it was
/// written less than [`FRESH_SECS`] before `now` (Unix seconds).
pub fn parse_proton_log(text: &str, now: u64) -> Option<Forwarded> {
    let line = text.lines().rev().find(|l| l.contains("Port pair "))?;
    let at = parse_utc(line.get(..19)?)?;
    if now.saturating_sub(at) > FRESH_SECS || at > now + FRESH_SECS {
        return None;
    }
    let rest = &line[line.find("Port pair ")? + "Port pair ".len()..];
    let (a, b) = rest.split_once("->")?;
    let external: u16 = a.trim().parse().ok()?;
    let internal: u16 = b.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
    (external >= 1024 && internal >= 1024).then_some(Forwarded { external, internal })
}

/// `2026-11-28T15:31:58` (UTC) as Unix seconds.
fn parse_utc(s: &str) -> Option<u64> {
    let num = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    if s.as_bytes().get(10) != Some(&b'T') {
        return None;
    }
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    // Days from 1970-01-01 to the date (proleptic Gregorian calendar).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// Sets the server port to the one Proton VPN forwards. Returns the new port
/// when the setting changed.
pub fn apply_forwarded_port(settings: &mut Settings, log: &dyn Fn(&str)) -> Option<u16> {
    let fwd = proton_forwarded()?;
    apply(settings, fwd, log)
}

fn apply(settings: &mut Settings, fwd: Forwarded, log: &dyn Fn(&str)) -> Option<u16> {
    if settings.port == fwd.internal {
        return None;
    }
    log(&format!(
        "Proton VPN forwards port {}: the server now uses it instead of port {}, so friends can reach it.",
        fwd.internal, settings.port
    ));
    settings.port = fwd.internal;
    Some(fwd.internal)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_795_879_960; // 2026-11-28T15:32:40Z

    fn line(time: &str, pair: &str) -> String {
        format!(
            "{time}.270Z | INFO  | PROCESS.COMM | Received PortForwarding Status 'SleepingUntilRefresh' triggered at '11/28/2026 3:31:34 PM', Port pair {pair}, expiring in 00:01:00 | {{}}"
        )
    }

    #[test]
    fn utc_times() {
        assert_eq!(parse_utc("1970-01-01T00:00:00"), Some(0));
        assert_eq!(parse_utc("2026-11-28T15:32:40"), Some(NOW));
        assert_eq!(parse_utc("2024-02-29T12:00:00"), Some(1_709_208_000));
        assert_eq!(parse_utc("2026-13-01T00:00:00"), None);
        assert_eq!(parse_utc("not a time at all!!"), None);
    }

    #[test]
    fn newest_fresh_port_pair_wins() {
        let log = [
            line("2026-11-28T15:00:00", "40000->40000"),
            "2026-11-28T15:31:00.000Z | INFO  | APP | Something else".to_string(),
            line("2026-11-28T15:31:58", "48820->48820"),
            "2026-11-28T15:32:00.000Z | INFO  | APP | Port forwarding status changed.".to_string(),
        ]
        .join("\r\n");
        assert_eq!(parse_proton_log(&log, NOW), Some(Forwarded { external: 48820, internal: 48820 }));
        assert_eq!(
            parse_proton_log(&line("2026-11-28T15:31:58", "51000->48820"), NOW),
            Some(Forwarded { external: 51000, internal: 48820 })
        );
    }

    #[test]
    fn stale_or_broken_entries_are_ignored() {
        // Forwarding stopped (or the VPN is off) long ago.
        assert_eq!(parse_proton_log(&line("2026-11-28T14:00:00", "48820->48820"), NOW), None);
        assert_eq!(parse_proton_log(&line("2026-11-28T15:31:58", "0->0"), NOW), None);
        assert_eq!(parse_proton_log(&line("2026-11-28T15:31:58", "x->y"), NOW), None);
        assert_eq!(parse_proton_log("", NOW), None);
    }

    #[test]
    fn port_setting_follows_the_vpn() {
        let mut s = Settings { port: 27017, ..Default::default() };
        let fwd = Forwarded { external: 48820, internal: 48820 };
        let lines = std::cell::RefCell::new(Vec::<String>::new());
        assert_eq!(apply(&mut s, fwd, &|l| lines.borrow_mut().push(l.into())), Some(48820));
        assert_eq!(s.port, 48820);
        assert!(lines.borrow()[0].contains("Proton VPN forwards port 48820"));
        assert_eq!(apply(&mut s, fwd, &|_| {}), None);
    }
}
