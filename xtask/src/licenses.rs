//! Collects the licence notices of everything that is inside the shipped
//! programs. Most of those licences ask that their text goes along with a
//! copy, so packaging stops when one is missing.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The packages of this project whose programs are shipped.
const SHIPPED: [&str; 2] = ["bsm-app", "bsm-setup"];
const TARGET: &str = "x86_64-pc-windows-msvc";
/// Licences that are the same for everybody, without a line that names the
/// author. A crate without a file can go by one of them, if it offers it.
const STANDARD: [&str; 3] = ["Apache-2.0", "BSL-1.0", "CC0-1.0"];
/// The window's fonts. Their texts do not have the usual names.
const FONTS: &str = "epaint_default_fonts";
const FONT_TEXTS: [&str; 4] = ["Hack-Regular.txt", "OFL.txt", "UFL.txt", "emoji-icon-font-mit-license.txt"];

struct Crate {
    name: String,
    version: String,
    license: String,
    home: String,
    dir: PathBuf,
}

impl Crate {
    fn title(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

/// The gateway programs, which are shipped on their own for these targets.
pub const GATEWAY: [&str; 1] = ["bsm-gateway"];
pub const GATEWAY_TARGETS: [&str; 2] = [TARGET, "x86_64-unknown-linux-musl"];

/// `THIRD-PARTY-LICENSES.txt`.
pub fn third_party(root: &Path) -> Result<String, String> {
    third_party_for(root, &SHIPPED, &[TARGET])
}

/// The same for other programs of this project, built for other targets. A
/// package that only one target needs is listed once, whichever target it is.
pub fn third_party_for(root: &Path, shipped: &[&str], targets: &[&str]) -> Result<String, String> {
    let mut crates: Vec<Crate> = Vec::new();
    for target in targets {
        for found in shipped_crates(&metadata(root, target)?, shipped)? {
            if !crates.iter().any(|c| (&c.name, &c.version) == (&found.name, &found.version)) {
                crates.push(found);
            }
        }
    }
    crates.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    let ours = root.join("xtask").join("licenses");
    let mut texts = Vec::new();
    let mut missing = Vec::new();
    for c in &crates {
        let found = texts_of(c, &ours)?;
        if found.is_empty() {
            missing.push(format!("{} ({}) {}", c.title(), c.license, c.home));
        }
        texts.extend(found.into_iter().map(|text| (c.title(), text)));
    }
    if !missing.is_empty() {
        return Err(format!(
            "no licence text for:\n  {}\nPut the text from the crate's website into xtask/licenses/<name>.txt.",
            missing.join("\n  ")
        ));
    }
    Ok(write_up(&crates, texts, shipped.contains(&"bsm-app")))
}

/// The notices for Rust's own library, which is inside every Rust program.
/// The toolchain brings them along as a web page.
pub fn rust_library(root: &Path) -> Result<Vec<u8>, String> {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let sysroot = output(Command::new(rustc).current_dir(root).args(["--print", "sysroot"]))?;
    let page = Path::new(sysroot.trim()).join("share/doc/rust/COPYRIGHT-library.html");
    fs::read(&page).map_err(|e| format!("the notices of Rust's library, {}: {e}", page.display()))
}

fn output(command: &mut Command) -> Result<String, String> {
    let out = command.output().map_err(|e| format!("could not run {command:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{command:?} failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

fn metadata(root: &Path, target: &str) -> Result<Value, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", target];
    let text = output(Command::new(cargo).current_dir(root).args(args))?;
    serde_json::from_str(&text).map_err(|e| format!("cargo metadata: {e}"))
}

/// Everything the shipped programs depend on. Not what only the build or the
/// tests need. Macros count, because the code they write is in the programs.
fn shipped_crates(metadata: &Value, shipped: &[&str]) -> Result<Vec<Crate>, String> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let packages: HashMap<String, Value> =
        list(&metadata["packages"]).into_iter().map(|p| (text(&p["id"]), p)).collect();
    let needs: HashMap<String, Vec<String>> = list(&metadata["resolve"]["nodes"])
        .iter()
        .map(|node| {
            let normal = |d: &&Value| list(&d["dep_kinds"]).iter().any(|k| k["kind"].is_null());
            (text(&node["id"]), list(&node["deps"]).iter().filter(normal).map(|d| text(&d["pkg"])).collect())
        })
        .collect();
    let is_shipped = |p: &&Value| p["source"].is_null() && shipped.contains(&text(&p["name"]).as_str());
    let mut open: Vec<String> = packages.values().filter(is_shipped).map(|p| text(&p["id"])).collect();
    if open.len() != shipped.len() {
        return Err("cargo metadata does not list the shipped programs".into());
    }
    let mut seen = BTreeSet::new();
    while let Some(id) = open.pop() {
        if seen.insert(id.clone()) {
            open.extend(needs.get(&id).cloned().unwrap_or_default());
        }
    }
    let mut crates: Vec<Crate> = seen
        .iter()
        .filter_map(|id| packages.get(id))
        .filter(|p| !p["source"].is_null()) // the project's own have LICENSE.txt
        .map(|p| Crate {
            name: text(&p["name"]),
            version: text(&p["version"]),
            license: text(&p["license"]).replace('/', " OR "),
            home: text(&p["repository"]),
            dir: Path::new(&text(&p["manifest_path"])).parent().unwrap_or(Path::new("")).to_path_buf(),
        })
        .collect();
    crates.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(crates)
}

/// The crate's own files. If it has none: the one kept here for it, or a
/// standard text that it offers.
fn texts_of(c: &Crate, ours: &Path) -> Result<Vec<String>, String> {
    let read = |path: &Path| {
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok::<_, String>(String::from_utf8_lossy(&bytes).replace("\r\n", "\n").trim_matches('\n').to_string())
    };
    let mut files = Vec::new();
    find(&c.dir, &mut files);
    files.sort();
    let mut texts = files.iter().map(|f| read(f)).collect::<Result<Vec<_>, _>>()?;
    if texts.is_empty() {
        let kept = ours.join(format!("{}.txt", c.name));
        let offered = STANDARD.iter().find(|id| offers(&c.license, id));
        if kept.is_file() {
            texts.push(read(&kept)?);
        } else if let Some(id) = offered {
            texts.push(read(&ours.join(format!("{id}.txt")))?);
        }
    }
    if c.name == FONTS {
        for name in FONT_TEXTS {
            texts.push(read(&c.dir.join("fonts").join(name))?);
        }
    }
    texts.retain(|text| !text.is_empty());
    Ok(texts)
}

/// `MIT OR Apache-2.0` offers both. With `AND`, one alone is not enough,
/// except for the fonts, whose other texts are added anyway.
fn offers(license: &str, id: &str) -> bool {
    let choice =
        license.strip_prefix('(').and_then(|l| l.split_once(") AND OFL-1.1")).map_or(license, |l| l.0);
    !choice.contains(" AND ") && choice.split(" OR ").any(|one| one.trim() == id)
}

fn find(dir: &Path, files: &mut Vec<PathBuf>) {
    const NAMES: [&str; 6] = ["license", "licence", "unlicense", "copying", "copyright", "notice"];
    let all_count = dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("licenses"));
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().to_lowercase());
        if path.is_dir() {
            // What is only for tests is not in the programs.
            if !["tests", "benches", "examples"].contains(&name.as_str()) {
                find(&path, files);
            }
        } else if (all_count || NAMES.iter().any(|n| name.starts_with(n))) && !name.ends_with(".rs") {
            files.push(path);
        }
    }
}

fn write_up(crates: &[Crate], texts: Vec<(String, String)>, with_icons: bool) -> String {
    let line = "=".repeat(78);
    let mut out = String::from(
        "Third-party software in Boiii Server Maker\n\n\
         The programs contain the open-source packages listed here, unmodified. Their\n\
         licence texts follow the list. Rust's own library is described in\n\
         LICENSES-rust-library.html",
    );
    out += if with_icons { ", and the icons in LICENSE-icons.txt.\n" } else { ".\n" };
    let source = |c: &&Crate| c.license.contains("MPL-");
    for c in crates.iter().filter(source) {
        out += &format!(
            "\n{} is under the {}. Its source code, unmodified:\n  \
             https://static.crates.io/crates/{}/{}-{}.crate\n  {}\n",
            c.title(),
            c.license,
            c.name,
            c.name,
            c.version,
            c.home
        );
    }
    out += &format!("\n{line}\nPackages\n{line}\n\n");
    for c in crates {
        out += &format!("{}  ({})  {}\n", c.title(), c.license, c.home);
    }
    // Many packages share a text, often with other line breaks.
    let mut same: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for (title, text) in texts {
        let key = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let users = &mut same.entry(key).or_insert_with(|| (text, Vec::new())).1;
        if !users.contains(&title) {
            users.push(title);
        }
    }
    let mut same: Vec<_> = same.into_values().collect();
    same.sort_by(|a, b| a.1.cmp(&b.1));
    for (text, users) in same {
        out += &format!("\n{line}\n{}\n{line}\n\n{text}\n", users.join(", "));
    }
    out.replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_crate(dir: &Path, name: &str, license: &str) -> Crate {
        Crate {
            name: name.into(),
            version: "1.0.0".into(),
            license: license.into(),
            home: String::new(),
            dir: dir.into(),
        }
    }

    #[test]
    fn every_package_in_the_programs_comes_with_its_licence() {
        let root = crate::workspace_root();
        let text = third_party(&root).unwrap();
        for part in [
            "attohttpc-",                      // where the source of the MPL package is
            "Mozilla Public License",          // and its text
            "SIL OPEN FONT LICENSE",           // Noto Emoji
            "UBUNTU FONT LICENCE",             // Ubuntu Light
            "Bitstream Vera",                  // Hack
            "Copyright (c) 2019 Gabriel Dube", // a crate without a file of its own
            "Apache License",
            "UNICODE LICENSE",
        ] {
            assert!(text.contains(part), "{part}");
        }
        assert!(!text.contains("\ntempfile "), "only tests use it");
        assert!(!text.contains("\nwinresource "), "only the build uses it");
        assert!(rust_library(&root).unwrap().len() > 1000);
    }

    #[test]
    fn the_gateway_notices_cover_both_platforms() {
        let root = crate::workspace_root();
        let text = third_party_for(&root, &GATEWAY, &GATEWAY_TARGETS).unwrap();
        // Inside both programs, and the texts that go with them.
        for package in ["\r\nquinn ", "\r\nring ", "\r\nrustls ", "\r\nrcgen ", "\r\ntokio "] {
            assert!(text.contains(package), "{package:?}");
        }
        assert!(text.contains("Apache License"), "the text of the common licence");
        assert!(!text.contains("\r\negui "), "the window is not in the gateway");
        assert!(!text.contains("\r\ntempfile "), "only tests use it");
        // Whatever the Windows programs of the project carry is a superset on that target.
        let windows = third_party_for(&root, &GATEWAY, &[TARGET]).unwrap();
        assert!(windows.len() <= text.len());
    }

    #[test]
    fn a_package_without_a_licence_text_is_not_let_through() {
        let tmp = std::env::temp_dir().join(format!("bsm-licenses-{}", std::process::id()));
        let (bare, ours) = (tmp.join("bare"), crate::workspace_root().join("xtask/licenses"));
        fs::create_dir_all(bare.join("tests")).unwrap();
        fs::write(bare.join("tests").join("LICENSE"), "of a test file").unwrap();
        let count = |name, license| texts_of(&a_crate(&bare, name, license), &ours).unwrap().len();
        assert_eq!(count("unknown", "MIT"), 0, "MIT needs the author's line");
        assert_eq!(count("unknown", "MIT AND Apache-2.0"), 0);
        assert_eq!(count("unknown", "MIT OR Apache-2.0"), 1);
        assert_eq!(count("mslnk", "MIT"), 1);
        fs::write(bare.join("LICENSE-MIT"), "its own").unwrap();
        assert_eq!(count("unknown", "MIT"), 1);
        fs::remove_dir_all(&tmp).unwrap();
    }
}
