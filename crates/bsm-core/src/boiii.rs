//! Which BOIII build a `boiii.exe` is, and what that build can do.
//!
//! Newer builds add script functions. A script that calls a function the
//! server's BOIII does not have fails to compile, and BOIII then skips that
//! whole file. So scripts that need a newer build are only installed when
//! the server's `boiii.exe` is new enough.

use std::fmt;
use std::path::Path;

/// A BOIII version such as 3.1.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// First build with `setclientdvar` (the server sets a dvar on a player's
/// game). The player's BOIII must be at least this version as well.
pub const CLIENT_DVARS: Version = Version(3, 1, 0);

/// The version a `boiii.exe` reports in its console title ("BOIII V3.1.0").
/// None if the file cannot be read or has no such text.
pub fn version_of(exe: &Path) -> Option<Version> {
    let bytes = std::fs::read(exe).ok()?;
    version_in(&bytes)
}

/// Finds "BOIII V<major>.<minor>.<patch>" in the bytes of the program file.
pub fn version_in(bytes: &[u8]) -> Option<Version> {
    const MARK: &[u8] = b"BOIII V";
    let mut from = 0;
    while let Some(pos) = find(&bytes[from..], MARK) {
        let start = from + pos + MARK.len();
        if let Some(v) = parse(&bytes[start..]) {
            return Some(v);
        }
        from = start;
    }
    None
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// "3.1.0..." -> Version(3, 1, 0)
fn parse(text: &[u8]) -> Option<Version> {
    let mut parts = [0u32; 3];
    let mut i = 0;
    for (n, part) in parts.iter_mut().enumerate() {
        let digits = text[i..].iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || digits > 4 {
            return None;
        }
        *part = std::str::from_utf8(&text[i..i + digits]).ok()?.parse().ok()?;
        i += digits;
        if n < 2 {
            if text.get(i) != Some(&b'.') {
                return None;
            }
            i += 1;
        }
    }
    Some(Version(parts[0], parts[1], parts[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_version_in_program_bytes() {
        let mut bytes = vec![0u8, 1, 2];
        bytes.extend_from_slice(b"BOIII Version\0BOIII V3.1.0 - Console\0");
        assert_eq!(version_in(&bytes), Some(Version(3, 1, 0)));
        assert_eq!(version_in(b"xxBOIII V3.0.12\0"), Some(Version(3, 0, 12)));
        assert_eq!(version_in(b"BOIII V3.x"), None);
        assert_eq!(version_in(b"nothing here"), None);
        assert!(Version(3, 1, 0) >= CLIENT_DVARS && Version(3, 0, 9) < CLIENT_DVARS);
        assert_eq!(Version(3, 1, 0).to_string(), "3.1.0");
    }

    #[test]
    fn missing_file_has_no_version() {
        assert_eq!(version_of(Path::new("Z:\\no\\such\\boiii.exe")), None);
    }
}
