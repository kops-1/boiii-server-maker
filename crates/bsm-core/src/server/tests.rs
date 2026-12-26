use super::*;
use std::cell::RefCell;

/// A fake PC inside a temp folder: Steam with two libraries, the game in
/// one, the Steam-installed server (with a linked workshop folder) in the other.
struct Fake {
    _tmp: tempfile::TempDir,
    libs: Vec<PathBuf>,
    game: PathBuf,
    steam_server: PathBuf,
    data: PathBuf,
}

fn fake(with_game: bool, with_server: bool, client_in_game: bool) -> Fake {
    let tmp = tempfile::tempdir().unwrap();
    let lib1 = tmp.path().join("Steam");
    let lib2 = tmp.path().join("Second Library");
    for l in [&lib1, &lib2] {
        fs::create_dir_all(l.join("steamapps").join("common")).unwrap();
    }
    let game = lib2.join("steamapps").join("common").join("Call of Duty Black Ops III");
    if with_game {
        let zone = game.join("zone");
        fs::create_dir_all(zone.join("snd")).unwrap();
        for f in [
            "zm_patch.ff",
            "zm_common.ff",
            "zm_levelcommon.ff",
            "zm_common.fd",
            "zm_zod.ff",
            "en_zm_zod.ff",
            "zm_zod_patch.fd",
        ] {
            fs::write(zone.join(f), f.as_bytes()).unwrap();
        }
        for f in ["mp_common.ff", "core_patch.ff", "cp_common.fd", "readme.txt"] {
            fs::write(zone.join(f), b"not zombies").unwrap();
        }
        fs::write(zone.join("snd").join("zm.sabs"), b"sound").unwrap();
        if client_in_game {
            fs::write(game.join(CLIENT_EXE), b"MZ client").unwrap();
        }
        fs::write(
            lib2.join("steamapps").join("appmanifest_311210.acf"),
            "\"AppState\"\n{\n\"installdir\" \"Call of Duty Black Ops III\"\n}",
        )
        .unwrap();
    }
    let steam_server =
        lib1.join("steamapps").join("common").join("Call of Duty Black Ops III 545990").join(SERVER_SUBDIR);
    if with_server {
        fs::create_dir_all(steam_server.join("zone")).unwrap();
        fs::write(steam_server.join(SERVER_EXE), b"MZ server").unwrap();
        fs::create_dir_all(steam_server.join("machinecfg")).unwrap();
        fs::write(steam_server.join("machinecfg/playlists.info"), "Steam").unwrap();
        fs::write(steam_server.join("zone").join("core_common.ff"), b"core").unwrap();
        let workshop = lib1.join("steamapps").join("workshop").join("content").join("311210").join("42");
        fs::create_dir_all(&workshop).unwrap();
        fs::write(workshop.join("big_map.ff"), vec![1u8; 10_000]).unwrap();
        fsutil::make_junction(&workshop, &steam_server.join("usermaps").join("42").join("zone")).unwrap();
        fs::write(
            lib1.join("steamapps").join("appmanifest_545990.acf"),
            "\"AppState\"\n{\n\"installdir\" \"Call of Duty Black Ops III 545990\"\n}",
        )
        .unwrap();
    }
    let data = tmp.path().join("app data");
    Fake { libs: vec![lib1, lib2], game, steam_server, data, _tmp: tmp }
}

const BOIIIS_LOBBY_SCRIPT: &str = r"data\lobby_scripts\server_lobby_selector\__init__.lua";

fn env_of(f: &Fake, settings: Settings) -> Env {
    let boiii_dir = f.data.join("boiii");
    fs::create_dir_all(boiii_dir.join("data").join("launcher")).unwrap();
    fs::write(boiii_dir.join("data").join("launcher").join("main.html"), "x").unwrap();
    let lobby = boiii_dir.join(BOIIIS_LOBBY_SCRIPT);
    fs::create_dir_all(lobby.parent().unwrap()).unwrap();
    fs::write(lobby, "-- BOIII's own").unwrap();
    Env { boiii_dir, ..Env::new(settings, f.data.clone(), f.libs.clone()) }
}

/// Default settings with the scoreboard off: a server with no script of ours.
fn plain() -> Settings {
    Settings { scoreboard: false, ..Default::default() }
}

fn no_download() -> SetupOptions {
    SetupOptions { download_client: false, repair: false }
}

#[test]
fn playlist_is_recovered_from_steam_without_overwriting_a_local_copy() {
    let f = fake(true, true, true);
    let env = env_of(&f, plain());
    let missing = Env { steam_server_dir: None, ..env_of(&f, plain()) };
    assert!(setup::ensure_playlist(&missing, &|_| {}).is_err());
    setup::ensure_playlist(&env, &|_| {}).unwrap();
    let path = env.server_dir.join("machinecfg/playlists.info");
    assert_eq!(fs::read_to_string(&path).unwrap(), "Steam");
    fs::write(&path, "personal").unwrap();
    setup::ensure_playlist(&env, &|_| {}).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), "personal");
}

#[test]
fn map_sound_banks_reach_a_server_with_its_own_sound_folder() {
    let f = fake(true, true, true);
    // The dedicated server ships a sound folder with the common banks only.
    let server_snd = f.steam_server.join("zone").join("snd").join("all");
    fs::create_dir_all(&server_snd).unwrap();
    fs::write(server_snd.join("zm_common.all.sabl"), b"server common").unwrap();
    let game_snd = f.game.join("zone").join("snd");
    for (dir, name) in [
        ("all", "zm_common.all.sabl"),
        ("all", "zm_zod.all.sabl"),
        ("en", "zm_zod_patch.en.sabs"),
        ("en", "mp_common.en.sabs"),
        ("all", "zm_tomb.all.sabl"),
    ] {
        fs::create_dir_all(game_snd.join(dir)).unwrap();
        fs::write(game_snd.join(dir).join(name), format!("game {name}")).unwrap();
    }
    let env = env_of(&f, plain());
    let lines = RefCell::new(Vec::<String>::new());
    run_setup(&env, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();

    let snd = env.zone_dir().join("snd");
    assert!(!fsutil::is_reparse_point(&snd));
    assert_eq!(fs::read(snd.join("all").join("zm_zod.all.sabl")).unwrap(), b"game zm_zod.all.sabl");
    assert_eq!(fs::read(snd.join("en").join("zm_zod_patch.en.sabs")).unwrap(), b"game zm_zod_patch.en.sabs");
    // The server's own bank stays; banks of maps it does not play are not copied.
    assert_eq!(fs::read(snd.join("all").join("zm_common.all.sabl")).unwrap(), b"server common");
    assert!(!snd.join("en").join("mp_common.en.sabs").exists());
    assert!(!snd.join("all").join("zm_tomb.all.sabl").exists());
    assert!(
        lines.borrow().iter().any(|l| l.contains("Zombies sound files: 2 copied")),
        "{:?}",
        lines.borrow()
    );

    // A zero-filled bank is replaced; a second run copies nothing.
    let bank = snd.join("all").join("zm_zod.all.sabl");
    fs::write(&bank, vec![0u8; 20]).unwrap();
    lines.borrow_mut().clear();
    run_setup(&env, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert_eq!(fs::read(&bank).unwrap(), b"game zm_zod.all.sabl");
    lines.borrow_mut().clear();
    run_setup(&env, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert!(!lines.borrow().iter().any(|l| l.contains("Zombies sound files")), "{:?}", lines.borrow());

    // After an update of the game, or half a copy: another size or end.
    let good = b"game zm_zod.all.sabl";
    for other in [&b"game of an older version"[..], &b"game zm_zod.\0\0\0\0\0\0\0\0"[..]] {
        fs::write(&bank, other).unwrap();
        ensure_map_sounds(&env, &|_| {}).unwrap();
        assert_eq!(fs::read(&bank).unwrap(), good);
    }
    // Damage in the middle takes "Repair files", also in the server's own banks.
    let long: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8 + 1).collect();
    let mut damaged = long.clone();
    damaged[1000] = 0;
    fs::write(game_snd.join("all").join("zm_zod.all.sabl"), &long).unwrap();
    fs::write(&bank, &damaged).unwrap();
    let common = snd.join("all").join("zm_common.all.sabl");
    fs::write(&common, b"server cOmmon").unwrap();
    ensure_map_sounds(&env, &|_| {}).unwrap();
    assert_eq!(fs::read(&bank).unwrap(), damaged, "it would take long at every start");
    run_setup(&env, SetupOptions { download_client: false, repair: true }, &|_| {}).unwrap();
    assert_eq!(fs::read(&bank).unwrap(), long);
    assert_eq!(fs::read(&common).unwrap(), b"server common");
}

#[test]
fn a_sound_link_to_a_copy_of_the_game_without_the_banks_is_made_again() {
    let f = fake(true, true, true);
    let bank = |snd: &Path, name: &str| {
        fs::create_dir_all(snd.join("en")).unwrap();
        fs::write(snd.join("en").join(name), format!("bank {name}")).unwrap();
    };
    let game_snd = f.game.join("zone").join("snd");
    bank(&game_snd, "zm_zod_patch.en.sabs");
    // Used before, and still there, but only with the sounds of another map.
    let old_snd = f.data.join("old game").join("zone").join("snd");
    bank(&old_snd, "zm_stalingrad_patch.en.sabs");

    let env = env_of(&f, plain());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let snd = env.zone_dir().join("snd");
    let lead_to = |target: &Path| {
        fs::remove_dir(&snd).unwrap();
        fsutil::make_junction(target, &snd).unwrap();
    };
    let leads_to = || norm(&fsutil::link_target(&snd).unwrap());
    lead_to(&old_snd);

    let lines = RefCell::new(Vec::<String>::new());
    ensure_map_sounds(&env, &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert_eq!(leads_to(), norm(&game_snd));
    assert!(snd.join("en").join("zm_zod_patch.en.sabs").is_file());
    assert_eq!(lines.borrow().len(), 1, "{:?}", lines.borrow());
    // Only the link went: the old folder has what it had, and nothing more.
    assert!(old_snd.join("en").join("zm_stalingrad_patch.en.sabs").is_file());
    assert!(!old_snd.join("en").join("zm_zod_patch.en.sabs").exists());

    // Once is enough.
    lines.borrow_mut().clear();
    ensure_map_sounds(&env, &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert!(lines.borrow().is_empty(), "{:?}", lines.borrow());

    // A link to another folder that has all the banks stays.
    bank(&old_snd, "zm_zod_patch.en.sabs");
    lead_to(&old_snd);
    ensure_map_sounds(&env, &|_| {}).unwrap();
    assert_eq!(leads_to(), norm(&old_snd));
    // With the same size they are compared by "Repair files", with another at once.
    fs::write(old_snd.join("en").join("zm_zod_patch.en.sabs"), "BANK zm_zod_patch.en.sabs").unwrap();
    ensure_map_sounds(&env, &|_| {}).unwrap();
    assert_eq!(leads_to(), norm(&old_snd));
    let repair = SetupOptions { download_client: false, repair: true };
    run_setup(&env, repair, &|_| {}).unwrap();
    assert_eq!(leads_to(), norm(&game_snd));
    fs::write(old_snd.join("en").join("zm_zod_patch.en.sabs"), "of an older version of the game").unwrap();
    lead_to(&old_snd);
    ensure_map_sounds(&env, &|_| {}).unwrap();
    assert_eq!(leads_to(), norm(&game_snd));

    // A server install with sounds of its own is not written over the game's.
    let server_snd = f.steam_server.join("zone").join("snd").join("en");
    fs::create_dir_all(&server_snd).unwrap();
    fs::write(server_snd.join("zm_zod_patch.en.sabs"), "of the server").unwrap();
    run_setup(&env, repair, &|_| {}).unwrap();
    let game_bank = game_snd.join("en").join("zm_zod_patch.en.sabs");
    assert_eq!(fs::read(game_bank).unwrap(), b"bank zm_zod_patch.en.sabs");
}

/// The game takes what follows a semicolon for a command, in a comment too.
#[test]
fn comments_in_the_config_have_no_semicolon() {
    let cfg = config_text(&Settings::default(), &official("zm_zod"), "pw", false).unwrap();
    let bad: Vec<_> = cfg.lines().filter(|l| l.starts_with("//") && l.contains(';')).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn a_setup_that_was_cut_off_is_finished_by_the_next_one() {
    let f = fake(true, true, true);
    let big: Vec<u8> = (0..900_000u32).map(|i| (i % 251) as u8 + 1).collect();
    let mut cut = big.clone();
    cut[300_000..].fill(0);
    fs::write(f.game.join("zone").join("zm_zod.ff"), &big).unwrap();
    fs::write(f.steam_server.join("zone").join("core_common.ff"), &big).unwrap();
    let env = env_of(&f, Settings::default());
    // The right size, but only the start of the content, and no program yet.
    fs::create_dir_all(env.zone_dir()).unwrap();
    fs::write(env.zone_dir().join("zm_zod.ff"), &cut).unwrap();
    fs::write(env.zone_dir().join("core_common.ff"), &cut).unwrap();
    assert!(!env.has_server_files());

    server_files_at_hand(&env).expect("Steam has them");
    run_setup(&env, no_download(), &|_| {}).unwrap();
    assert!(env.has_server_files());
    assert_eq!(fs::read(env.zone_dir().join("zm_zod.ff")).unwrap(), big);
    assert_eq!(fs::read(env.zone_dir().join("core_common.ff")).unwrap(), big);
}

#[test]
fn a_full_drive_is_reported_before_the_copy() {
    const GB: u64 = 1024 * 1024 * 1024;
    let folder = Path::new(r"C:\server");
    let error = need_room(folder, 5 * GB, Some(2 * GB)).unwrap_err().to_string();
    assert!(error.contains("5.5 GB are needed") && error.contains("2.0 GB are free"), "{error}");
    assert!(need_room(folder, 5 * GB, Some(6 * GB)).is_ok());
    assert!(need_room(folder, 0, Some(0)).is_ok(), "nothing to copy");
    assert!(need_room(folder, 5 * GB, None).is_ok(), "not known");
}

#[test]
fn an_unfinished_steam_install_is_waited_for() {
    let f = fake(true, true, true);
    let manifest = f.libs[0].join("steamapps").join("appmanifest_545990.acf");
    let text = fs::read_to_string(&manifest).unwrap();
    let downloading = text.replace("\"installdir\"", "\"StateFlags\" \"1026\"\n\"installdir\"");
    fs::write(&manifest, downloading).unwrap();
    let env = env_of(&f, Settings::default());
    let error = run_setup(&env, no_download(), &|_| {}).unwrap_err().to_string();
    assert!(error.contains("Steam has not finished"), "{error}");
    assert_eq!(server_files_at_hand(&env).unwrap_err().to_string(), error);
    assert!(format_checks(&checks(&env)).contains("Steam has not finished"));
    assert!(!env.has_server_files());

    fs::write(&manifest, text).unwrap();
    run_setup(&env, no_download(), &|_| {}).unwrap();
}

#[test]
fn power_loss_damage_is_noticed_and_repaired() {
    let f = fake(true, true, true);
    // Give the fake files real-looking content (the helper writes short text).
    let big = vec![7u8; 700_000];
    let mut exe = b"MZ".to_vec();
    exe.extend_from_slice(&big);
    fs::write(f.game.join(CLIENT_EXE), &exe).unwrap();
    fs::write(f.steam_server.join(SERVER_EXE), &exe).unwrap();
    fs::write(f.game.join("zone").join("zm_zod.ff"), &big).unwrap();
    fs::write(f.steam_server.join("zone").join("core_common.ff"), &big).unwrap();
    let env = env_of(&f, Settings::default());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let zone = env.zone_dir();
    fs::write(zone.join(CUSTOM_CFG_NAME), "set my_setting \"1\"\n").unwrap();

    // What a power cut right after the copy leaves behind: right sizes, no content.
    let zero = |p: &Path| fs::write(p, vec![0u8; fs::metadata(p).unwrap().len() as usize]).unwrap();
    zero(&zone.join("zm_zod.ff"));
    zero(&zone.join("core_common.ff"));
    zero(&env.client_exe());
    // A log the server wrote must survive the repair.
    fs::write(env.server_dir.join("games_mp.log"), b"server wrote this").unwrap();
    fs::write(f.steam_server.join("games_mp.log"), b"old log from steam").unwrap();

    // The checklist says so, and start refuses instead of hanging at "loading".
    let all = checks(&env);
    assert!(
        all.iter().any(|c| c.name == "Zombies files"
            && c.state == CheckState::Missing
            && c.detail.contains("boiii.exe")),
        "{}",
        format_checks(&all)
    );
    let e = start(&env, &|_| {}).unwrap_err().to_string();
    assert!(e.contains("damaged") && e.contains("zm_zod.ff") && e.contains("Repair"), "{e}");

    // A normal setup already fixes what it can see cheaply: zeroed Zombies files and the client.
    run_setup(&env, no_download(), &|_| {}).unwrap();
    assert_eq!(fs::read(zone.join("zm_zod.ff")).unwrap(), big);
    assert_eq!(fs::read(env.client_exe()).unwrap(), exe);
    // ...but not a damaged file of the server itself: that takes the full comparison.
    assert!(fsutil::looks_zeroed(&zone.join("core_common.ff")));

    let lines = RefCell::new(Vec::<String>::new());
    run_setup(&env, SetupOptions { download_client: false, repair: true }, &|l| {
        lines.borrow_mut().push(l.to_string())
    })
    .unwrap();
    assert_eq!(fs::read(zone.join("core_common.ff")).unwrap(), big);
    assert!(lines.borrow().iter().any(|l| l.contains("1 damaged file replaced")), "{:?}", lines.borrow());
    assert_eq!(fs::read(env.server_dir.join("games_mp.log")).unwrap(), b"server wrote this");
    assert_eq!(fs::read_to_string(zone.join(CUSTOM_CFG_NAME)).unwrap(), "set my_setting \"1\"\n");
    assert!(damaged_files(&env, None).is_empty());

    // A wiped custom config is replaced by the default one.
    zero(&zone.join(CUSTOM_CFG_NAME));
    run_setup(&env, no_download(), &|_| {}).unwrap();
    assert!(fs::read_to_string(zone.join(CUSTOM_CFG_NAME))
        .unwrap()
        .starts_with("// Your own server settings"));
}

#[test]
fn a_saved_game_is_continued_on_its_map_and_the_rotation_stays() {
    let f = fake(true, true, true);
    for map in ["zm_moon", "zm_tomb"] {
        fs::write(f.game.join("zone").join(format!("{map}.ff")), map).unwrap();
    }
    add_workshop(&f, "77", "map", "zm_town", "Town");
    let saved_on = |map: &str| {
        let env = env_of(&f, plain());
        fs::create_dir_all(crate::saves::dir(&env.server_dir)).unwrap();
        fs::write(crate::saves::file(&env.server_dir, "1"), format!("BSMSAVE;1\nmap;{map}\nround;9\n"))
            .unwrap();
    };
    let maps = |slot: &str, rotation: &[&str]| {
        let rotation: Vec<String> = rotation.iter().map(|m| m.to_string()).collect();
        let env = env_of(&f, Settings { continue_save: slot.into(), rotation, ..plain() });
        let sel = prepare_content(&env, &|_| {}).unwrap();
        sel.all_maps().map(|m| m.name.clone()).collect::<Vec<_>>().join(" ")
    };
    run_setup(&env_of(&f, plain()), no_download(), &|_| {}).unwrap();

    // The game changes between its own maps, and goes on after that of the save.
    let own = ["zm_zod", "zm_moon", "zm_tomb"];
    saved_on("zm_moon");
    assert_eq!(maps("1", &own), "zm_moon zm_tomb zm_zod");
    assert_eq!(maps("", &own), "zm_zod zm_moon zm_tomb", "only for that start");
    assert_eq!(maps("2", &own), "zm_zod zm_moon zm_tomb", "no such save");
    assert_eq!(maps("1", &["zm_zod", "zm_tomb"]), "zm_moon zm_zod zm_tomb");
    assert_eq!(maps("1", &[]), "zm_moon");
    // With a Workshop map this program changes the map, and counts on from there.
    let mixed = ["zm_zod", "zm_town", "zm_moon", "zm_town"];
    saved_on("zm_town");
    let env = env_of(&f, plain());
    set_rotation_index(&env, 3).unwrap();
    assert_eq!((maps("1", &mixed).as_str(), rotation_index(&env)), ("zm_town", 3));
    set_rotation_index(&env, 0).unwrap();
    assert_eq!((maps("1", &mixed).as_str(), rotation_index(&env)), ("zm_town", 1));
    // Not one of the rotation: the map that is due keeps its turn.
    saved_on("zm_tomb");
    assert_eq!((maps("1", &mixed).as_str(), rotation_index(&env)), ("zm_tomb", 1));
    saved_on("zm_town");
    assert_eq!(maps("1", &own), "zm_town");
}

#[test]
fn a_damaged_map_is_noticed_where_the_server_reads_it() {
    let f = fake(true, true, true);
    let steam = add_workshop(&f, "77", "map", "zm_town", "Town");
    let env = env_of(&f, Settings { map: "zm_town".into(), ..plain() });
    // The user's own link, to a place outside Steam.
    let own = f.data.join("my maps").join("zm_town");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("zm_town.ff"), [0u8; 100]).unwrap();
    fsutil::make_junction(&own, &env.server_dir.join(r"usermaps\77\zone")).unwrap();
    let error = run_setup(&env, no_download(), &|_| {}).unwrap_err().to_string();
    assert!(error.contains("zm_town.ff") && error.contains("damaged"), "{error}");
    assert_eq!(fs::read(steam.join("zm_town.ff")).unwrap(), b"ff");
}

#[test]
fn own_settings_in_utf_16_are_kept_and_told() {
    let f = fake(true, true, true);
    let env = env_of(&f, plain());
    let own = env.zone_dir().join(CUSTOM_CFG_NAME);
    let told = || checks(&env).iter().any(|c| c.name == "Your own settings");
    let wide = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    run_setup(&env, no_download(), &|_| {}).unwrap();
    assert!(!told());

    // A line added with ">>" in Windows PowerShell, and all of it from Notepad.
    let added = [b"set a \"1\"\r\n".to_vec(), wide("set b \"2\"\r\n")].concat();
    let whole = [b"\xFF\xFE".to_vec(), wide("set a \"1\"\r\n")].concat();
    for text in [added, whole] {
        fs::write(&own, &text).unwrap();
        let lines = RefCell::new(Vec::<String>::new());
        write_config(&env, &official("zm_zod"), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
        assert_eq!(fs::read(&own).unwrap(), text);
        assert!(lines.borrow().iter().any(|l| l.contains("UTF-8")), "{:?}", lines.borrow());
        assert!(told());
    }
}

#[test]
fn the_old_lobby_script_goes_when_boiii_has_its_own() {
    let f = fake(true, true, true);
    let env = env_of(&f, plain());
    let old = env.server_dir.join(LOBBY_SCRIPT_REL);
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    let zeros = vec![0u8; 40];
    // One of the user's stays.
    fs::write(&old, "-- mine").unwrap();
    fetch_boiii_files(&env, &|_| {}).unwrap();
    assert_eq!(fs::read(&old).unwrap(), b"-- mine");
    assert!(!is_old_lobby_script(b"-- mine"));
    // What a power cut left of ours goes, and its folders with it.
    fs::write(&old, &zeros).unwrap();
    fetch_boiii_files(&env, &|_| {}).unwrap();
    assert!(!old.exists() && !env.server_dir.join("boiii").join("lobby_scripts").exists());
}

#[test]
fn full_setup_on_a_fresh_data_folder() {
    let f = fake(true, true, true);
    let env = env_of(&f, plain());
    assert_eq!(env.game_dir.as_ref(), Some(&f.game));
    assert_eq!(env.steam_server_dir.as_ref(), Some(&f.steam_server));
    assert_eq!(env.server_dir, f.data.join("server").join("UnrankedServer"));
    assert!(checks(&env).iter().any(|c| c.name == "Server files" && c.state == CheckState::Todo));

    let lines = RefCell::new(Vec::<String>::new());
    run_setup(&env, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();

    let s = &env.server_dir;
    assert!(s.join(SERVER_EXE).is_file());
    assert_eq!(fs::read(s.join(CLIENT_EXE)).unwrap(), b"MZ client");
    // Workshop link recreated, content not duplicated.
    let link = s.join("usermaps").join("42").join("zone");
    assert!(fsutil::is_reparse_point(&link));
    assert!(link.join("big_map.ff").is_file());
    // Only zombies files came from the game.
    let zone = s.join("zone");
    for f in ["zm_patch.ff", "zm_common.fd", "zm_zod.ff", "en_zm_zod.ff", "zm_zod_patch.fd", "core_common.ff"]
    {
        assert!(zone.join(f).is_file(), "{f}");
    }
    for f in ["mp_common.ff", "core_patch.ff", "cp_common.fd", "readme.txt"] {
        assert!(!zone.join(f).exists(), "{f} must not be copied");
    }
    assert!(fsutil::is_reparse_point(&zone.join("snd")));
    // The game was moved since: a link to its old sound folder is made again.
    let gone = f.data.join("old game snd");
    fs::create_dir_all(&gone).unwrap();
    fs::remove_dir(zone.join("snd")).unwrap();
    fsutil::make_junction(&gone, &zone.join("snd")).unwrap();
    fs::remove_dir(&gone).unwrap();
    assert!(fsutil::is_dangling_link(&zone.join("snd")));
    run_setup(&env, no_download(), &|_| {}).unwrap();
    assert_eq!(
        norm(&fsutil::link_target(&zone.join("snd")).unwrap()),
        norm(&f.game.join("zone").join("snd"))
    );
    assert!(zone.join("snd").join("zm.sabs").is_file());
    // Config.
    let cfg = fs::read_to_string(zone.join(CFG_NAME)).unwrap();
    assert!(cfg.contains("set sv_maprotation \"gametype zclassic map zm_zod\""));
    assert!(cfg.contains("set g_password \"\""));
    assert!(zone.join(CUSTOM_CFG_NAME).is_file());
    assert!(
        checks(&env).iter().all(|c| c.state == CheckState::Ok || c.state == CheckState::Info),
        "{}",
        format_checks(&checks(&env))
    );
    assert_eq!(env.content().maps.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["zm_zod"]);
    // A normal game: no script of ours, no workshop id.
    assert!(!s.join(LOBBY_SCRIPT_REL).exists(), "BOIII brings its own");
    assert!(!s.join(MENU_SCRIPT_REL).exists());
    assert!(cfg.contains("set workshop_id \"\"") && cfg.contains("set bsm_menu \"0\""));

    // Running it again changes nothing and does not fail; custom cfg survives.
    fs::write(zone.join(CUSTOM_CFG_NAME), "set x \"1\"\n").unwrap();
    lines.borrow_mut().clear();
    run_setup(&env, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert!(lines.borrow().iter().any(|l| l.contains("0 copied")));
    assert_eq!(fs::read_to_string(zone.join(CUSTOM_CFG_NAME)).unwrap(), "set x \"1\"\n");
}

#[test]
fn no_paths_from_the_build_machine_are_used() {
    // Everything the setup touched must live inside the fake PC.
    let f = fake(true, true, true);
    let env = env_of(&f, Settings::default());
    let lines = RefCell::new(Vec::<String>::new());
    run_setup(&env, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    let root = norm(f._tmp.path());
    for p in [
        &env.server_dir,
        env.game_dir.as_ref().unwrap(),
        env.steam_server_dir.as_ref().unwrap(),
        &env.cfg_path(),
    ] {
        assert!(norm(p).starts_with(&root), "{} is outside the test folder", p.display());
    }
    let cfg = fs::read_to_string(env.cfg_path()).unwrap();
    assert!(!cfg.contains(":\\"), "config must not contain absolute paths");
    let sel = content::select(&env.content(), "zm_zod", "").unwrap();
    assert!(!launch_arguments(&env.settings, &sel).contains(":\\"));
}

fn add_workshop(f: &Fake, id: &str, kind: &str, folder: &str, title: &str) -> PathBuf {
    let dir = f.libs[0].join("steamapps").join("workshop").join("content").join("311210").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("workshop.json"),
        format!(r#"{{"FolderName":"{folder}","PublisherID":"{id}","Title":"{title}","Type":"{kind}"}}"#),
    )
    .unwrap();
    let ff = if kind == "mod" { "core_mod.ff".to_string() } else { format!("{folder}.ff") };
    fs::write(dir.join(ff), b"ff").unwrap();
    dir
}

#[test]
fn workshop_map_mod_and_menu_are_set_up_and_removed_again() {
    let f = fake(true, true, true);
    let town = add_workshop(&f, "1624257987", "map", "zm_town", "TOWN REIMAGINED");
    add_workshop(&f, "2631943123", "mod", "all_around_enhancement", "^1[ZM] ^3All-around Enhancement");
    let mut s = Settings {
        map: "zm_town".into(),
        mod_id: "2631943123".into(),
        menu: true,
        menu_players: " Ali , BOB ".into(),
        god_all: true,
        start_points: 30000,
        ..Default::default()
    };
    s.sanitize();
    let env = env_of(&f, s.clone());

    let lines = RefCell::new(Vec::<String>::new());
    run_setup(&env, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    let srv = &env.server_dir;

    // Both workshop items are linked, not copied.
    let map_link = srv.join("usermaps").join("1624257987").join("zone");
    let mod_link = srv.join("mods").join("2631943123").join("zone");
    assert!(fsutil::is_reparse_point(&map_link) && fsutil::is_reparse_point(&mod_link));
    assert_eq!(norm(&fsutil::link_target(&map_link).unwrap()), norm(&town));
    assert!(map_link.join("zm_town.ff").is_file());

    let cfg = fs::read_to_string(env.cfg_path()).unwrap();
    for line in [
        "set sv_maprotation \"gametype zclassic map zm_town\"",
        "set workshop_id \"2631943123\"",
        "set bsm_menu \"1\"",
        "set bsm_menu_players \"ali,bob\"",
        "set bsm_god \"1\"",
        "set bsm_ammo \"0\"",
        "set bsm_start_points \"30000\"",
        "set bsm_start_perks \"0\"",
    ] {
        assert!(cfg.contains(line), "missing: {line}\n{cfg}");
    }
    assert_eq!(fs::read_to_string(srv.join(MENU_SCRIPT_REL)).unwrap(), MENU_SCRIPT);
    let all = checks(&env);
    assert!(
        all.iter().any(|c| c.name == "Selected"
            && c.state == CheckState::Ok
            && c.detail.contains("zm_town")
            && c.detail.contains("All-around")),
        "{}",
        format_checks(&all)
    );
    assert!(all.iter().any(|c| c.name == "Extras"
        && c.detail.contains("menu for ali,bob")
        && c.detail.contains("god mode")));

    // Workshop map without a mod: fs_game "usermaps", the map's own id.
    let mut s2 = s.clone();
    s2.mod_id.clear();
    let sel = content::select(&env_of(&f, s2.clone()).content(), "zm_town", "").unwrap();
    assert_eq!(
        launch_arguments(&s2, &sel),
        "-dedicated -headless -noconsole -mitigatepacketspam +set fs_game \"usermaps\" \
         +set net_port \"27017\" +set logfile 2 +exec servermaker_zm.cfg"
    );
    assert_eq!(sel.workshop_id(), "1624257987");

    // Everything switched off again: the menu script goes away, a user's lobby script stays.
    fs::create_dir_all(srv.join(LOBBY_SCRIPT_REL).parent().unwrap()).unwrap();
    fs::write(srv.join(LOBBY_SCRIPT_REL), "-- edited by the user").unwrap();
    let env_off = env_of(&f, plain());
    run_setup(&env_off, no_download(), &|_| {}).unwrap();
    assert!(!srv.join(MENU_SCRIPT_REL).exists());
    assert_eq!(fs::read_to_string(srv.join(LOBBY_SCRIPT_REL)).unwrap(), "-- edited by the user");
    let cfg = fs::read_to_string(env_off.cfg_path()).unwrap();
    assert!(
        cfg.contains("set workshop_id \"\"")
            && cfg.contains("set bsm_menu \"0\"")
            && cfg.contains("map zm_zod\"")
    );

    // A rotation with a workshop map: one map at a time, switched by this tool.
    let mut r = plain();
    r.rotation = vec!["zm_zod".into(), "zm_town".into()];
    r.sanitize();
    let env_r = env_of(&f, r);
    let lines = RefCell::new(Vec::<String>::new());
    run_setup(&env_r, no_download(), &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    let cfg = fs::read_to_string(env_r.cfg_path()).unwrap();
    assert!(
        cfg.contains("set sv_maprotation \"gametype zclassic map zm_zod\"\n")
            && !cfg.contains("sv_maprotationcurrent"),
        "{cfg}"
    );
    assert!(lines.borrow().iter().any(|l| l.contains("Map 1 of 2")));
    // The scoreboard is off, but the script must still report the end of each
    // game: that is when this tool changes the map.
    assert!(srv.join(MENU_SCRIPT_REL).is_file(), "the game-over report needs the script");
    assert!(cfg.contains("set bsm_scoreboard \"1\""), "{cfg}");
    set_rotation_index(&env_r, 1).unwrap();
    run_setup(&env_r, no_download(), &|_| {}).unwrap();
    let cfg = fs::read_to_string(env_r.cfg_path()).unwrap();
    assert!(
        cfg.contains("set sv_maprotation \"gametype zclassic map zm_town\"\n")
            && cfg.contains("set workshop_id \"1624257987\""),
        "{cfg}"
    );
    set_rotation_index(&env_r, 2).unwrap();
    run_setup(&env_r, no_download(), &|_| {}).unwrap();
    assert!(fs::read_to_string(env_r.cfg_path()).unwrap().contains("map zm_zod\""), "wraps around");
    // Official maps only: the game rotates by itself.
    let official_only =
        content::select_list(&env_r.content(), &["zm_zod".to_string(), "zm_zod".to_string()], "").unwrap();
    assert!(!tool_rotates(&official_only));
    assert_eq!(official_only.rotation_rest().as_deref(), Some("gametype zclassic map zm_zod"));

    // A mod that is not installed is refused with the list of installed ones.
    let s3 = Settings { mod_id: "999".into(), ..Default::default() };
    let e = run_setup(&env_of(&f, s3), no_download(), &|_| {}).unwrap_err().to_string();
    assert!(e.contains("999") && e.contains("2631943123"), "{e}");
}

#[test]
fn big_logs_of_the_game_are_put_aside_at_a_start() {
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings { server_dir: Some(tmp.path().join("server")), ..Default::default() };
    let env = Env::new(settings, tmp.path().join("data"), Vec::new());
    let log = crate::scores::log_file(&env.server_dir);
    let folder = log.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    let games = format!("BSM_GAME;5;zm_zod;9;0\n{}", "noise\n".repeat(500));
    fs::write(&log, &games).unwrap();
    fs::write(folder.join("games_zm.log.old"), "the one before").unwrap();
    fs::write(folder.join("console.log"), "small").unwrap();
    fs::write(folder.join("save.txt"), &games).unwrap();
    put_big_logs_aside(&env, 1000);
    assert!(!log.exists());
    assert_eq!(fs::read_to_string(folder.join("games_zm.log.old")).unwrap(), games);
    assert!(folder.join("console.log").exists() && folder.join("save.txt").exists());
    assert_eq!(crate::scores::load(&env.data_dir).len(), 1, "its games are on the scoreboard");
}

#[test]
fn only_the_newest_server_logs_are_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    // 9 and 10 digit stamps: sorted by number, not by text.
    for stamp in [999_999_999u64, 1_700_000_000, 1_700_000_100, 1_700_000_050] {
        fs::write(dir.join(format!("server-{stamp}.log")), b"x").unwrap();
    }
    for other in ["notes.txt", "server-abc.log", "server-1.txt"] {
        fs::write(dir.join(other), b"keep").unwrap();
    }
    fs::create_dir(dir.join("server-5.log")).unwrap();
    prune_server_logs(dir, 2);
    let mut left: Vec<String> =
        fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    left.sort();
    assert_eq!(
        left,
        vec![
            "notes.txt",
            "server-1.txt",
            "server-1700000050.log",
            "server-1700000100.log",
            "server-5.log",
            "server-abc.log"
        ]
    );
    prune_server_logs(&dir.join("missing"), 2);
}

#[test]
fn the_remote_console_is_never_open_to_everybody() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings::default());
    let selection = official("zm_zod");
    let quiet = |_: &str| {};
    // What the server ends up with: later lines win, and the user's file is read in between.
    let result = |env: &Env| {
        let text = fs::read_to_string(env.cfg_path()).unwrap();
        let (_, after_own) = text.split_once(&format!("exec {CUSTOM_CFG_NAME}")).unwrap();
        crate::rcon::password_in(after_own).unwrap()
    };
    let first = write_config(&env, &selection, &quiet).unwrap();
    assert_eq!((first.len(), result(&env)), (32, first.clone()));
    assert_ne!(write_config(&env, &selection, &quiet).unwrap(), first, "a new one at every start");

    let own = env.zone_dir().join(CUSTOM_CFG_NAME);
    fs::write(&own, "set rcon_password \"\"\n").unwrap();
    assert_eq!(write_config(&env, &selection, &quiet).unwrap().len(), 32);
    fs::write(&own, "set rcon_password \"mytool\"\n").unwrap();
    assert_eq!(
        (write_config(&env, &selection, &quiet).unwrap(), result(&env)),
        ("mytool".into(), "mytool".into())
    );
    assert!(config_text(&env.settings, &selection, "", false).is_err());
}

#[test]
fn only_a_public_server_is_in_the_server_list() {
    let f = fake(true, true, true);
    let mut env = env_of(&f, plain());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let selection = official("zm_zod");
    let config = |env: &Env| {
        write_config(env, &selection, &|_| {}).unwrap();
        fs::read_to_string(env.cfg_path()).unwrap()
    };
    let (silent, announced) = ("set sv_lanonly \"1\"", "set sv_lanonly \"0\"");
    assert!(config(&env).contains(silent), "it was only started");
    let public = |address: &str| {
        fs::create_dir_all(&env.data_dir).unwrap();
        let open = format!("{{\"open\":{{\"address\":\"{address}\",\"port\":27017,\"mapping\":null}}}}");
        fs::write(env.data_dir.join("public.json"), open).unwrap();
    };
    public("51.235.8.110:27017");
    assert!(config(&env).contains(announced));
    // Told while it runs: the config follows, for a BOIII that updates itself.
    let run = |announced| RunInfo {
        pid: 0,
        created: 1,
        exe: env.client_exe(),
        port: 27017,
        map: "zm_zod".into(),
        log: PathBuf::new(),
        console_password: String::new(),
        announced,
        mended: None,
    };
    save_run(&env, &run(true)).unwrap();
    note_announced(&env, false).unwrap();
    assert!(!load_run(&env).unwrap().announced);
    assert!(fs::read_to_string(env.cfg_path()).unwrap().contains(silent));
    // One that an older version started said nothing about it, and was announced.
    let old = serde_json::to_string(&run(false)).unwrap().replace(",\"announced\":false", "");
    fs::write(env.run_file(), old).unwrap();
    assert!(load_run(&env).unwrap().announced);

    // The list would show the address at home.
    public("name.joinmc.link:12345");
    assert!(config(&env).contains(silent));
    public("51.235.8.110:27017");
    env.settings.listed = false;
    assert!(config(&env).contains(silent), "switched off");
}

#[test]
fn a_rotation_skips_maps_that_do_not_start() {
    let tried = RefCell::new(Vec::new());
    let start = |good: &'static [usize]| {
        let tried = &tried;
        move |index: usize| {
            tried.borrow_mut().push(index);
            good.contains(&index).then_some(()).ok_or(Error::other("damaged"))
        }
    };
    first_that_starts(1, 4, &|_| {}, start(&[1, 2])).unwrap();
    assert_eq!(tried.take(), [2]);
    first_that_starts(1, 4, &|_| {}, start(&[0])).unwrap();
    assert_eq!(tried.take(), [2, 3, 0]);
    // Even the map that was just played is better than no server.
    first_that_starts(1, 4, &|_| {}, start(&[1])).unwrap();
    assert_eq!(tried.take(), [2, 3, 0, 1]);
    let lines = RefCell::new(0);
    let error = first_that_starts(0, 2, &|_| *lines.borrow_mut() += 1, start(&[])).unwrap_err();
    assert_eq!((error.to_string().as_str(), lines.take(), tried.take().len()), ("damaged", 2, 2));
}

#[test]
fn a_crashed_game_goes_on_only_from_its_own_autosave() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings { autosave: true, scoreboard: true, ..Settings::default() });
    let slot = crate::saves::file(&env.server_dir, "auto");
    fs::create_dir_all(slot.parent().unwrap()).unwrap();
    fs::write(&slot, "BSMSAVE;1\nmap;zm_zod\nround;12\n").unwrap();
    let saved_at = |seconds: u64| {
        let time = UNIX_EPOCH + Duration::from_secs(seconds);
        fs::File::options().write(true).open(&slot).unwrap().set_modified(time).unwrap();
    };
    assert_eq!(autosave_of_this_game(&env), None, "nothing is known about the game");

    remember_last_game(&env).unwrap(); // the server starts, or a game ends
    let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    saved_at(now - 60);
    assert_eq!(autosave_of_this_game(&env), None, "from the game before");
    saved_at(now + 60);
    assert_eq!(autosave_of_this_game(&env).map(|s| s.round), Some(12));

    let off = env_of(&f, Settings { autosave: false, scoreboard: true, ..Settings::default() });
    assert_eq!(autosave_of_this_game(&off), None);
}

#[test]
fn a_server_stopped_on_purpose_is_not_restarted() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings::default());
    let run = RunInfo {
        pid: 0,
        created: 1,
        exe: env.client_exe(),
        port: 27017,
        map: "zm_zod".into(),
        log: PathBuf::new(),
        console_password: String::new(),
        announced: false,
        mended: None,
    };
    // The note is gone: stopped on purpose.
    assert!(!restart_crashed(&env, &run, false, &|_| {}).unwrap());
    // Another server was started since.
    fs::create_dir_all(&env.data_dir).unwrap();
    let newer = RunInfo { created: 2, ..run.clone() };
    fs::write(env.run_file(), serde_json::to_string(&newer).unwrap()).unwrap();
    assert!(!restart_crashed(&env, &run, false, &|_| {}).unwrap());
}

#[test]
fn a_crash_is_known_until_somebody_has_read_about_it() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings::default());
    let run = |created, mended| RunInfo {
        pid: 0,
        created,
        exe: env.client_exe(),
        port: 27017,
        map: "zm_zod".into(),
        log: PathBuf::new(),
        console_password: String::new(),
        announced: false,
        mended,
    };
    fs::create_dir_all(&env.data_dir).unwrap();
    let mended = || load_run(&env).unwrap().mended;

    // It is still the one that crashed: nothing has been started.
    save_run(&env, &run(1, None)).unwrap();
    lifecycle::note_mended(&env, &run(1, None), false).unwrap();
    assert_eq!(mended(), None);
    let written = fs::read_to_string(env.run_file()).unwrap();
    assert!(!written.contains("mended"), "as older versions write it: {written}");

    save_run(&env, &run(2, None)).unwrap();
    lifecycle::note_mended(&env, &run(1, None), false).unwrap();
    let once = mended().unwrap();
    assert!((once.times, once.frozen) == (1, false) && once.at > 1_700_000_000);
    let said = once.explain();
    assert!(said.contains("stopped unexpectedly and was started again at "), "{said}");

    // Again, before anybody looked.
    save_run(&env, &run(3, None)).unwrap();
    lifecycle::note_mended(&env, &run(2, Some(once)), true).unwrap();
    assert_eq!(mended().unwrap().times, 2);
    assert!(mended().unwrap().explain().contains("crashed 2 times"));
    note_announced(&env, true).unwrap_err(); // there is no config here
    assert_eq!(mended().unwrap().times, 2, "other notes leave it alone");

    mended_is_read(&env).unwrap();
    assert_eq!((mended(), load_run(&env).unwrap().created), (None, 3));

    // Stopped: a late note does not bring it back.
    fs::remove_file(env.run_file()).unwrap();
    mended_is_read(&env).unwrap();
    note_announced(&env, false).unwrap();
    lifecycle::note_mended(&env, &run(3, None), false).unwrap();
    assert!(load_run(&env).is_none());
}

#[test]
fn a_map_change_that_fails_is_tried_again() {
    let f = fake(true, true, true);
    add_workshop(&f, "1624257987", "map", "zm_town", "TOWN REIMAGINED");
    // One that is gone does not count.
    let rotation = vec!["zm_zod".into(), "zm_gone".into(), "zm_town".into()];
    let settings = Settings { rotation, ..plain() };
    let env = env_of(&f, settings);
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let run = RunInfo {
        pid: 0,
        created: 1,
        exe: env.client_exe(),
        port: 27017,
        map: "zm_zod".into(),
        log: PathBuf::new(),
        console_password: String::new(),
        announced: false,
        mended: None,
    };
    save_run(&env, &run).unwrap();
    let lines = RefCell::new(Vec::<String>::new());
    let log = |l: &str| lines.borrow_mut().push(l.to_string());
    let tried = |what: &str| lines.borrow().iter().filter(|l| l.contains(what)).count();

    // The program of the stand-in server is no program, so no map starts.
    assert!(next_map(&env, &log).is_err());
    assert_eq!(tried("zm_gone of the rotation is not on this PC"), 2);
    assert!(format_checks(&checks(&env)).contains("(without zm_gone: not on this PC any more)"));
    assert_eq!((tried("Map 1 of 2"), tried("Map 2 of 2")), (1, 1));
    assert_eq!(load_run(&env).as_ref(), Some(&run), "it does not count as stopped on purpose");

    // The first try is the same map again, the next one goes through the others.
    lines.borrow_mut().clear();
    assert!(restart_crashed(&env, &run, false, &log).is_err());
    assert_eq!((tried("Map 1 of 2"), tried("Map 2 of 2")), (1, 0));
    assert!(restart_crashed(&env, &run, true, &log).is_err());
    assert_eq!((tried("Map 1 of 2"), tried("Map 2 of 2")), (2, 1));
    assert_eq!(load_run(&env).as_ref(), Some(&run));

    // Stopped on purpose: nothing is tried any more.
    stop(&env, &log).unwrap();
    assert!(!restart_crashed(&env, &run, true, &log).unwrap());
}

#[test]
fn each_finished_game_is_reported_once_for_the_rotation() {
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings { server_dir: Some(tmp.path().join("server")), ..plain() };
    let env = Env::new(settings, tmp.path().join("data"), Vec::new());
    let log = crate::scores::log_file(&env.server_dir);
    fs::create_dir_all(log.parent().unwrap()).unwrap();

    // An older version started the server: what is in the log is taken as seen.
    fs::write(&log, "BSM_GAME;1;zm_zod;5;1\n").unwrap();
    assert!(!game_ended(&env), "an old game never counts as new");
    fs::write(&log, "BSM_GAME;1;zm_zod;5;1\nBSM_GAME;2;zm_town;9;1\n").unwrap();
    assert!(game_ended(&env));
    assert!(!game_ended(&env), "reported once");

    // A start notes the games already over, whatever the scoreboard does.
    fs::write(&log, "BSM_GAME;1;zm_zod;5;1\nBSM_GAME;2;zm_town;9;1\nBSM_GAME;3;zm_zod;2;1\n").unwrap();
    remember_last_game(&env).unwrap();
    assert!(!game_ended(&env));
    fs::write(&log, "").unwrap();
    assert!(!game_ended(&env), "an emptied log is not a finished game");
    fs::write(&log, "BSM_GAME;4;zm_town;3;1\n").unwrap();
    assert!(game_ended(&env));
}

#[test]
fn menu_script_is_complete_and_matches_the_config() {
    // Every dvar the config writes is read by the script, and the other way round.
    for dvar in [
        "bsm_menu",
        "bsm_menu_players",
        "bsm_god",
        "bsm_ammo",
        "bsm_start_points",
        "bsm_start_perks",
        "bsm_instakill",
        "bsm_double_points",
        "bsm_keep_perks",
        "bsm_scoreboard",
        "bsm_autosave",
        "bsm_autoload",
    ] {
        assert!(MENU_SCRIPT.contains(&format!("(\"{dvar}\")")), "script does not read {dvar}");
        let s = Settings { menu: true, ..Default::default() };
        assert!(
            config_text(&s, &official("zm_zod"), "pw", false).unwrap().contains(&format!("set {dvar} ")),
            "config does not set {dvar}"
        );
    }
    // Every action and every menu that an entry names is handled.
    let handled = |name: &str| MENU_SCRIPT.contains(&format!("case \"{name}\":"));
    let mut entries = 0;
    for line in MENU_SCRIPT.lines().filter(|l| l.contains("self bsm_add(")) {
        // bsm_add(label, "action", argument) with a hint after it or without.
        let arguments = arguments_of(line.split_once("bsm_add(").unwrap().1);
        assert!(matches!(arguments.len(), 3 | 4), "{line}");
        let action = arguments[1].trim_matches('"');
        // Some lead to another page or do nothing; those are asked for by name.
        let asked = MENU_SCRIPT.contains(&format!("action == \"{action}\""));
        assert!(asked || handled(action), "menu action {action} has no handler");
        if action == "menu" {
            let menu = arguments[2].trim_matches('"');
            assert!(handled(menu), "menu {menu} is not built");
        }
        // The hint line has no room for more.
        assert!(arguments.get(3).is_none_or(|hint| hint.len() <= 52), "{line}");
        entries += 1;
    }
    assert!(entries > 120, "expected a full menu, found {entries} entries");
}

/// The arguments of a call in a game script, from behind its opening parenthesis.
fn arguments_of(call: &str) -> Vec<String> {
    let mut arguments = vec![String::new()];
    let (mut depth, mut quoted) = (0, false);
    for c in call.chars() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted && depth == 0 => break,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                arguments.push(String::new());
                continue;
            }
            _ => {}
        }
        arguments.last_mut().unwrap().push(c);
    }
    arguments.iter().map(|a| a.trim().to_string()).collect()
}

/// BOIII refuses a script with a mistake in it, and nobody on the server sees why.
#[test]
fn our_scripts_are_well_formed() {
    // These two only bring functions that take the place of others.
    let only_functions = ["players_maps", "players_temple"];
    for (script, loaded) in [
        (MENU_SCRIPT, "bsm_loaded"),
        (RULES_SCRIPT, "bsm_loaded_rules"),
        (PLAYERS_SCRIPT, "bsm_loaded_players"),
        (PLAYERS_MAPS_SCRIPT, only_functions[0]),
        (PLAYERS_TEMPLE_SCRIPT, only_functions[1]),
    ] {
        assert!(script.is_ascii());
        let starts = !only_functions.contains(&loaded);
        assert_eq!(script.contains(&format!("SetDvar(\"{loaded}\"")), starts, "{loaded}");
        assert_eq!(script.matches("autoexec function ").count(), usize::from(starts), "{loaded}");
        let mut open = Vec::new();
        for (number, line) in script.lines().enumerate() {
            let (mut quoted, mut last) = (false, ' ');
            for c in line.chars() {
                match c {
                    '"' => quoted = !quoted,
                    '/' if !quoted && last == '/' => break,
                    '(' | '{' | '[' if !quoted => open.push(c),
                    ')' | '}' | ']' if !quoted => {
                        let expected = match c {
                            ')' => '(',
                            '}' => '{',
                            _ => '[',
                        };
                        assert_eq!(open.pop(), Some(expected), "{loaded}, line {}: {line}", number + 1);
                    }
                    _ => {}
                }
                last = c;
            }
            assert!(!quoted, "{loaded}, line {}: a text does not end", number + 1);
        }
        assert!(open.is_empty(), "{loaded}: something is not closed");
    }
}

/// The body of a function in one of our scripts.
fn function_of<'a>(script: &'a str, name: &str) -> &'a str {
    let start = script.find(&format!("\n{name}(")).unwrap_or_else(|| panic!("no function {name}"));
    let rest = &script[start..];
    &rest[..rest.find("\n}").expect("a function ends")]
}

/// `parts` occur in `text` one after another.
fn in_order(text: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = text[from..].find(part).unwrap_or_else(|| panic!("not there or too early: {part}\n{text}"));
        from += at + part.len();
    }
}

/// The dvar stays set in the running server, so every later game would jump
/// back to the saved round.
#[test]
fn a_saved_game_is_loaded_only_once() {
    let load = function_of(MENU_SCRIPT, "bsm_autoload");
    in_order(load, &["bsm_ready_for_save", "SetDvar(\"bsm_autoload\", \"\");", "bsm_load_game(slot"]);
    // The rules ask for it before it can be gone: at once, not in a thread that waits.
    let main = &RULES_SCRIPT[RULES_SCRIPT.find("autoexec function main()").unwrap()..];
    let main = &main[..main.find("\n}").unwrap()];
    in_order(main, &["GetDvarString(\"bsm_autoload\")", "level thread bsm_prepare();"]);
    assert_eq!(RULES_SCRIPT.matches("(\"bsm_autoload\"").count(), 1);
}

/// Settings with every switch on and every text filled in.
fn everything_on() -> Settings {
    fn switch_on(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Bool(on) => *on = true,
            serde_json::Value::Object(all) => all.values_mut().for_each(switch_on),
            _ => {}
        }
    }
    let mut all = serde_json::to_value(plain()).unwrap();
    switch_on(&mut all);
    let mut s: Settings = serde_json::from_value(all).unwrap();
    s.welcome_text = "From the In-game page".into();
    s.messages = vec!["Be nice".into()];
    s.rules.welcome = "From the rules".into();
    s
}

/// Names and values of all `set` lines.
fn dvars_of(s: &Settings) -> Vec<(String, String)> {
    let cfg = config_text(s, &official("zm_zod"), "pw", true).unwrap();
    let sets = cfg.lines().filter_map(|l| l.strip_prefix("set ")?.split_once(' '));
    sets.map(|(name, value)| (name.to_lowercase(), value.trim_matches('"').to_string())).collect()
}

/// The second line would win, and what the first one said is lost.
#[test]
fn no_dvar_is_written_twice_into_the_config() {
    for s in [plain(), everything_on()] {
        let mut names: Vec<String> = dvars_of(&s).into_iter().map(|(name, _)| name).collect();
        assert!(names.len() > 50);
        names.sort();
        for pair in names.windows(2) {
            assert_ne!(pair[0], pair[1], "written twice");
        }
    }
}

#[test]
fn the_two_welcome_texts_do_not_replace_each_other() {
    for (page, rules) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut s = everything_on();
        s.welcome_on = page;
        if !rules {
            s.rules.welcome.clear();
        }
        let dvars = dvars_of(&s);
        // The last line counts.
        let value = |name: &str| dvars.iter().rfind(|(n, _)| n == name).unwrap().1.as_str();
        assert_eq!(value("bsm_welcome"), if page { "From the In-game page" } else { "" });
        assert_eq!(value("bsm_rules_welcome"), if rules { "From the rules" } else { "" });
    }
    assert!(HUD_SCRIPT.contains("GetDvarString(\"bsm_welcome\")"));
    assert!(RULES_SCRIPT.contains("GetDvarString(\"bsm_rules_welcome\")"));
}

/// Every dvar that is written is read by a script, and the other way round.
#[test]
fn scripts_and_config_know_the_same_dvars() {
    use std::collections::BTreeSet;
    let s = everything_on();
    let written: BTreeSet<String> =
        dvars_of(&s).into_iter().map(|(name, _)| name).filter(|name| name.starts_with("bsm_")).collect();
    let named = |calls: &[&str]| -> BTreeSet<String> {
        let scripts = own_scripts(&s);
        let names = scripts.iter().flat_map(|script| {
            calls.iter().flat_map(|call| script.text.split(call).skip(1).filter_map(|r| r.split('"').next()))
        });
        names.filter(|name| name.starts_with("bsm_")).map(str::to_string).collect()
    };
    let read = named(&["GetDvarInt(\"", "GetDvarString(\"", "GetDvarFloat(\""]);
    // Scripts also keep a few for themselves.
    let kept = named(&["SetDvar(\""]);
    assert!(written.len() > 40);
    assert_eq!(written.difference(&read).collect::<Vec<_>>(), Vec::<&String>::new(), "no script reads it");
    let unknown: Vec<&String> = read.difference(&written).filter(|name| !kept.contains(*name)).collect();
    assert_eq!(unknown, Vec::<&String>::new(), "nobody writes it");
}

/// Somebody who is still loading, waits for the next round or has lost the
/// connection must not lose what the save holds for them, nor have it twice.
#[test]
fn a_loaded_save_keeps_what_belongs_to_players_who_are_not_back_yet() {
    let save = function_of(MENU_SCRIPT, "bsm_save_game");
    in_order(save, &["!isdefined(bsm_waiting(player.name))", "player bsm_save_player_line()"]);
    in_order(
        save,
        &["in level.bsm_pending", "!p.taken", "bsm_player_line(p.score, p.perks, p.weapons, p.shown)"],
    );
    // Both ways to a line of the file are the one that `saves` and the script read.
    assert!(function_of(MENU_SCRIPT, "bsm_save_player_line").contains("return bsm_player_line(self.score,"));
    let line = "return \"player;\" + score + \";\" + perks + \";\" + weapons + \";\" + name;";
    assert!(function_of(MENU_SCRIPT, "bsm_player_line").contains(line));

    // Taken while the player has it, and up to date when they leave.
    let give = function_of(MENU_SCRIPT, "bsm_apply_pending");
    in_order(
        give,
        &[
            "sessionstate != \"playing\"",
            "bsm_waiting(self.name)",
            "p.taken = true;",
            "bsm_when_gone(self, p)",
            "bsm_restore_player(p)",
            "bsm_keep_state(p)",
        ],
    );
    assert!(function_of(MENU_SCRIPT, "bsm_waiting").contains("!p.taken"));
    assert!(function_of(MENU_SCRIPT, "bsm_keep_state").contains("p.score = self.score;"));
    in_order(function_of(MENU_SCRIPT, "bsm_when_gone"), &["waittill(\"disconnect\")", "p.taken = false;"]);
}

/// The weapons of a save come before those of the rules, but only at the spawn
/// at which they come.
#[test]
fn weapon_sets_go_on_after_a_saved_game() {
    in_order(
        function_of(MENU_SCRIPT, "bsm_restore_player"),
        &["weapons.size == 0", "self.bsm_armed = GetTime();"],
    );
    let set = function_of(RULES_SCRIPT, "bsm_give_set");
    in_order(set, &["self.bsm_armed >= spawned", "self.bsm_step = ", "return;", "switch"]);
    assert!(!set.contains("bsm_restored"));
    // The same number of kills everywhere, and in the text of the window.
    assert_eq!(RULES_SCRIPT.matches("Int(bsm_number(self.kills) / 15)").count(), 3);
    assert_eq!(RULES_SCRIPT.matches("self.kills) / ").count(), 3);
    assert!(crate::rules::WEAPON_SETS
        .iter()
        .any(|(id, _, about)| *id == "gungame" && about.contains("15 kills")));
}

/// Leaving and joining again must not undo what somebody decided in the menu.
#[test]
fn who_was_shut_out_of_the_menu_stays_out() {
    let player = function_of(MENU_SCRIPT, "bsm_player");
    in_order(player, &["level.bsm_rights[ToLower(self.name)]", "bsm_allowed()", "bsm_let_in()"]);
    let entry = case_block(MENU_SCRIPT, "t_menu");
    assert!(entry.contains("level.bsm_rights[ToLower(self.bsm_target.name)] = may;"), "{entry}");
    assert!(MENU_SCRIPT.contains("level.bsm_rights = [];"));
}

#[test]
fn only_one_counter_of_zombies_is_shown() {
    in_order(
        function_of(RULES_SCRIPT, "bsm_counter"),
        &["level.bsm_hud_zombies)", "return;", "NewHudElem()"],
    );
    assert!(HUD_SCRIPT.contains("level.bsm_hud_zombies = GetDvarInt(\"bsm_hud_zombies\") != 0;"));
}

/// The game rounds points up to the next ten when it adds them.
#[test]
fn giving_points_away_creates_none() {
    in_order(
        function_of(RULES_SCRIPT, "bsm_give_points"),
        &[
            "amount = amount - amount % 10;",
            "minus_to_player_score(amount)",
            "self.score != before - amount",
            "return;",
            "add_to_player_score(amount)",
        ],
    );
}

/// Dvars outlive the map.
#[test]
fn low_gravity_ends_with_the_map() {
    let main = &MENU_SCRIPT[MENU_SCRIPT.find("autoexec function main()").unwrap()..];
    assert!(main[..main.find("\n}").unwrap()].contains("bsm_normal_gravity();"));
    in_order(
        case_block(MENU_SCRIPT, "gravity"),
        &[
            "SetDvar(\"bsm_gravity_before\", GetDvarString(\"bg_gravity\"));",
            "SetDvar(\"bg_gravity\", \"300\");",
        ],
    );
    in_order(
        function_of(MENU_SCRIPT, "bsm_normal_gravity"),
        &["SetDvar(\"bg_gravity\", before);", "SetDvar(\"bsm_gravity_before\", \"\");"],
    );
}

/// A player's screen has 31 places for elements that are not archived and 31
/// for the others. The menu alone needs 18.
#[test]
fn the_menu_leaves_room_for_the_on_screen_info() {
    assert!(function_of(MENU_SCRIPT, "bsm_hud_text").contains("elem.archived = false;"));
    assert!(function_of(MENU_SCRIPT, "bsm_hud_box").contains("box.archived = false;"));
    assert!(!HUD_SCRIPT.contains(".archived"));
}

/// BOIII binds these to the map that has them. An import would do the opposite:
/// a script that needs a file the map lacks is not loaded at all.
#[test]
fn scripts_for_single_maps_need_nothing_of_other_maps() {
    let uses =
        |script: &'static str| script.lines().filter_map(|l| l.strip_prefix("#using ")).collect::<Vec<_>>();
    assert!(uses(PLAYERS_MAPS_SCRIPT).is_empty());
    let calls = |line: &&str| line.contains("::") && !line.starts_with("detour ") && !line.starts_with("//");
    assert_eq!(PLAYERS_MAPS_SCRIPT.lines().find(calls), None);
    for script in uses(PLAYERS_SCRIPT) {
        assert!(!script.contains(r"\zm\zm_"), "only on one map: {script}");
    }
    // The one that does belong to a map lies in the folder of that map.
    assert!(uses(PLAYERS_TEMPLE_SCRIPT).contains(&r"scripts\zm\zm_temple_pack_a_punch;"));
    assert!(PLAYERS_TEMPLE_SCRIPT_REL.contains(r"\custom_scripts\zm_temple\"));

    // Two replacements with one name in a file: BOIII would use the first for both.
    let mut names: Vec<&str> = PLAYERS_MAPS_SCRIPT
        .lines()
        .filter_map(|l| l.strip_prefix("detour ")?.split("::").nth(1)?.split('(').next())
        .collect();
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!((all, names.len()), (8, 8));
}

#[test]
fn room_for_more_players_and_house_rules_come_and_go() {
    let f = fake(true, true, true);
    let mut s = Settings { max_players: 8, ..plain() };
    s.rules.weapon_set = "smg".into();
    s.rules.welcome = "Welcome!".into();
    s.script_mods = vec!["hud".into()];
    s.sanitize();
    let env = env_of(&f, s);
    let single = f.data.join("hud.gsc");
    fs::create_dir_all(&f.data).unwrap();
    fs::write(&single, "autoexec function main()\n{\n}\n").unwrap();
    crate::script_mods::import(&f.data, &single).unwrap();
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let srv = &env.server_dir;
    let hud = srv.join(r"boiii\custom_scripts\zm\hud.gsc");
    assert_eq!(fs::read_to_string(srv.join(RULES_SCRIPT_REL)).unwrap(), RULES_SCRIPT);
    assert_eq!(fs::read_to_string(srv.join(PLAYERS_SCRIPT_REL)).unwrap(), PLAYERS_SCRIPT);
    assert_eq!(fs::read_to_string(srv.join(PLAYERS_MAPS_SCRIPT_REL)).unwrap(), PLAYERS_MAPS_SCRIPT);
    assert_eq!(fs::read_to_string(srv.join(PLAYERS_TEMPLE_SCRIPT_REL)).unwrap(), PLAYERS_TEMPLE_SCRIPT);
    assert!(hud.is_file());
    let cfg = fs::read_to_string(env.cfg_path()).unwrap();
    for line in ["set com_maxclients \"8\"", "set bsm_set \"smg\"", "set bsm_rules_welcome \"Welcome!\""] {
        assert!(cfg.contains(line), "missing: {line}\n{cfg}");
    }
    let all = format_checks(&checks(&env));
    for part in ["weapon set: submachine guns", "up to 8 players", "script mods: hud"] {
        assert!(all.contains(part), "missing: {part}\n{all}");
    }

    let env = env_of(&f, plain());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    for gone in [RULES_SCRIPT_REL, PLAYERS_SCRIPT_REL, PLAYERS_MAPS_SCRIPT_REL, PLAYERS_TEMPLE_SCRIPT_REL] {
        assert!(!srv.join(gone).exists(), "{gone}");
    }
    assert!(!hud.exists());
    assert!(!srv.join(r"boiii\custom_scripts\zm_temple").exists());
}

/// The dvars each of the other scripts reads; the config must set them all.
const SCRIPT_DVARS: [(&str, &[&str]); 4] = [
    (
        "menu",
        &[
            "bsm_autosave_every",
            "bsm_save_announce",
            "bsm_save_menu_only",
            "bsm_chat_saves",
            "bsm_live",
            "bsm_hud_style",
        ],
    ),
    (
        "hud",
        &[
            "bsm_hud_zombies",
            "bsm_hud_health",
            "bsm_hud_timers",
            "bsm_hud_round",
            "bsm_feed_joins",
            "bsm_feed_downs",
            "bsm_feed_powerups",
            "bsm_welcome",
            "bsm_messages",
            "bsm_messages_minutes",
            "bsm_hud_style",
            "bsm_hud_position",
            "bsm_hud_size",
            "bsm_hud_title",
        ],
    ),
    ("visuals", &["bsm_map_look"]),
    ("display", &["bsm_fog_off", "bsm_dof_off"]),
];

#[test]
fn ingame_scripts_are_complete_and_match_the_config() {
    let cfg = config_text(&Settings::default(), &official("zm_zod"), "pw", false).unwrap();
    for (name, dvars) in SCRIPT_DVARS {
        let script = match name {
            "menu" => MENU_SCRIPT,
            "hud" => HUD_SCRIPT,
            "visuals" => VISUALS_SCRIPT,
            _ => DISPLAY_SCRIPT,
        };
        for dvar in dvars {
            assert!(script.contains(&format!("(\"{dvar}\")")), "{name} script does not read {dvar}");
            assert!(
                script.contains(&format!("//   {dvar} ")),
                "{name} script header does not document {dvar}"
            );
            assert!(cfg.contains(&format!("set {dvar} ")), "config does not set {dvar}");
        }
        assert_eq!(script.matches('{').count(), script.matches('}').count(), "{name}");
        assert_eq!(script.matches('(').count(), script.matches(')').count(), "{name}");
        assert!(script.is_ascii(), "{name}");
        assert!(script.contains("autoexec function main()"), "{name}");
    }
    // Only the fog script may use functions that need BOIII 3.1.
    for script in [MENU_SCRIPT, HUD_SCRIPT, VISUALS_SCRIPT] {
        for newer in ["setclientdvar", "executecommand", "getcommand", "setname", "strftime", "say("] {
            assert!(!script.to_lowercase().contains(newer), "{newer} would break BOIII 3.0 servers");
        }
    }
    assert!(DISPLAY_SCRIPT.contains("setclientdvar(\"r_fog 0\")"));
    assert!(DISPLAY_SCRIPT.contains("setclientdvar(\"r_dof_enable 0\")"));
    // The live command file and the black-and-white looks match the app side.
    assert!(MENU_SCRIPT.contains("\"BSMCMD;1\"") && MENU_SCRIPT.contains("\"servermaker/commands.txt\""));
    assert!(MENU_SCRIPT.contains("BSMSTATUS;1") && MENU_SCRIPT.contains("\"servermaker/ack.txt\""));
    for look in crate::visuals::LOOKS {
        let block = case_block(VISUALS_SCRIPT, look.name);
        for (_, vision_set) in look.vision_sets {
            assert!(block.contains(&format!("\"{vision_set}\";")), "{} {vision_set}", look.name);
        }
    }
}

/// The lines of a script from `case "name":` up to its `break;`.
fn case_block<'a>(script: &'a str, name: &str) -> &'a str {
    let start =
        script.find(&format!("case \"{name}\":")).unwrap_or_else(|| panic!("no case for style {name}"));
    let rest = &script[start..];
    &rest[..rest.find("break;").expect("case ends with break")]
}

#[test]
fn hud_styles_match_the_scripts() {
    use crate::hud_style::{gsc_color, STYLES};
    for style in STYLES {
        let hud = case_block(HUD_SCRIPT, style.name);
        for (what, color) in [("label", style.label), ("value", style.value), ("accent", style.accent)] {
            assert!(
                hud.contains(&format!("t.{what} = {};", gsc_color(color))),
                "{} {what}:\n{hud}",
                style.name
            );
        }
        match style.panel {
            Some((color, alpha)) => {
                assert!(hud.contains(&format!("t.panel = {};", gsc_color(color))), "{} panel", style.name);
                assert!(hud.contains(&format!("t.panel_alpha = {alpha};")), "{} panel alpha", style.name);
            }
            None => assert!(!hud.contains("t.panel"), "{} has no panel", style.name),
        }
        if style.alpha != 0.95 {
            assert!(hud.contains(&format!("t.alpha = {};", style.alpha)), "{} alpha", style.name);
        }
        assert!(hud.contains(&format!("t.code = \"{}\";", style.code)), "{} code", style.name);

        let menu = case_block(MENU_SCRIPT, style.name);
        assert!(
            menu.contains(&format!("style.accent = {};", gsc_color(style.accent))),
            "menu {}",
            style.name
        );
        assert!(menu.contains(&format!("style.code = \"{}\";", style.code)), "menu {} code", style.name);
        assert!(HUD_SCRIPT.contains("//   bsm_hud_style ") && HUD_SCRIPT.contains(style.name));
    }
    // "normal" is the default branch of the size switch.
    for (size, _, scale) in crate::hud_style::SIZES {
        if size == "normal" {
            assert!(HUD_SCRIPT.contains(&format!("t.scale = {scale};")), "size {size}");
        } else {
            assert!(case_block(HUD_SCRIPT, size).contains(&format!("t.scale = {scale};")), "size {size}");
        }
    }
}

#[test]
fn config_writes_the_hud_style_and_checks_the_title() {
    let s = Settings {
        hud_style: "neon".into(),
        hud_position: "right".into(),
        hud_size: "large".into(),
        hud_title: "  ^5Kops Zombies  ".into(),
        ..Settings::default()
    };
    let cfg = config_text(&s, &official("zm_zod"), "pw", false).unwrap();
    for line in [
        "set bsm_hud_style \"neon\"",
        "set bsm_hud_position \"right\"",
        "set bsm_hud_size \"large\"",
        "set bsm_hud_title \"^5Kops Zombies\"",
    ] {
        assert!(cfg.contains(line), "missing: {line}");
    }
    // Unknown names fall back instead of reaching the scripts.
    let odd =
        Settings { hud_style: "rainbow".into(), hud_position: "x".into(), hud_size: "y".into(), ..s.clone() };
    let cfg = config_text(&odd, &official("zm_zod"), "pw", false).unwrap();
    assert!(cfg.contains("set bsm_hud_style \"classic\"") && cfg.contains("set bsm_hud_position \"left\""));
    assert!(cfg.contains("set bsm_hud_size \"normal\""));
    // The title is checked like the messages, and kept short.
    for bad in ["a;b", "x".repeat(crate::hud_style::TITLE_MAX + 1).as_str(), "quote\""] {
        let bad = Settings { hud_title: bad.into(), ..Settings::default() };
        assert!(validate_settings(&bad).is_err(), "{:?}", bad.hud_title);
    }
    assert!(config_text(&Settings::default(), &official("zm_zod"), "pw", false)
        .unwrap()
        .contains("set bsm_hud_title \"\""));
}

#[test]
fn ingame_scripts_are_installed_only_while_their_options_are_on() {
    let f = fake(true, true, true);
    let scripts = |env: &Env| {
        [MENU_SCRIPT_REL, HUD_SCRIPT_REL, VISUALS_SCRIPT_REL, DISPLAY_SCRIPT_REL]
            .map(|rel| env.server_dir.join(rel).is_file())
    };

    // Nothing on: no script of this tool at all.
    let env = env_of(&f, plain());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    assert_eq!(scripts(&env), [false; 4]);

    // HUD and look options bring only their own script.
    let s = Settings { hud_zombies: true, map_look: "bw".into(), ..plain() };
    let env = env_of(&f, s);
    install_scripts(&env, &|_| {}).unwrap();
    assert_eq!(scripts(&env), [false, true, true, false]);
    assert_eq!(fs::read_to_string(env.server_dir.join(HUD_SCRIPT_REL)).unwrap(), HUD_SCRIPT);

    // Fog off needs BOIII 3.1 in the server folder.
    let s = Settings { fog_off: true, live: true, ..plain() };
    let env = env_of(&f, s);
    let lines = RefCell::new(Vec::<String>::new());
    install_scripts(&env, &|l| lines.borrow_mut().push(l.to_string())).unwrap();
    assert_eq!(scripts(&env), [true, false, false, false], "live actions live in the menu script");
    assert!(lines
        .borrow()
        .iter()
        .any(|l| l.contains("no aiming blur need BOIII 3.1.0") && l.contains("unknown")));
    assert!(!player_dvars_supported(&env));
    fs::write(env.client_exe(), b"MZ\0BOIII V3.0.0 - Console\0").unwrap();
    install_scripts(&env, &|_| {}).unwrap();
    assert!(!scripts(&env)[3]);
    assert_eq!(server_boiii_text(&env), "3.0.0");
    fs::write(env.client_exe(), b"MZ\0BOIII V3.1.0 - Console\0").unwrap();
    install_scripts(&env, &|_| {}).unwrap();
    assert!(scripts(&env)[3] && player_dvars_supported(&env));

    // The display script's earlier name is cleaned up.
    let old = env.server_dir.join(r"boiii\custom_scripts\zm\servermaker_fog.gsc");
    fs::write(&old, "// old").unwrap();
    install_scripts(&env, &|_| {}).unwrap();
    assert!(!old.exists());

    // Everything off again removes them all.
    let env = env_of(&f, plain());
    install_scripts(&env, &|_| {}).unwrap();
    assert_eq!(scripts(&env), [false; 4]);
}

#[test]
fn config_writes_the_ingame_options() {
    let s = Settings {
        hud_zombies: true,
        feed_downs: true,
        map_look: "negative".into(),
        dof_off: true,
        autosave: true,
        autosave_every: 3,
        chat_saves: true,
        save_menu_players_only: true,
        live: true,
        welcome_on: true,
        welcome_text: "  Welcome to ^1Zod!  ".into(),
        messages_on: true,
        messages: vec!["Be nice".into(), "".into(), "Type !save 1".into()],
        messages_minutes: 7,
        ..Settings::default()
    };
    let cfg = config_text(&s, &official("zm_zod"), "pw", false).unwrap();
    for line in [
        "set bsm_hud_zombies \"1\"",
        "set bsm_hud_health \"0\"",
        "set bsm_feed_downs \"1\"",
        "set bsm_map_look \"negative\"",
        "set bsm_dof_off \"1\"",
        "set bsm_fog_off \"0\"",
        "set bsm_autosave_every \"3\"",
        "set bsm_chat_saves \"1\"",
        "set bsm_save_menu_only \"1\"",
        "set bsm_live \"1\"",
        "set bsm_welcome \"Welcome to ^1Zod!\"",
        "set bsm_messages \"Be nice|Type !save 1\"",
        "set bsm_messages_minutes \"7\"",
    ] {
        assert!(cfg.contains(line), "missing: {line}\n{cfg}");
    }

    // A blank rules message must never erase the HUD greeting.
    assert_eq!(cfg.matches("set bsm_welcome ").count(), 1);
    let mut both = s.clone();
    both.rules.welcome = "Enjoy the game".into();
    let cfg = config_text(&both, &official("zm_zod"), "pw", false).unwrap();
    assert!(cfg.contains("set bsm_rules_welcome \"Enjoy the game\""));
    assert!(cfg.contains("set bsm_welcome \"Welcome to ^1Zod!\""));
    assert_eq!(cfg.matches("set bsm_welcome ").count(), 1);

    // Texts are only written while their switch is on.
    let off = Settings { welcome_on: false, messages_on: false, ..s.clone() };
    let cfg = config_text(&off, &official("zm_zod"), "pw", false).unwrap();
    assert!(cfg.contains("set bsm_welcome \"\"") && cfg.contains("set bsm_messages \"\""));
    // ... and a bad text that is switched off does not stop the server.
    let bad_off = Settings { welcome_text: "a\"; quit".into(), welcome_on: false, ..s.clone() };
    assert!(validate_settings(&bad_off).is_ok());

    // Bad texts are refused with a reason, before they reach the config.
    for welcome in ["say \"hi\"", "a;quit", "back\\slash", "one|two", "caf\u{e9}", "line\nbreak"] {
        let bad = Settings { welcome_text: welcome.into(), ..s.clone() };
        assert!(validate_settings(&bad).is_err(), "{welcome:?}");
    }
    let long = Settings { welcome_text: "x".repeat(MESSAGE_MAX + 1), ..s.clone() };
    assert!(validate_settings(&long).unwrap_err().to_string().contains("longer than 100"));
    let many = Settings { messages: vec!["m".into(); MAX_MESSAGES + 1], ..s.clone() };
    assert!(validate_settings(&many).unwrap_err().to_string().contains("At most 6"));
    let bad_message = Settings { messages: vec!["ok".into(), "x;y".into()], ..s };
    assert!(validate_settings(&bad_message).unwrap_err().to_string().contains("Rotating message 2"));
}

#[test]
fn message_text_rules() {
    assert_eq!(message_text("  Hello, world! 100% ^2green  ", "M").unwrap(), "Hello, world! 100% ^2green");
    assert_eq!(message_text(&"x".repeat(MESSAGE_MAX), "M").unwrap().len(), MESSAGE_MAX);
    for bad in ["", "   ", "tab\there", "\"", "\\", ";", "|", "\u{1F600}"] {
        assert!(message_text(bad, "M").is_err(), "{bad:?}");
    }
    assert!(message_text("a|b", "The message")
        .unwrap_err()
        .to_string()
        .starts_with("The message contains |"));
    assert_eq!(messages_value(&[]).unwrap(), "");
}

fn official(map: &str) -> Selection {
    Selection {
        map: content::Item {
            kind: content::Kind::OfficialMap,
            id: String::new(),
            name: map.into(),
            title: String::new(),
            path: PathBuf::new(),
        },
        mod_item: None,
        more: Vec::new(),
        missing: Vec::new(),
    }
}

#[test]
fn missing_server_files_is_reported_as_such() {
    let f = fake(true, false, true);
    let env = env_of(&f, Settings::default());
    match run_setup(&env, no_download(), &|_| {}) {
        Err(Error::NeedServerFiles(_)) => {}
        other => panic!("expected NeedServerFiles, got {other:?}"),
    }
    assert!(matches!(server_files_at_hand(&env), Err(Error::NeedServerFiles(_))));
    assert!(checks(&env).iter().any(|c| c.name == "Server files" && c.state == CheckState::Missing));
}

#[test]
fn missing_client_without_download_is_reported() {
    let f = fake(true, true, false);
    let env = env_of(&f, Settings::default());
    match run_setup(&env, no_download(), &|_| {}) {
        Err(Error::NeedClient(m)) => assert!(m.contains("github.com")),
        other => panic!("expected NeedClient, got {other:?}"),
    }
}

#[test]
fn missing_game_is_reported() {
    let f = fake(false, true, false);
    fs::write(f.steam_server.join(CLIENT_EXE), b"MZ client").unwrap();
    let env = env_of(&f, Settings::default());
    assert!(env.game_dir.is_none());
    match run_setup(&env, no_download(), &|_| {}) {
        Err(Error::NeedGame(_)) => {}
        other => panic!("expected NeedGame, got {other:?}"),
    }
    assert!(!env.server_dir.join(SERVER_EXE).exists(), "nothing was copied for that");
    // Nor is somebody sent to get the server files first.
    let none = fake(false, false, false);
    let env = env_of(&none, Settings::default());
    assert!(matches!(run_setup(&env, no_download(), &|_| {}), Err(Error::NeedGame(_))));
    assert!(matches!(server_files_at_hand(&env), Err(Error::NeedGame(_))));
}

#[test]
fn uninstalled_map_is_refused_with_the_list_of_installed_ones() {
    let f = fake(true, true, true);
    let s = Settings { map: "zm_moon".into(), ..Default::default() };
    let env = env_of(&f, s);
    let e = run_setup(&env, no_download(), &|_| {}).unwrap_err().to_string();
    assert!(e.contains("zm_moon") && e.contains("zm_zod"), "{e}");
}

#[test]
fn user_chosen_folders_win() {
    let f = fake(true, true, true);
    let s = Settings {
        server_dir: Some(f._tmp.path().join("my server")),
        game_dir: Some(f._tmp.path().join("not a game")),
        ..Default::default()
    };
    let env = env_of(&f, s);
    assert_eq!(env.server_dir, f._tmp.path().join("my server"));
    assert_eq!(env.game_dir.as_ref(), Some(&f.game), "invalid game folder falls back to discovery");
}

#[test]
fn config_rejects_injection_and_honours_settings() {
    let s = Settings {
        server_name: "My ^1Red Server".into(),
        password: "secret".into(),
        max_players: 2,
        map: "zm_factory".into(),
        ..Default::default()
    };
    let cfg = config_text(&s, &official("zm_factory"), "pw", false).unwrap();
    assert!(cfg.contains("set live_steam_server_name \"My ^1Red Server\""));
    assert!(cfg.contains("set g_password \"secret\""));
    assert!(cfg.contains("set com_maxclients \"2\""));
    assert!(cfg.contains("map zm_factory\""));

    for (name, pw, map) in [
        ("a\"b", "", "zm_zod"),
        ("ok", "x;quit", "zm_zod"),
        ("ok", "", "zm_zod; quit"),
        ("ok", "", "../x"),
        ("a\nb", "", "zm_zod"),
        ("ok", "a b", "zm_zod"),
    ] {
        let s =
            Settings { server_name: name.into(), password: pw.into(), map: map.into(), ..Default::default() };
        assert!(validate_settings(&s).is_err(), "{name:?} {pw:?} {map:?}");
    }
    let mut s = Settings::default();
    assert!(validate_settings(&s).is_ok());
    s.menu_players = "ali\"; quit".into();
    assert!(validate_settings(&s).is_err());
    s.menu_players = "ali, bob".into();
    s.mod_id = "12 +quit".into();
    assert!(validate_settings(&s).is_err());
}

#[test]
fn launch_line_matches_the_known_working_one() {
    let f = fake(true, true, true);
    add_workshop(&f, "2631943123", "mod", "all_around", "All-around");
    let content = env_of(&f, plain()).content();
    let line = |s: Settings, mod_id: &str| {
        launch_arguments(&s, &content::select(&content, "zm_zod", mod_id).unwrap())
    };
    assert_eq!(
        line(plain(), ""),
        "-dedicated -headless -noconsole +set fs_game \"\" \
         +set net_port \"27017\" +set logfile 2 +exec servermaker_zm.cfg"
    );
    assert!(line(Settings { port: 27030, ..plain() }, "").contains("\"27030\""));
    assert!(line(plain(), "2631943123").contains("-noconsole +set fs_game \"2631943123\""));
    // Only then do all players come from one address.
    let tunnel = Settings { use_playit: true, playit_address: "a.gl.at.ply.gg:1234".into(), ..plain() };
    assert!(line(tunnel.clone(), "").contains(" -noratelimit +set"));
    assert!(!line(Settings { use_playit: false, ..tunnel }, "").contains("ratelimit"));
}

#[test]
fn boiii_that_was_stopped_during_its_update_starts_again() {
    let f = fake(true, true, true);
    let env = env_of(&f, plain());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let (exe, program) = (env.client_exe(), fs::read(env.client_exe()).unwrap());
    let old = env.server_dir.join("boiii.exe.old");
    fs::rename(&exe, &old).unwrap();
    end_broken_update(&env, &|_| {});
    assert_eq!((fs::read(&exe).unwrap(), old.exists()), (program, false));
    // The new one stays when it is there.
    fs::write(&old, "old").unwrap();
    end_broken_update(&env, &|_| {});
    assert!(old.exists() && fs::read(&exe).unwrap() != b"old");
}

#[test]
fn status_is_stopped_and_stop_is_harmless_when_nothing_runs() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings::default());
    let st = status(&env);
    assert_eq!(st.state, State::Stopped);
    assert_eq!(st.summary(), "Server: stopped");
    assert_eq!(stop(&env, &|_| {}).unwrap(), 0);
    // Not set up yet: start refuses with a clear message.
    assert!(start(&env, &|_| {}).unwrap_err().to_string().contains("Run Setup"));
}

#[test]
fn a_server_without_a_map_is_not_running() {
    let info = |pairs: &[(&str, &str)]| {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>()
    };
    let up = |pairs: &[(&str, &str)]| lifecycle::map_is_up(&info(pairs));
    assert!(up(&[("mapname", "zm_zod"), ("sv_running", "1"), ("clients", "0")]));
    // An older BOIII that does not say it.
    assert!(up(&[("mapname", "zm_zod")]));
    assert!(!up(&[]) && !up(&[("mapname", "")]) && !up(&[("mapname", "core_frontend")]));
    assert!(!up(&[("mapname", "zm_zod"), ("sv_running", "0"), ("clients", "0")]));
    // Somebody plays, whatever it says.
    assert!(up(&[("mapname", "zm_zod"), ("sv_running", "0"), ("clients", "2")]));
}

#[test]
fn says_which_script_ended_the_map() {
    let f = fake(true, true, true);
    let mut settings = Settings { script_mods: vec!["Big heads".into()], ..Settings::default() };
    let folder = f.data.join("import/Big heads");
    fs::create_dir_all(folder.join("custom_scripts/zm_zod")).unwrap();
    fs::write(folder.join("custom_scripts/zm_zod/heads.gsc"), "x").unwrap();
    crate::script_mods::import(&f.data, &folder).unwrap();
    settings.max_players = 4;
    let env = env_of(&f, settings);
    install_scripts(&env, &|_| {}).unwrap();

    // What a crash leaves behind: the note of the start, and the output.
    let log = f.data.join("server-1.log");
    let run = RunInfo {
        pid: u32::MAX - 5,
        created: 1,
        exe: env.client_exe(),
        port: 1,
        map: "zm_zod".into(),
        log: log.clone(),
        console_password: String::new(),
        announced: false,
        mended: None,
    };
    lifecycle::save_run(&env, &run).unwrap();
    assert_eq!(status(&env).stopped_by, None);
    let output = |file: &str| {
        format!("****GSC LINK ERROR****\nFile: {file}\nLine: 7\nError: Unresolved external\n********\n")
    };
    // BOIII leaves the folder of the map out of the name.
    fs::write(&log, output("custom_scripts/heads.gsc")).unwrap();
    let st = status(&env);
    assert_eq!(st.state, State::Stopped);
    let heads = Part::ScriptMod("Big heads".into());
    assert_eq!(st.stopped_by.as_ref().and_then(|c| c.part.as_ref()), Some(&heads));
    assert_eq!(
        st.summary(),
        "Server: NO MAP, nobody can join. A mistake in the script mod \"Big heads\" ended the map: \
         heads.gsc, line 7: Unresolved external"
    );
    for (file, whose) in [
        (
            "custom_scripts/zm/servermaker_rules.gsc",
            "this program's script for the game rules (please report it)",
        ),
        ("custom_scripts/zm/mine.gsc", "a script in the server folder"),
        ("scripts/zm/_zm.gsc", "a script of the game or of the map"),
    ] {
        fs::write(&log, output(file)).unwrap();
        assert_eq!(status(&env).stopped_by.unwrap().whose(), whose);
    }

    // The script of the game cannot be left out.
    let st = status(&env);
    assert!(!restart_without_culprit(&env, &st, &|_| {}).unwrap());
    // The mod can, once. (The start itself fails: the server here is no program.)
    fs::write(&log, output("custom_scripts/heads.gsc")).unwrap();
    let st = status(&env);
    assert!(restart_without_culprit(&env, &st, &|_| {}).is_err());
    assert_eq!(left_out::list(&f.data, &env.settings)[0].part, heads);
    assert!(!restart_without_culprit(&env, &st, &|_| {}).unwrap(), "that was no way out");
    // Somebody else has started another one since.
    lifecycle::save_run(&env, &RunInfo { log: f.data.join("server-2.log"), ..run }).unwrap();
    assert!(restart_without_culprit(&env, &st, &|_| {}).unwrap());

    // Stopped on purpose: over and forgotten.
    stop(&env, &|_| {}).unwrap();
    assert_eq!(status(&env).stopped_by, None);
}

#[test]
fn a_crash_is_told_from_a_map_that_loads() {
    let f = fake(true, true, true);
    let mut settings = Settings { menu: true, max_players: 8, ..Settings::default() };
    settings.rules.counter = true;
    let env = env_of(&f, settings);
    let log = f.data.join("server-1.log");
    let run = RunInfo {
        pid: u32::MAX - 5,
        created: 1,
        exe: env.client_exe(),
        port: 1,
        map: "zm_zod".into(),
        log: log.clone(),
        console_password: String::new(),
        announced: false,
        mended: None,
    };
    fs::create_dir_all(&f.data).unwrap();
    lifecycle::save_run(&env, &run).unwrap();
    let crash =
        "========== CRASH DETECTED ==========\n  Exception:  EXCEPTION_STACK_OVERFLOW (0xC00000FD)\n  \
                 Module:     BlackOps3.exe + 0x12AB\n";
    fs::write(&log, crash).unwrap();
    let st = status(&env);
    assert_eq!(
        st.summary(),
        "Server: CRASHED, nobody can join. The server crashed: stack overflow in BlackOps3.exe + 0x12AB"
    );
    // It could be any of them.
    let culprit = st.stopped_by.clone().unwrap();
    let all = [Part::Menu, Part::Rules, Part::Players];
    assert_eq!(culprit.way_out(&[], &env.settings), all);
    assert!(!restart_without_culprit(&env, &st, &|_| {}).unwrap(), "nobody is named");

    // One is named, and is left out alone.
    let script =
        "The GSC script 'custom_scripts/zm/servermaker_players.gsc' was running when the game crashed";
    fs::write(&log, format!("{crash}{script}\n")).unwrap();
    let st = status(&env);
    assert_eq!(
        st.stopped_by.as_ref().unwrap().explain(),
        "The server crashed while this program's script for the room for more than 4 players (please report \
         it) was running: servermaker_players.gsc: stack overflow in BlackOps3.exe + 0x12AB"
    );
    assert!(restart_without_culprit(&env, &st, &|_| {}).is_err(), "the server here is no program");
    let out = left_out::list(&f.data, &env.settings);
    assert_eq!((out.len(), &out[0].part, out[0].cause), (1, &Part::Players, Cause::Crash));

    // It goes on: then without all others, and back again if that is no help.
    assert!(restart_without_extras(&env, &st, &|_| {}).is_err());
    let out = left_out::list(&f.data, &env.settings);
    assert_eq!(out.iter().map(|out| &out.part).collect::<Vec<_>>(), [&all[2], &all[0], &all[1]]);
    assert!(!restart_without_extras(&env, &st, &|_| {}).unwrap(), "nothing is left");
    let said = std::cell::Cell::new(0);
    extras_are_innocent(&env, &|_| said.set(said.get() + 1));
    extras_are_innocent(&env, &|_| said.set(said.get() + 1));
    assert_eq!((left_out::list(&f.data, &env.settings).len(), said.get()), (1, 1));
}

#[test]
fn an_error_of_the_game_is_no_map_that_loads() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings { menu: true, ..plain() });
    let log = f.data.join("server-1.log");
    let run = RunInfo {
        pid: u32::MAX - 5,
        created: 1,
        exe: env.client_exe(),
        port: 1,
        map: "zm_zod".into(),
        log: log.clone(),
        console_password: String::new(),
        announced: false,
        mended: None,
    };
    fs::create_dir_all(&f.data).unwrap();
    lifecycle::save_run(&env, &run).unwrap();
    let ended_by = |help: &str| {
        let text = format!("[Com][Error] Called from 0x1 with message: \"^1{help}\n^3Fix: ^7Use fewer mods together.\n\n^7Error: EXE_ERR\", code: 2\n\n");
        fs::write(&log, text).unwrap();
        status(&env)
    };
    let st = ended_by("Too many map and mod files are loaded at once.");
    assert_eq!(
        st.summary(),
        "Server: NO MAP, nobody can join. The game ended the map: Too many map and mod files are loaded at \
         once (EXE_ERR). Use fewer mods together."
    );
    // Perhaps it can go on without the menu.
    let culprit = st.stopped_by.clone().unwrap();
    assert!(culprit.can_be_any() && culprit.cause() == Cause::Suspicion);
    assert_eq!(culprit.way_out(&[], &env.settings), [Part::Menu]);
    assert!(!restart_without_culprit(&env, &st, &|_| {}).unwrap());

    // With a damaged file, it cannot.
    let culprit = ended_by("A game file is missing or damaged.").stopped_by.unwrap();
    assert!(!culprit.can_be_any() && culprit.way_out(&[], &env.settings).is_empty());
    assert!(culprit.explain().contains("Repair files"));

    // What names more is told first.
    let mistake = "*****GSC LINK ERROR*****\n  File: custom_scripts/zm/a.gsc\n  Error: Unresolved external\n*****\n********\n";
    let before = fs::read_to_string(&log).unwrap();
    fs::write(&log, format!("{before}{mistake}")).unwrap();
    assert_eq!(status(&env).stopped_by.unwrap().how, How::Mistake);
}

#[test]
fn what_is_left_out_is_not_in_the_server_folder() {
    let f = fake(true, true, true);
    let source = f.data.join("import/heads");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("heads.gsc"), "x").unwrap();
    crate::script_mods::import(&f.data, &source).unwrap();
    let mut settings =
        Settings { script_mods: vec!["heads".into()], max_players: 8, menu: true, ..Settings::default() };
    settings.rules.counter = true;
    let env = env_of(&f, settings);
    let heads = r"boiii\custom_scripts\zm\heads.gsc";
    let there = |rel: &str| env.server_dir.join(rel).is_file();
    let all = [MENU_SCRIPT_REL, RULES_SCRIPT_REL, PLAYERS_SCRIPT_REL, PLAYERS_TEMPLE_SCRIPT_REL, heads];
    let room = || {
        let sel = official("zm_zod");
        write_config(&env, &sel, &|_| {}).unwrap();
        let cfg = fs::read_to_string(env.cfg_path()).unwrap();
        cfg.lines().find_map(|l| l.strip_prefix("set com_maxclients ").map(str::to_string)).unwrap()
    };
    install_scripts(&env, &|_| {}).unwrap();
    assert!(all.iter().all(|rel| there(rel)), "{:?}", all.map(there));
    assert_eq!(room(), "\"8\"");

    for (part, gone) in [
        (Part::Players, vec![PLAYERS_SCRIPT_REL, PLAYERS_MAPS_SCRIPT_REL, PLAYERS_TEMPLE_SCRIPT_REL]),
        (Part::ScriptMod("heads".into()), vec![heads]),
        (Part::Menu, vec![MENU_SCRIPT_REL]),
        (Part::Rules, vec![RULES_SCRIPT_REL]),
    ] {
        left_out::add(&f.data, &part, "a mistake", Cause::Mistake).unwrap();
        install_scripts(&env, &|_| {}).unwrap();
        assert!(!gone.iter().any(|rel| there(rel)), "{part:?}");
    }
    assert_eq!(room(), "\"4\"", "the game has no room for more by itself");
    // The choices are all still there.
    left_out::use_all_again(&f.data).unwrap();
    install_scripts(&env, &|_| {}).unwrap();
    assert!(all.iter().all(|rel| there(rel)));
    assert_eq!(room(), "\"8\"");
}

#[test]
fn stale_run_file_is_not_mistaken_for_a_running_server() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings::default());
    fs::create_dir_all(&env.data_dir).unwrap();
    // Our own pid, but wrong creation time and program: must not match.
    let run = RunInfo {
        pid: std::process::id(),
        created: 1,
        exe: env.client_exe(),
        port: 27017,
        map: "zm_zod".into(),
        log: PathBuf::from("x.log"),
        console_password: String::new(),
        announced: false,
        mended: None,
    };
    fs::write(env.run_file(), serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(status(&env).state, State::Stopped);
    assert_eq!(stop(&env, &|_| {}).unwrap(), 0, "must never kill an unrelated process");
    assert!(proc::info(std::process::id()).is_some());
}

#[test]
fn only_what_the_server_reads_needs_a_restart() {
    let started = Settings { port: 27020, ..Settings::default() };
    let mut s = started.clone();
    s.daily_restart = true;
    s.announcements = "Hello".into();
    s.guide_done = true;
    s.save_preset("mine");
    assert_eq!(s.at_start(), started.at_start());
    s.rules.counter = true;
    assert_ne!(s.at_start(), started.at_start());

    let tmp = tempfile::tempdir().unwrap();
    let env = Env::new(s, tmp.path().to_path_buf(), Vec::new());
    assert!(started_with(&env).is_none(), "never started");
}

#[test]
fn a_taken_port_is_replaced_and_remembered() {
    let f = fake(true, true, true);
    let held = std::net::UdpSocket::bind((crate::net::everywhere(), 0)).unwrap();
    let port = held.local_addr().unwrap().port();
    let env = env_of(&f, Settings { port, ..Default::default() });
    let said = std::cell::RefCell::new(String::new());
    let moved = use_free_port(&env, &|line| said.borrow_mut().push_str(line)).unwrap();
    assert_ne!(moved.settings.port, port);
    assert_eq!(Settings::load(&env.data_dir).port, moved.settings.port);
    let this_program = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_string();
    assert!(said.borrow().contains(&this_program), "{}", said.borrow());

    // These lead to one port; moving the server would cut it off.
    let tunnel =
        Settings { port, playit_address: "x.joinmc.link:1".into(), use_playit: true, ..Default::default() };
    let router = Settings { port, port_forwarded: true, ..Default::default() };
    for (settings, what) in [(tunnel, "your tunnel"), (router, "your router")] {
        let env = env_of(&f, settings);
        run_setup(&env, no_download(), &|_| {}).unwrap();
        let e = start(&env, &|_| {}).unwrap_err().to_string();
        assert!(e.contains("already in use") && e.contains(what), "{e}");
    }

    // The old server lets go of its port a moment later.
    let env = env_of(&f, Settings { port, ..Default::default() });
    let leaving = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        drop(held);
    });
    assert_eq!(use_free_port(&env, &|_| {}).unwrap().settings.port, port);
    leaving.join().unwrap();
}

#[test]
fn the_port_that_the_server_really_got_counts() {
    let f = fake(true, true, true);
    let env = env_of(&f, Settings::default());
    let log = env.data_dir.join("server-1.log");
    let run = RunInfo {
        pid: 0,
        created: 0,
        exe: env.client_exe(),
        port: 27017,
        map: "zm_zod".into(),
        log: log.clone(),
        console_password: String::new(),
        announced: true,
        mended: None,
    };
    save_run(&env, &run).unwrap();
    assert_eq!(load_run(&env).unwrap().port, 27017, "it has not said anything yet");
    fs::write(&log, "arguments: -dedicated\r\n[NET] Socket bound on port 27018\r\n[WARNING] Port 27017 is already in use, so ...\r\n").unwrap();
    assert_eq!(load_run(&env).unwrap().port, 27018);
    let more = "Ali: hello\r\n[NET] Socket bound on port 1\r\n";
    fs::write(&log, fs::read_to_string(&log).unwrap() + more).unwrap();
    assert_eq!(load_run(&env).unwrap().port, 27018, "a player wrote the other line");
}

#[test]
fn the_game_is_not_taken_for_the_server() {
    for (answer, server) in [("\\dedicated\\0", false), ("\\dedicated\\1", true), ("", true)] {
        let socket = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        let there = std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            let (n, from) = socket.recv_from(&mut buf).unwrap();
            let challenge = String::from_utf8_lossy(&buf[12..n]).to_string();
            let text = format!("infoResponse\n\\challenge\\{challenge}\\mapname\\zm_zod{answer}");
            socket.send_to(&[b"\xFF\xFF\xFF\xFF", text.as_bytes()].concat(), from).unwrap();
        });
        assert_eq!(ask(port, Duration::from_secs(60)).is_some(), server, "{answer}");
        there.join().unwrap();
    }
}

#[test]
fn imports_boiii_data_archive() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let zip_path = tmp.path().join("boiii-server-files.zip");
    {
        let mut w = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        let opt = zip::write::SimpleFileOptions::default();
        w.start_file("boiii/data/scripts/x.gsc", opt).unwrap();
        w.write_all(b"script").unwrap();
        w.finish().unwrap();
    }
    let target = tmp.path().join("LocalAppData").join("boiii");
    assert_eq!(import_boiii_data(&zip_path, &target, &tmp.path().join("work")).unwrap(), 1);
    assert_eq!(fs::read(target.join("data").join("scripts").join("x.gsc")).unwrap(), b"script");
    assert!(!tmp.path().join("work").join("boiii-data-import").exists());
}

#[test]
fn a_stop_waits_for_the_start_of_another_program() {
    let tmp = tempfile::tempdir().unwrap();
    let env = Env::new(Settings::default(), tmp.path().to_path_buf(), Vec::new());
    let theirs = fsutil::open_alone(&env.data_dir.join("server.lock")).unwrap();
    let ours = std::thread::spawn(move || {
        stop(&env, &|_| {}).unwrap();
        Instant::now()
    });
    std::thread::sleep(Duration::from_millis(500));
    let over = Instant::now();
    drop(theirs);
    assert!(ours.join().unwrap() >= over);
}

#[test]
fn others_wait_for_longer_than_a_start_takes() {
    let start = lifecycle::LEAVING + output::STARTING + lifecycle::UPDATE_TIME + lifecycle::FIRST_SECONDS;
    assert!(OTHERS_TURN > start && crate::background::HAND_OVER > start);
}

#[test]
fn an_official_map_that_was_bought_later_is_copied_at_a_start() {
    let f = fake(true, true, true);
    let env = env_of(&f, plain());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let said = RefCell::new(Vec::new());
    let log = |line: &str| said.borrow_mut().push(line.to_string());
    let zod = official("zm_zod");
    lifecycle::ensure_map_files(&env, &zod, &log).unwrap();
    assert!(said.borrow().is_empty(), "nothing to do: {said:?}");

    // Steam has the add-on now. It is the second map of a rotation.
    let game = f.game.join("zone");
    fs::write(game.join("zm_castle.ff"), b"castle").unwrap();
    fs::write(game.join("en_zm_castle.ff"), b"words").unwrap();
    let rotation = Selection { more: vec![official("zm_castle").map], ..official("zm_zod") };
    lifecycle::ensure_map_files(&env, &rotation, &log).unwrap();
    assert_eq!(fs::read(env.zone_dir().join("zm_castle.ff")).unwrap(), b"castle");
    assert_eq!(said.borrow().iter().filter(|line| line.contains("not in the server folder yet")).count(), 1);
    // One of its other files is missing.
    fs::remove_file(env.zone_dir().join("en_zm_castle.ff")).unwrap();
    lifecycle::ensure_map_files(&env, &rotation, &log).unwrap();
    assert!(env.zone_dir().join("en_zm_castle.ff").is_file());

    // Neither here nor there.
    fs::remove_file(env.zone_dir().join("zm_castle.ff")).unwrap();
    fs::remove_file(game.join("zm_castle.ff")).unwrap();
    let error = lifecycle::ensure_map_files(&env, &rotation, &log).unwrap_err().to_string();
    assert!(error.contains("missing in the server folder") && error.contains("Repair files"), "{error}");
}

#[test]
fn a_start_copies_the_files_of_its_map_first() {
    let f = fake(true, true, true);
    let env = env_of(&f, plain());
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let file = env.zone_dir().join("zm_zod.ff");
    fs::remove_file(&file).unwrap();
    // The program here is none, so the start itself cannot work.
    assert!(start(&env, &|_| {}).is_err());
    assert!(file.is_file());
}

#[test]
fn a_new_game_keeps_the_autosave_of_the_one_before() {
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings { server_dir: Some(tmp.path().join("server")), ..Default::default() };
    let mut env = Env::new(settings, tmp.path().join("data"), Vec::new());
    let folder = saves::dir(&env.server_dir);
    let save = |slot: &str, round: u32| {
        fs::create_dir_all(&folder).unwrap();
        let text = format!("BSMSAVE;1\nmap;zm_zod\nround;{round}\n");
        fs::write(folder.join(format!("save_{slot}.txt")), text).unwrap();
    };
    let rounds =
        |env: &Env| saves::list(&env.server_dir).into_iter().map(|s| (s.slot, s.round)).collect::<Vec<_>>();
    let said = RefCell::new(Vec::new());
    let log = |line: &str| said.borrow_mut().push(line.to_string());
    lifecycle::keep_the_autosave(&env, &log).unwrap();
    assert!(rounds(&env).is_empty() && said.borrow().is_empty());

    save("auto", 30);
    lifecycle::keep_the_autosave(&env, &log).unwrap();
    assert_eq!(rounds(&env), [("auto".to_string(), 30)], "not the same one twice");
    // The new game saves over it.
    save("auto", 2);
    assert_eq!(rounds(&env), [("auto".to_string(), 2), ("before".to_string(), 30)]);
    // Going on from one of them, this start included, changes nothing.
    for slot in ["before", "auto"] {
        env.settings.continue_save = slot.into();
        assert!(saves::valid_slot(slot));
        lifecycle::keep_the_autosave(&env, &log).unwrap();
        assert_eq!(rounds(&env)[1].1, 30, "{slot}");
    }
    assert_eq!(said.borrow().len(), 1, "{said:?}");
    env.settings.continue_save = "1".into();
    lifecycle::keep_the_autosave(&env, &log).unwrap();
    save("auto", 5);
    assert_eq!(rounds(&env)[1].1, 2);
}

#[test]
fn a_new_log_is_the_newest_also_with_the_clock_set_back() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let name = |now| server_log::next(dir, now).file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(name(500), "server-500.log");
    fs::write(dir.join("server-999.log"), "x").unwrap();
    assert_eq!(name(1000), "server-1000.log");
    assert_eq!(name(999), "server-1000.log", "never the same one");
    assert_eq!(name(500), "server-1000.log");
    fs::write(server_log::next(dir, 500), "new").unwrap();
    prune_server_logs(dir, 1);
    assert_eq!(fs::read_to_string(dir.join("server-1000.log")).unwrap(), "new");
}

#[test]
fn a_map_that_never_comes_up_is_explained() {
    let minutes = |n: u64| Duration::from_secs(n * 60);
    let loading = Status {
        state: State::Starting,
        pid: Some(1),
        port: 27017,
        managed: true,
        info: BTreeMap::new(),
        log: None,
        stopped_by: None,
        warnings: Vec::new(),
    };
    assert_eq!(loading.trouble(minutes(2)), None, "that is normal");
    let text = loading.trouble(minutes(4)).unwrap();
    assert!(text.starts_with("The map is not loaded after 4 minutes.") && text.contains("repair"), "{text}");

    let warnings = vec!["Map 'zm_gone' was not found.".to_string(), "g_log is empty.".into()];
    let warned = Status { warnings, ..loading };
    let text = warned.trouble(minutes(0)).unwrap();
    assert_eq!(text, "BOIII warns: Map 'zm_gone' was not found. (1 more in the log.)");
    assert!(warned
        .trouble(minutes(4))
        .unwrap()
        .starts_with("The map is not loaded after 4 minutes. BOIII warns"));
    let up = Status { state: State::Running, ..warned };
    assert_eq!(up.trouble(minutes(4)), None, "the map is up all the same");
}

#[test]
fn a_server_that_closed_by_itself_is_told_from_one_that_was_stopped() {
    let gone = Status {
        state: State::Stopped,
        pid: None,
        port: 27017,
        managed: false,
        info: BTreeMap::new(),
        log: Some("server-1.log".into()),
        stopped_by: None,
        warnings: Vec::new(),
    };
    let text = gone.closed(false).unwrap();
    assert_eq!(text, "The server closed by itself. Its log has the last lines.");
    assert_eq!(gone.trouble(Duration::from_secs(600)), None, "nothing is loading any more");
    let warned = Status { warnings: vec!["Map 'zm_gone' was not found.".into()], ..gone.clone() };
    let text = warned.closed(true).unwrap();
    assert!(text.contains("while it was loading the map. BOIII warns: Map 'zm_gone'"), "{text}");
    assert_eq!(Status { log: None, ..gone.clone() }.closed(true), None, "stopped on purpose");
    assert_eq!(Status { state: State::Starting, pid: Some(1), ..gone }.closed(true), None);
}

#[test]
fn a_client_that_an_antivirus_program_took_is_not_called_a_missing_setup() {
    let tmp = tempfile::tempdir().unwrap();
    let mut env = Env::new(Settings::default(), tmp.path().join("data"), Vec::new());
    env.server_dir = tmp.path().join("server");
    env.boiii_dir = tmp.path().join("boiii");
    fs::create_dir_all(&env.server_dir).unwrap();
    fs::write(env.server_dir.join(SERVER_EXE), "MZ").unwrap();
    // Never there: that is a setup which was not run.
    assert!(!client_is_gone(&env));
    assert!(matches!(start_now(&env, &|_| {}), Err(Error::Other(_))));

    fs::write(env.client_exe(), "MZ").unwrap();
    ensure_client(&env, SetupOptions::default(), &|_| {}).unwrap();
    assert!(!client_is_gone(&env));
    fs::remove_file(env.client_exe()).unwrap();
    assert!(client_is_gone(&env));
    match start_now(&env, &|_| {}) {
        Err(Error::Blocked(why)) => assert!(why.contains("boiii.exe") && why.contains("antivirus"), "{why}"),
        other => panic!("{other:?}"),
    }
    let check = checks(&env).into_iter().find(|c| c.name == "BOIII client").unwrap();
    assert!(check.detail.contains("antivirus"), "{}", check.detail);

    // While BOIII updates itself, the program has another name.
    fs::write(outdated_exe(&env), "MZ").unwrap();
    assert!(!client_is_gone(&env));
    fs::remove_file(outdated_exe(&env)).unwrap();
    // Another folder has nothing to do with it.
    env.server_dir = tmp.path().join("other");
    assert!(!client_is_gone(&env));
}
