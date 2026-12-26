//! Starting, watching and stopping.

use crate::world::{is_there, wait_for, World, MAP};
use std::time::{Duration, SystemTime};

#[test]
fn a_server_is_started_shown_and_stopped() {
    let world = World::ready();
    world.bsm(&["status"]).code(0).says("Server: stopped");
    world.bsm(&["start", "--wait", "100"]).code(0).says("Server: RUNNING");
    let pid = world.server();
    assert!(is_there(pid));
    let running = format!("RUNNING on UDP port {} (process {pid}) - map {MAP}, players 0/", world.port);
    world.wait_for_status(&running);
    world.bsm(&["status"]).code(0).says("Nobody looks after it");
    // The helper has read it from the console of the server.
    wait_for("the log", || world.log().contains("Loading zm_zod done").then_some(()));
    world.bsm(&["log"]).code(0).says("[NET] Socket bound on port");

    world.bsm(&["stop"]).code(0).says("Stopped server process");
    assert!(!is_there(pid) && world.run().is_none());
    world.bsm(&["status"]).code(0).says("Server: stopped");
    world.bsm(&["stop"]).code(0).says("was not running");
}

#[test]
fn a_second_start_leaves_the_first_server_alone() {
    let world = World::running();
    let pid = world.server();
    world.bsm(&["start"]).code(1).says("already running");
    assert_eq!(world.server(), pid);
    world.bsm(&["status"]).code(0).says(&format!("(process {pid})"));
}

#[test]
fn a_server_that_refuses_to_start_is_an_error_and_can_be_started_again() {
    let mut world = World::ready();
    world.set("BSM_STAND_IN", "refuse");
    world.bsm(&["start"]).code(1).says("exited right after starting").says("Missing required data");
    assert!(world.run().is_none());
    world.set("BSM_STAND_IN", "");
    world.bsm(&["start", "--wait", "100"]).code(0);
}

#[test]
fn without_a_map_nobody_is_told_that_the_server_runs() {
    let mut world = World::ready();
    world.set("BSM_STAND_IN", "no_map");
    world.bsm(&["start", "--wait", "1"]).code(3).says("Server: starting");
    world.set("BSM_STAND_IN", "script_error");
    world.bsm(&["stop"]).code(0);
    world.bsm(&["start", "--wait", "100"]).code(3).says("Server: NO MAP").says("_zm.gsc, line 7");
    // Nobody can be on it, so a new start takes its place.
    world.set("BSM_STAND_IN", "");
    let before = world.server();
    world.bsm(&["start", "--wait", "100"]).code(0);
    assert!(!is_there(before));
}

#[test]
fn a_crashed_server_comes_back_until_somebody_stops_it() {
    let mut world = World::running();
    world.set("BSM_HURRY", "10");
    let first = world.server();
    let watch = world.start_bsm(&["watch"]);
    watch.wait_until_it_says("Server: RUNNING");
    world.bsm(&["watch"]).code(0).says("Another window of this program looks after the server");

    world.console("stand_in crash");
    let second = world.wait_for_another(first);
    watch.wait_until_it_says("invalid memory access in BlackOps3.exe + 0x12AB");
    watch.wait_until_it_says("stopped unexpectedly: starting it again");
    wait_for("the note about the crash", || world.run().and_then(|run| run.mended));
    world.bsm(&["status"]).code(0).says("stopped unexpectedly and was started again");

    world.bsm(&["stop"]).code(0);
    watch.ends().code(0).says("The server was stopped.");
    assert!(!is_there(second) && world.run().is_none(), "it stays stopped");
}

#[test]
fn a_server_that_crashes_every_time_is_given_up() {
    let mut world = World::running();
    world.set("BSM_HURRY", "10");
    world.set("BSM_STAND_IN", "crash");
    let watch = world.start_bsm(&["watch"]);
    watch.wait_until_it_says("Server: RUNNING");
    world.console("stand_in crash");
    watch.wait_until_it_says("the server keeps crashing, so it is not started again");
    let last = world.server();
    std::thread::sleep(Duration::from_secs(3)); // fifteen looks
    assert_eq!(world.server(), last, "that was the last word");
    world.bsm(&["status"]).code(0).says("Server: CRASHED");
    // One at least for each try, and the one before.
    assert!(world.log().matches("CRASH DETECTED").count() >= 4);
    world.bsm(&["stop"]).code(0);
    watch.ends().code(0);
}

/// No look ever sees one of them, and a start before them has failed.
#[test]
fn crashes_after_a_start_that_failed_are_given_up_too() {
    let mut world = World::running();
    world.set("BSM_HURRY", "10");
    world.set("BSM_STAND_IN", "brief");
    let watch = world.start_bsm(&["watch"]);
    watch.wait_until_it_says("Server: RUNNING");
    world.starts_fail(true);
    world.console("stand_in crash");
    watch.wait_until_it_says("Missing machinecfg/playlists.info");
    world.starts_fail(false);
    watch.wait_until_it_says("the server keeps crashing, so it is not started again");
}

/// A window or a terminal is closed while the server could not be started
/// again: whoever takes over has never seen it running.
#[test]
fn whoever_takes_over_goes_on_with_a_server_that_is_down() {
    let mut world = World::running();
    world.set("BSM_HURRY", "10");
    let first = world.server();
    let watch = world.start_bsm(&["watch"]);
    watch.wait_until_it_says("Server: RUNNING");
    world.starts_fail(true);
    world.console("stand_in crash");
    watch.wait_until_it_says("Missing machinecfg/playlists.info");
    watch.close();
    assert!(!is_there(first));

    let _unseen = world.start_bsm(&["watch", "--unseen"]);
    wait_for("the part in the background", || bsm_core::background::is_on(&world.data()).then_some(()));
    world.starts_fail(false);
    world.wait_for_another(first);
}

#[test]
fn a_server_that_does_not_answer_any_more_is_replaced() {
    let mut world = World::running();
    // Five minutes of silence become three seconds.
    world.set("BSM_HURRY", "100");
    let first = world.server();
    let watch = world.start_bsm(&["watch"]);
    watch.wait_until_it_says("Server: RUNNING");
    world.console("stand_in freeze");
    world.wait_for_another(first);
    watch.wait_until_it_says("has not answered for minutes");
    assert!(!is_there(first), "the frozen one was ended");
}

#[test]
fn a_slow_restart_by_another_program_does_not_end_the_watching() {
    let mut world = World::ready();
    let workshop = world.path("steam/steamapps/workshop/content/311210");
    for (id, name) in [("41", "zm_one"), ("42", "zm_two")] {
        let folder = workshop.join(id);
        std::fs::create_dir_all(&folder).unwrap();
        let about =
            format!(r#"{{"PublisherID":"{id}","FolderName":"{name}","Type":"map","Title":"{name}"}}"#);
        std::fs::write(folder.join("workshop.json"), about).unwrap();
        std::fs::write(folder.join(format!("{name}.ff")), name).unwrap();
    }
    world.bsm(&["start", "--wait", "100", "--rotation", "zm_one,zm_two"]).code(0).says("map zm_one");
    world.set("BSM_HURRY", "10");
    let mut watch = world.start_bsm(&["watch"]);
    watch.wait_until_it_says("Server: RUNNING");

    // Five seconds without a server: at this speed, a stop on purpose ends the
    // watching after two.
    let first = world.server();
    world.set("BSM_STAND_IN", "slow");
    world.bsm(&["next"]).code(0);
    let second = world.wait_for_another(first);
    world.wait_for_status("map zm_two");
    assert!(!watch.has_ended());

    // It still looks after the server, and has not started one of its own.
    assert_eq!(world.log().matches("Socket bound").count(), 2);
    world.console("stand_in crash");
    world.wait_for_another(second);
}

#[test]
fn the_part_in_the_background_looks_after_the_server_too() {
    let mut world = World::running();
    world.set("BSM_HURRY", "10");
    let first = world.server();
    // It comes back at once, although its output is read here.
    world.bsm(&["watch", "--background"]).code(0).says("in the background");
    let on = || bsm_core::background::is_on(&world.data()).then_some(());
    wait_for("the part in the background", on);
    world.bsm(&["status"]).code(0).says("Looked after in the background");
    world.console("stand_in crash");
    let second = world.wait_for_another(first);

    // A terminal takes over.
    let watch = world.start_bsm(&["watch"]);
    watch.wait_until_it_says("Taking over from the background");
    watch.wait_until_it_says("Looking after the server");
    assert!(on().is_none());
    world.console("stand_in crash");
    world.wait_for_another(second);
    world.bsm(&["stop"]).code(0);
    watch.ends().code(0);
}

/// A saved game with one player, in the format of `servermaker_menu.gsc`.
fn save(world: &World, slot: &str, round: u32, age: u64) -> std::path::PathBuf {
    let path = bsm_core::saves::file(&world.data().join("server/UnrankedServer"), slot);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = format!("BSMSAVE;1\nmap;{MAP}\nround;{round}\npower;1\nplayer;500;-;-;Joe\n");
    std::fs::write(&path, text).unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(age)).unwrap();
    path
}

#[test]
fn the_newest_game_is_resumed_and_a_copy_of_it_is_kept() {
    let world = World::ready();
    save(&world, "1", 30, 500);
    let newest = save(&world, "2", 12, 100);
    save(&world, "3", 20, 900);
    let before = std::fs::read(&newest).unwrap();
    let said = world.bsm(&["resume", "--wait", "100"]).code(0).says("Server: RUNNING");
    let said = said.says(&format!("Resuming {MAP} at round 12 from slot 2."));
    let copy = newest.with_file_name("before_resume_2.txt");
    assert!(said.out.contains("before_resume_2.txt"), "{}", said.out);
    assert_eq!(std::fs::read(&copy).unwrap(), before);
    assert!(!world.path("data/public.json").exists(), "nothing was opened");
    assert!(said.out.contains("Continuing from saved game slot 2"), "{}", said.out);

    // The running game is left alone, and so is the copy.
    let pid = world.server();
    std::fs::write(&newest, "BSMSAVE;1\n").unwrap();
    world.bsm(&["resume"]).code(1).says("Stop the server before resuming");
    assert_eq!((world.server(), std::fs::read(&copy).unwrap()), (pid, before));
}
