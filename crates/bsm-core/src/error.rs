use std::fmt;

/// Errors the user can act on are separate variants so the UI can offer the
/// matching next step.
#[derive(Debug)]
pub enum Error {
    /// The dedicated server files (Steam app 545990) are not on this PC yet.
    NeedServerFiles(String),
    /// Black Ops III itself was not found (needed for the Zombies files).
    NeedGame(String),
    /// No `boiii.exe` was found and it could not be downloaded.
    NeedClient(String),
    /// An antivirus program has blocked or removed a file.
    Blocked(String),
    /// The server's program ran and was gone again within seconds.
    Exited(String),
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn other(msg: impl Into<String>) -> Self {
        Error::Other(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NeedServerFiles(m)
            | Error::NeedGame(m)
            | Error::NeedClient(m)
            | Error::Blocked(m)
            | Error::Exited(m)
            | Error::Other(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Other(e.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Other(e.to_string())
    }
}

/// What the user can do about an error of Windows.
fn next_step(e: &std::io::Error) -> &'static str {
    match e.raw_os_error() {
        // Access denied, and in use by another program.
        Some(5 | 32) => {
            " Close programs that use this file (the server or an antivirus program, for example), then try again."
        }
        Some(39 | 112) => " The drive is full. Make room, then try again.",
        _ => "",
    }
}

/// Adds the path to an I/O error, which otherwise only says "Access is
/// denied", and what to do about it.
pub fn io_ctx<T>(r: std::io::Result<T>, what: &str, path: &std::path::Path) -> Result<T> {
    r.map_err(|e| match crate::antivirus::is_behind(&e) {
        true => crate::antivirus::blocked(path),
        false => Error::Other(format!("{what} {}: {e}{}", path.display(), next_step(&e))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_of_windows_says_what_to_do_next() {
        let told = |code| {
            let failed: std::io::Result<()> = Err(std::io::Error::from_raw_os_error(code));
            io_ctx(failed, "write", std::path::Path::new(r"C:\data\settings.json")).unwrap_err().to_string()
        };
        for code in [5, 32] {
            assert!(told(code).starts_with(r"write C:\data\settings.json: "), "{}", told(code));
            assert!(told(code).ends_with(
                " Close programs that use this file (the server or an antivirus program, for example), then try again."
            ));
        }
        for code in [39, 112] {
            assert!(told(code).ends_with(" The drive is full. Make room, then try again."), "{}", told(code));
        }
        assert!(told(3).ends_with("(os error 3)"), "{}", told(3));
    }
}
