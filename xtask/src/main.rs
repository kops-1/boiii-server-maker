//! Build helper: `cargo xtask package`
//!
//! Builds the release programs and produces, in `dist\`:
//!
//! * `BoiiiServerMakerSetup.exe`: the setup program with a zip of the files
//!   to install appended to it.
//! * `BoiiiServerMaker-portable.zip`: the same files to unpack anywhere.
//!
//! The installer contains only this project's own programs, a readme and the
//! licences. No game files, no BOIII client.
//!
//! `cargo xtask licenses` only writes `dist\THIRD-PARTY-LICENSES.txt`.
//!
//! `cargo xtask gateway [linux-program]` builds the gateway for people who
//! offer one, and writes `dist\bsm-gateway.zip` (and the Linux program alone,
//! `dist\bsm-gateway-linux-x86_64`, if one is given). It is not in the installer.

mod licenses;

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// (file inside the installer, file under target\release)
const PROGRAMS: [(&str, &str); 3] = [
    ("BoiiiServerMaker.exe", "BoiiiServerMaker.exe"),
    ("BoiiiServerMakerClassic.exe", "BoiiiServerMakerClassic.exe"),
    ("bsm.exe", "bsm.exe"),
];
const STUB: &str = "bsm-setup-stub.exe";
const OUTPUT: &str = "BoiiiServerMakerSetup.exe";
const NOTICES: &str = "THIRD-PARTY-LICENSES.txt";
const PORTABLE_OUTPUT: &str = "BoiiiServerMaker-portable.zip";
const GATEWAY_OUTPUT: &str = "bsm-gateway.zip";
const GATEWAY_LINUX_OUTPUT: &str = "bsm-gateway-linux-x86_64";

fn main() {
    let task = std::env::args().nth(1).unwrap_or_default();
    // Optional second argument. For `package`: file name of the installer
    // inside dist\. For `gateway`: the built Linux program to add.
    let second = std::env::args().nth(2);
    let output = second.clone().unwrap_or_else(|| OUTPUT.to_string());
    let result = match task.as_str() {
        "package" if !output.contains(['/', '\\']) && output.to_lowercase().ends_with(".exe") => {
            package(&output)
        }
        "gateway" => gateway(second.as_deref().map(Path::new)),
        "licenses" => licenses::third_party(&workspace_root()).and_then(|text| {
            let dist = workspace_root().join("dist");
            fs::create_dir_all(&dist).map_err(|e| e.to_string())?;
            fs::write(dist.join(NOTICES), text).map_err(|e| e.to_string())
        }),
        _ => Err("usage: cargo xtask package [InstallerFileName.exe], cargo xtask gateway [linux-program], or cargo xtask licenses".to_string()),
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask sits inside the workspace").to_path_buf()
}

fn package(output: &str) -> Result<(), String> {
    let root = workspace_root();
    // First, because it takes a second and the build some minutes.
    let notices = notices(&root)?;

    let release = build_release(&root, &["bsm-app", "bsm-setup"])?;
    refuse_user_path(&release, PROGRAMS.iter().map(|(_, b)| *b).chain([STUB]))?;
    println!("Installer files:");
    let zip_bytes = zip_programs(&root, &release, &notices, Layout::Installer)?;

    let stub_path = release.join(STUB);
    let stub = fs::read(&stub_path).map_err(|e| format!("{}: {e}", stub_path.display()))?;
    let dist = root.join("dist");
    fs::create_dir_all(&dist).map_err(|e| e.to_string())?;

    // The portable version: the same programs in a folder, plus `portable.txt`,
    // which makes them keep their data in a `data` folder beside them.
    let portable = dist.join(PORTABLE_OUTPUT);
    let portable_bytes = zip_programs(&root, &release, &notices, Layout::Portable)?;
    fs::write(&portable, &portable_bytes).map_err(|e| format!("{}: {e}", portable.display()))?;
    println!("Portable zip written: {} ({} KB)", portable.display(), portable_bytes.len() / 1024);

    let out = dist.join(output);
    bsm_core::payload::write_installer(&stub, &zip_bytes, &out)
        .map_err(|e| format!("{}: {e}", out.display()))?;

    // Read it back the way the installer will.
    let check = bsm_core::payload::read_payload(&out).map_err(|e| e.to_string())?;
    if check.as_deref() != Some(&zip_bytes[..]) {
        return Err("the written installer does not contain a readable payload".into());
    }
    let size = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    println!("Installer written: {} ({} KB)", out.display(), size / 1024);
    Ok(())
}

/// Builds release programs into `target\package\release`. They are built with
/// source paths rewritten, so the build PC's user name and folders are not
/// embedded in them (compilers store source paths for error messages).
fn build_release(root: &Path, packages: &[&str]) -> Result<PathBuf, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".cargo")));
    let mut flags = vec!["-C".to_string(), "target-feature=+crt-static".to_string()];
    flags.push(format!("--remap-path-prefix={}=.", root.display()));
    if let Some(home) = &cargo_home {
        flags.push(format!("--remap-path-prefix={}=cargo", home.display()));
    }
    let target_dir = root.join("target").join("package");

    println!("Building release programs...");
    let mut command = Command::new(cargo);
    command
        .current_dir(root)
        .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
        .env("CARGO_TARGET_DIR", &target_dir)
        .args(["build", "--release", "--locked"]);
    for package in packages {
        command.args(["-p", package]);
    }
    let status = command.status().map_err(|e| format!("could not run cargo: {e}"))?;
    if !status.success() {
        return Err("cargo build failed".into());
    }
    Ok(target_dir.join("release"))
}

/// Refuses to ship a program that still names this PC's user folder.
fn refuse_user_path<'a>(release: &Path, files: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    let Some(profile) = std::env::var_os("USERPROFILE") else { return Ok(()) };
    let needle = profile.to_string_lossy().to_lowercase().into_bytes();
    for file in files {
        let bytes = fs::read(release.join(file)).map_err(|e| format!("{file}: {e}"))?.to_ascii_lowercase();
        if needle.len() > 3 && bytes.windows(needle.len()).any(|w| w == &needle[..]) {
            return Err(format!("{file} contains the path {}; not packaging it", profile.to_string_lossy()));
        }
    }
    Ok(())
}

/// The gateway for people who offer one, apart from the app: a zip with the
/// Windows program and, if `linux` names a built one, the Linux program, and
/// that program alone as well, for a server that has no `unzip`.
fn gateway(linux: Option<&Path>) -> Result<(), String> {
    let root = workspace_root();
    let read = |path: &Path| fs::read(path).map_err(|e| format!("{}: {e}", path.display()));
    let linux = match linux {
        Some(path) => {
            let bytes = read(path)?;
            if !bytes.starts_with(b"\x7fELF") {
                return Err(format!("{} is not a Linux program", path.display()));
            }
            Some(bytes)
        }
        None => None,
    };
    // First, because it takes a second and the build some minutes.
    let mut files: Vec<(String, Vec<u8>, u32)> = Vec::new();
    for (name, bytes) in gateway_notices(&root)? {
        files.push((name, bytes, 0o644));
    }
    let release = build_release(&root, &["bsm-gateway"])?;
    refuse_user_path(&release, ["bsm-gateway.exe"])?;
    files.push(("windows-x64/bsm-gateway.exe".into(), read(&release.join("bsm-gateway.exe"))?, 0o755));
    if let Some(bytes) = &linux {
        files.push(("linux-x86_64/bsm-gateway".into(), bytes.clone(), 0o755));
    }
    files.push(("README.txt".into(), read(&root.join("installer").join("GATEWAY-README.txt"))?, 0o644));

    let dist = root.join("dist");
    fs::create_dir_all(&dist).map_err(|e| e.to_string())?;
    let zip = zip_gateway(&files)?;
    let out = dist.join(GATEWAY_OUTPUT);
    fs::write(&out, &zip).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("Gateway zip written: {} ({} KB)", out.display(), zip.len() / 1024);
    if let Some(bytes) = linux {
        let alone = dist.join(GATEWAY_LINUX_OUTPUT);
        fs::write(&alone, &bytes).map_err(|e| format!("{}: {e}", alone.display()))?;
        println!("Linux program written: {} ({} KB)", alone.display(), bytes.len() / 1024);
    }
    Ok(())
}

/// The notices of what is inside the gateway, for both of its platforms.
fn gateway_notices(root: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let read = |path: PathBuf| fs::read(&path).map_err(|e| format!("{}: {e}", path.display()));
    let text = licenses::third_party_for(root, &licenses::GATEWAY, &licenses::GATEWAY_TARGETS)?;
    Ok(vec![
        ("LICENSE.txt".into(), read(root.join("LICENSE"))?),
        (NOTICES.into(), text.into_bytes()),
        ("LICENSES-rust-library.html".into(), licenses::rust_library(root)?),
    ])
}

/// Zips (name, content, Unix mode). The mode keeps the Linux program runnable.
fn zip_gateway(files: &[(String, Vec<u8>, u32)]) -> Result<Vec<u8>, String> {
    let mut zip_bytes = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut zip_bytes);
    for (name, bytes, mode) in files {
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(*mode);
        zip.start_file(name.as_str(), options).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
        println!("  + {name} ({} KB)", bytes.len() / 1024);
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(zip_bytes.into_inner())
}

/// How the shipped files are arranged inside a zip.
#[derive(Clone, Copy, PartialEq)]
enum Layout {
    /// Files at the top level; the installer unpacks them into the chosen folder.
    Installer,
    /// Everything inside a `BoiiiServerMaker` folder, plus the portable marker.
    Portable,
}

/// The licences, as (file inside the package, content). `.txt`, so that a
/// double-click opens them.
fn notices(root: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let read = |path: PathBuf| fs::read(&path).map_err(|e| format!("{}: {e}", path.display()));
    Ok(vec![
        ("LICENSE.txt".into(), read(root.join("LICENSE"))?),
        ("LICENSE-icons.txt".into(), read(root.join("assets").join("icons").join("LICENSE.txt"))?),
        (NOTICES.into(), licenses::third_party(root)?.into_bytes()),
        ("LICENSES-rust-library.html".into(), licenses::rust_library(root)?),
    ])
}

/// Zips the release programs, the user guide and the licences.
fn zip_programs(
    root: &Path,
    release: &Path,
    notices: &[(String, Vec<u8>)],
    layout: Layout,
) -> Result<Vec<u8>, String> {
    let folder = match layout {
        Layout::Installer => "",
        Layout::Portable => "BoiiiServerMaker/",
    };
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, built) in PROGRAMS {
        let path = release.join(built);
        files.push((name.to_string(), fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?));
    }
    let readme = root.join("installer").join("README.txt");
    files.push(("README.txt".into(), fs::read(&readme).map_err(|e| format!("{}: {e}", readme.display()))?));
    files.extend(notices.iter().cloned());
    if layout == Layout::Portable {
        files.push(("portable.txt".into(), Vec::new()));
    }

    let mut zip_bytes = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut zip_bytes);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in &files {
        zip.start_file(format!("{folder}{name}"), options).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
        if layout == Layout::Installer {
            println!("  + {name} ({} KB)", bytes.len() / 1024);
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(zip_bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Links that open in the browser when somebody presses a button, other
    /// names of discord.com, which is what is asked, and names in examples.
    const NOT_CONTACTED: [&str; 9] = [
        "canary.discord.com",
        "discordapp.com",
        "example.gg",
        "name.joinmc.link",
        "playit.gg",
        "ptb.discord.com",
        "schemas.xmlsoap.org",
        "steamcommunity.com",
        "store.steampowered.com",
    ];

    #[test]
    fn the_gateway_zip_keeps_the_linux_program_runnable() {
        let files = vec![
            ("windows-x64/bsm-gateway.exe".to_string(), b"MZ".to_vec(), 0o755),
            ("linux-x86_64/bsm-gateway".to_string(), b"\x7fELF".to_vec(), 0o755),
            ("README.txt".to_string(), b"read me".to_vec(), 0o644),
        ];
        let bytes = zip_gateway(&files).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        for (name, content, mode) in &files {
            let mut entry = zip.by_name(name).unwrap();
            assert_eq!(entry.unix_mode(), Some(0o100000 | mode), "{name}");
            let mut read = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut read).unwrap();
            assert_eq!(&read, content, "{name}");
        }
    }

    fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("tests.rs") {
                found.push(path);
            }
        }
    }

    /// Names like `api.github.com` in the code, without comments and tests.
    fn hosts(code: &str) -> Vec<String> {
        let code = code.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
        let lines = code.lines().filter(|l| !l.trim_start().starts_with("//"));
        let words = lines.flat_map(|l| l.split(|c: char| !(c.is_ascii_alphanumeric() || ".-".contains(c))));
        let is_host = |w: &&str| {
            let ending = w.rsplit_once('.').map(|(_, ending)| ending);
            ending.is_some_and(|e| ["com", "net", "org", "lol", "gg", "io", "dev", "link"].contains(&e))
                && w.starts_with(|c: char| c.is_ascii_alphanumeric())
                && !w.starts_with("self.")
        };
        words.filter(is_host).map(str::to_string).collect()
    }

    #[test]
    fn the_guides_name_every_address_that_is_contacted() {
        let root = workspace_root();
        let mut files = Vec::new();
        sources(&root.join("crates"), &mut files);
        let mut all: Vec<String> =
            files.iter().flat_map(|f| hosts(&fs::read_to_string(f).unwrap().replace("\r\n", "\n"))).collect();
        all.sort();
        all.dedup();
        for known in ["api.ipify.org", "master.ezz.lol", "stun.cloudflare.com", "steamcdn-a.akamaihd.net"] {
            assert!(all.iter().any(|h| h == known), "{known} is not found in the code any more");
        }
        for guide in ["README.md", "installer/README.txt"] {
            let text = fs::read_to_string(root.join(guide)).unwrap();
            let (_, section) = text.split_once("What this program contacts, and when").unwrap();
            for host in &all {
                let known = NOT_CONTACTED.iter().any(|n| n.contains(host.as_str()));
                assert!(
                    known || section.contains(host.as_str()),
                    "{guide} does not say when {host} is contacted"
                );
            }
        }
    }
}
