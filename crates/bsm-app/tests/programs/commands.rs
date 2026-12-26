//! What docs/COMPATIBILITY.md promises for every command: exit codes, and
//! errors in the error output.

use crate::world::{wait_for, Said, World};
use bsm_core::settings::Settings;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::process::Command;
use std::time::Duration;

/// An error: code 1, and the reason only in the error output.
#[track_caller]
fn error(said: Said, why: &str) {
    let said = said.code(1);
    assert!(said.err.contains("error: ") && said.err.contains(why), "\"{why}\" is missing in\n{}", said.err);
    assert!(!said.out.contains("error: "), "{}", said.out);
}

#[test]
fn commands_that_need_no_server() {
    let world = World::empty();
    let version = format!("Boiii Server Maker {}", env!("CARGO_PKG_VERSION"));
    for command in ["version", "--version"] {
        world.bsm(&[command]).code(0).says(&version);
    }
    world.bsm(&["help"]).code(0).says("bsm status");
    for command in ["status", "maps", "mods", "rules", "scripts", "scores", "saves", "join", "log", "report"]
    {
        let said = world.bsm(&[command]).code(0);
        assert!(!said.out.is_empty() && said.err.is_empty(), "{command}: {}", said.err);
    }
    world.bsm(&["stop"]).code(0);
    error(world.bsm(&["next"]), "is not installed");
    error(world.bsm(&["resume"]), "No playable saved game found.");

    error(world.bsm(&["dance"]), "unknown command \"dance\"");
    error(world.bsm(&["status", "--dance"]), "unknown option --dance");
    error(world.bsm(&["start", "--port"]), "--port needs a value");
    error(world.bsm(&["watch"]), "not running");
    error(world.bsm(&["watch", "--background"]), "not running");
    error(world.bsm(&["players"]), "not running");
    error(world.bsm(&["say", "hello"]), "not running");
    error(world.bsm(&["say"]), "usage");
    error(world.bsm(&["save", "9"]), "usage");
    error(world.bsm(&["kick"]), "usage");
    error(world.bsm(&["ban"]), "usage");
    error(world.bsm(&["unban", "Joe"]), "not banned");
    error(world.bsm(&["log", "many"]), "usage");
    error(world.bsm(&["favorite"]), "Black Ops III was not found");
    error(world.bsm(&["play"]), "Black Ops III was not found");
    // With a server folder of the user's own, before anything is downloaded.
    let own = world.path("own server");
    let own = own.to_str().unwrap();
    error(world.bsm(&["fetch-server", "--steam-user", "x", "--server-dir", own]), "--server-dir auto");
}

#[test]
fn rules_and_scripts_are_changed_or_refused() {
    let world = World::empty();
    world.bsm(&["rules", "weapon_set=smg"]).code(0).says("Saved.");
    world.bsm(&["rules"]).code(0).says("smg");
    error(world.bsm(&["rules", "weapon_set"]), "Write it like this");
    error(world.bsm(&["rules", "weapon_set=none_such"]), "");
    let script = world.path("home/heads.gsc");
    std::fs::write(&script, "function autoexec main() {}\n").unwrap();
    world.bsm(&["scripts", "add", script.to_str().unwrap()]).code(0).says("on   heads");
    world.bsm(&["scripts", "off", "heads"]).code(0).says("off  heads");
    world.bsm(&["scripts", "remove", "heads"]).code(0).says("No script mods yet");
    error(world.bsm(&["scripts", "on", "heads"]), "No script mod is called heads");
}

/// With the password lost, the next start would let everybody in.
#[test]
fn damaged_settings_are_left_alone_until_setup_repairs_them() {
    let world = World::ready();
    let file = world.data().join("settings.json");
    let whole = std::fs::read_to_string(&file).unwrap();
    let damaged = whole.replace("\"password\": \"\"", "\"password\": 5");
    assert_ne!(whole, damaged);
    std::fs::write(&file, &damaged).unwrap();
    for command in [&["rules", "counter=on"][..], &["start"], &["public", "--yes"]] {
        world.bsm(command).code(1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), damaged, "{command:?}");
    }
    assert!(world.run().is_none());
    world.bsm(&["setup", "--no-download", "--password", "brains"]).code(0);
    let repaired = Settings::load(&world.data());
    assert_eq!((repaired.password.as_str(), repaired.port), ("brains", world.port));
    world.bsm(&["rules", "counter=on"]).code(0);
}

/// Each command of the list is known, and ends with one of the four codes.
#[test]
fn every_promised_command_is_there() {
    let text = include_str!("../../../../docs/COMPATIBILITY.md");
    let list = text.lines().find(|line| line.starts_with("**Commands that stay:**")).unwrap();
    let commands: Vec<&str> = list.split('`').skip(1).step_by(2).collect();
    assert!(commands.contains(&"status") && commands.len() > 20, "{commands:?}");
    let world = World::empty();
    for command in commands {
        // Nothing is there that a command could download something for.
        let said = world.bsm(&[command, "--no-download"]);
        assert!(!said.err.contains("unknown command"), "{}", said.err);
        assert!((0..=3).contains(&said.code), "{command}: {}", said.code);
    }
}

#[test]
fn what_is_missing_ends_with_two() {
    let world = World::with_steam_files();
    let server = world.path("steam/steamapps/common/BO3 Server");
    std::fs::rename(&server, world.path("elsewhere")).unwrap();
    world.bsm(&["setup", "--no-download"]).code(2).says("bsm fetch-server");
    world.bsm(&["public", "--yes"]).code(2).says("bsm fetch-server");
    assert!(world.run().is_none());

    // BOIII is not in the folder of the game.
    std::fs::rename(world.path("elsewhere"), &server).unwrap();
    world.bsm(&["setup", "--no-download", "--port", &world.port.to_string()]).code(0);
    world.bsm(&["play"]).code(2).says("bsm play --install-client");
    assert!(!world.game_dir().join("boiii.exe").exists());
    world.bsm(&["play", "--install-client"]).code(0).says("Game started");
    error(world.bsm(&["favorite"]), "Close the game first");
}

#[test]
fn a_start_without_the_server_files_ends_with_two() {
    let world = World::with_steam_files();
    std::fs::rename(world.path("steam/steamapps/common/BO3 Server"), world.path("elsewhere")).unwrap();
    world.bsm(&["start"]).code(2).says("bsm fetch-server");
}

#[test]
fn commands_for_a_running_server() {
    let world = World::running();
    // Like BOIII, the stand-in ignores a command that comes within a second
    // of the last one. `bsm` asks twice, and on a busy PC that can be too few.
    let calmly = |args: &[&str]| {
        std::thread::sleep(Duration::from_millis(1100));
        world.bsm(args)
    };
    world.bsm(&["maps"]).code(0).says("zm_zod").says("<- selected");
    world.bsm(&["favorite"]).code(0).says("was added to");
    world.bsm(&["favorite"]).code(0).says("is already in");
    calmly(&["players"]).code(0).says("Nobody is in the game.");
    error(calmly(&["kick", "0"]), "There is no player number 0");
    for player in ["11000010a2b3c4d Player One", "11000010a2b3c4e Joe"] {
        world.console(&format!("stand_in join {player}"));
    }
    calmly(&["players"]).code(0).says("Player One").says("45 ms");
    calmly(&["kick", "0"]).code(0).says("Player One was removed");
    calmly(&["ban", "1"]).code(0).says("Joe was removed");
    calmly(&["players"]).code(0).says("Nobody is in the game.").says("Banned: Joe");
    world.bsm(&["unban", "Joe"]).code(0).says("Joe may join again");
    calmly(&["say", "hello", "all"]).code(0).says("Sent.");
    // The helper reads it from the console a moment later.
    wait_for("the message", || world.log().contains("rcon: say hello all").then_some(()));
    // Live actions are off.
    world.bsm(&["save", "1"]).code(3).says("Live actions are off");
}

#[test]
fn live_commands_say_whether_the_game_took_them() {
    let mut world = World::ready();
    let start = ["start", "--wait", "100", "--live", "on"];
    let script = |world: &World| {
        let there = || bsm_core::live::script_running(&world.data().join("server/UnrankedServer"));
        wait_for("the in-game script", || there().then_some(()));
    };
    world.bsm(&start).code(0);
    script(&world);
    world.bsm(&["save", "2"]).code(0).says("Delivered.");
    world.bsm(&["say", "hello"]).code(0).says("Delivered.");
    world.bsm(&["stop", "--now"]).code(0);
    world.set("BSM_STAND_IN", "deaf");
    world.bsm(&start).code(0);
    script(&world);
    world.bsm(&["save", "2"]).code(3).says("Not delivered");
    world.bsm(&["say", "hello"]).code(3).says("Not delivered");
}

#[test]
fn an_update_is_looked_for_without_judging_it() {
    let mut world = World::empty();
    error(world.bsm(&["update"]), "could not download");
    let website = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    world.set("BSM_RELEASES_ADDRESS", format!("http://{}/latest", website.local_addr().unwrap()));
    std::thread::spawn(move || {
        for version in ["99.0.0", "0.0.1"] {
            let (mut stream, _) = website.accept().unwrap();
            let _ = stream.read(&mut [0; 2048]);
            let body = format!("{{\"tag_name\":\"v{version}\"}}");
            let length = body.len();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
        }
    });
    world.bsm(&["update"]).code(0).says("Version 99.0.0 is out");
    world.bsm(&["update"]).code(0).says("is the newest");
}

#[test]
fn boiiis_data_files_are_taken_from_an_archive() {
    let world = World::empty();
    let home = world.path("home");
    std::fs::create_dir_all(home.join("boiii/data")).unwrap();
    std::fs::write(home.join("boiii/data/new.txt"), "new").unwrap();
    // It comes with Windows and writes zip files too.
    let tar = bsm_core::paths::system32().unwrap().join("tar.exe");
    let packed = Command::new(tar).args(["-a", "-c", "-f", "data.zip", "boiii"]).current_dir(&home).status();
    assert!(packed.unwrap().success());
    world.bsm(&["import-data", "data.zip"]).code(0).says("1 files unpacked");
    assert!(world.path("local/boiii/data/new.txt").is_file());
    error(world.bsm(&["import-data"]), "usage");
    error(world.bsm(&["import-data", "none.zip"]), "none.zip");
}
