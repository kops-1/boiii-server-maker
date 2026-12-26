use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Folder that holds the running program.
pub fn exe_dir() -> PathBuf {
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `%LOCALAPPDATA%` of the current user.
pub fn local_app_data() -> PathBuf {
    if let Some(v) = env::var_os("LOCALAPPDATA") {
        return PathBuf::from(v);
    }
    if let Some(v) = env::var_os("USERPROFILE") {
        return PathBuf::from(v).join("AppData").join("Local");
    }
    exe_dir()
}

/// Where this program keeps settings, logs, steamcmd and (by default) the
/// server. See [`data_dir_of`].
pub fn data_dir() -> PathBuf {
    data_dir_of(&exe_dir())
}

/// The data folder of the copy of this program in `program_dir`. The setup
/// program runs from somewhere else and has to ask for the copy it works on.
///
/// 1. `BSM_DATA_DIR` if set (used by tests and by people who want it elsewhere).
/// 2. `<program folder>\data` if a file named `portable.txt` sits next to the
///    program: the whole folder can then be moved or carried on a USB drive.
/// 3. `%LOCALAPPDATA%\BoiiiServerMaker` otherwise.
pub fn data_dir_of(program_dir: &Path) -> PathBuf {
    data_dir_with(program_dir, env::var_os("BSM_DATA_DIR"))
}

fn data_dir_with(program_dir: &Path, elsewhere: Option<OsString>) -> PathBuf {
    if let Some(v) = elsewhere.filter(|v| !v.is_empty()) {
        return PathBuf::from(v);
    }
    if program_dir.join("portable.txt").exists() {
        return program_dir.join("data");
    }
    local_app_data().join(crate::APP_NAME)
}

/// The folder BOIII itself keeps its scripts and player data in.
pub fn boiii_data_dir() -> PathBuf {
    local_app_data().join("boiii")
}

/// Windows system folder, from the environment rather than a fixed `C:\Windows`.
pub fn system32() -> Option<PathBuf> {
    env::var_os("SystemRoot").or_else(|| env::var_os("windir")).map(|r| PathBuf::from(r).join("System32"))
}

/// Lower-case, backslash-separated form used to compare paths.
pub fn norm(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).to_string();
    s.trim_end_matches('\\').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_portable_copy_has_its_data_beside_it() {
        let tmp = tempfile::tempdir().unwrap();
        let (portable, installed) = (tmp.path().join("stick"), tmp.path().join("installed"));
        std::fs::create_dir_all(&portable).unwrap();
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::write(portable.join("portable.txt"), "").unwrap();
        assert_eq!(data_dir_with(&portable, None), portable.join("data"));
        assert_eq!(data_dir_with(&installed, Some("".into())), local_app_data().join(crate::APP_NAME));
        assert_eq!(data_dir_with(&portable, Some(r"D:\Else".into())), Path::new(r"D:\Else"));
    }
}
