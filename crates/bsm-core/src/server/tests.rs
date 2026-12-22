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

fn env_of(f: &Fake, settings: Settings) -> Env {
    Env::new(settings, f.data.clone(), f.libs.clone())
}

/// Default settings with the scoreboard off: a server with no script of ours.
fn plain() -> Settings {
    Settings { scoreboard: false, ..Default::default() }
}

fn no_download() -> SetupOptions {
    SetupOptions { download_client: false, repair: false }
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
    zero(&env.server_dir.join(LOBBY_SCRIPT_REL));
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

    // A normal setup already fixes what it can see cheaply: zeroed Zombies files, client and lobby script.
    run_setup(&env, no_download(), &|_| {}).unwrap();
    assert_eq!(fs::read(zone.join("zm_zod.ff")).unwrap(), big);
    assert_eq!(fs::read(env.client_exe()).unwrap(), exe);
    assert_eq!(fs::read_to_string(env.server_dir.join(LOBBY_SCRIPT_REL)).unwrap(), LOBBY_SCRIPT);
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
    // A normal game: lobby script present, no menu script, no workshop id.
    assert!(s.join(LOBBY_SCRIPT_REL).is_file());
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
    assert!(!launch_arguments(27017, "").contains(":\\"));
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
    assert!(srv.join(LOBBY_SCRIPT_REL).is_file());
    let all = checks(&env);
    assert!(
        all.iter().any(|c| c.name == "Selected"
            && c.state == CheckState::Ok
            && c.detail.contains("zm_town")
            && c.detail.contains("All-around")),
        "{}",
        format_checks(&all)
    );
    assert!(all.iter().any(|c| c.name == "Mod menu"
        && c.detail.contains("menu for ali,bob")
        && c.detail.contains("god mode")));

    // Workshop map without a mod: fs_game "usermaps", the map's own id.
    let mut s2 = s.clone();
    s2.mod_id.clear();
    let sel = content::select(&env_of(&f, s2.clone()).content(), "zm_town", "").unwrap();
    assert_eq!(
        launch_arguments(27017, &sel.fs_game()),
        "-headless +set fs_game \"usermaps\" +set net_port \"27017\" +set logfile 2 +exec servermaker_zm.cfg"
    );
    assert_eq!(sel.workshop_id(), "1624257987");

    // Everything switched off again: the menu script goes away, a user-edited lobby script stays.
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
            config_text(&s, &official("zm_zod")).unwrap().contains(&format!("set {dvar} ")),
            "config does not set {dvar}"
        );
    }
    // Every action a menu item names is handled, and braces balance.
    let mut actions = Vec::new();
    for line in MENU_SCRIPT.lines().filter(|l| l.contains("self bsm_add(")) {
        // bsm_add(label, "action", arg): the action is the last quoted text before the final argument.
        let body = line.trim().trim_end_matches(';').trim_end_matches(')');
        let (before_last_arg, _) = body.rsplit_once(", ").expect("three arguments");
        let quoted: Vec<&str> = before_last_arg.split('"').collect();
        actions.push(quoted[quoted.len() - 2].to_string());
    }
    assert!(actions.len() > 60, "expected a full menu, found {} items", actions.len());
    for a in actions.iter().filter(|a| *a != "menu" && *a != "target") {
        assert!(MENU_SCRIPT.contains(&format!("case \"{a}\":")), "menu action {a} has no handler");
    }
    for menu in [
        "main", "player", "points", "weapons", "give", "perks", "powerups", "zombies", "round", "map",
        "everyone", "players", "target",
    ] {
        assert!(MENU_SCRIPT.contains(&format!("case \"{menu}\":")), "menu {menu} is not built");
    }
    assert_eq!(MENU_SCRIPT.matches('{').count(), MENU_SCRIPT.matches('}').count());
    assert_eq!(MENU_SCRIPT.matches('(').count(), MENU_SCRIPT.matches(')').count());
    assert!(MENU_SCRIPT.is_ascii());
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
    let cfg = config_text(&Settings::default(), &official("zm_zod")).unwrap();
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
    let cfg = config_text(&s, &official("zm_zod")).unwrap();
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
    let cfg = config_text(&odd, &official("zm_zod")).unwrap();
    assert!(cfg.contains("set bsm_hud_style \"classic\"") && cfg.contains("set bsm_hud_position \"left\""));
    assert!(cfg.contains("set bsm_hud_size \"normal\""));
    // The title is checked like the messages, and kept short.
    for bad in ["a;b", "x".repeat(crate::hud_style::TITLE_MAX + 1).as_str(), "quote\""] {
        let bad = Settings { hud_title: bad.into(), ..Settings::default() };
        assert!(validate_settings(&bad).is_err(), "{:?}", bad.hud_title);
    }
    assert!(config_text(&Settings::default(), &official("zm_zod"))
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
    let cfg = config_text(&s, &official("zm_zod")).unwrap();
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

    // Texts are only written while their switch is on.
    let off = Settings { welcome_on: false, messages_on: false, ..s.clone() };
    let cfg = config_text(&off, &official("zm_zod")).unwrap();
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
    let cfg = config_text(&s, &official("zm_factory")).unwrap();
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
    assert_eq!(
        launch_arguments(27017, ""),
        "-headless +set fs_game \"\" +set net_port \"27017\" +set logfile 2 +exec servermaker_zm.cfg"
    );
    assert!(launch_arguments(27030, "").contains("\"27030\""));
    assert!(launch_arguments(27017, "2631943123").contains("+set fs_game \"2631943123\""));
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
    };
    fs::write(env.run_file(), serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(status(&env).state, State::Stopped);
    assert_eq!(stop(&env, &|_| {}).unwrap(), 0, "must never kill an unrelated process");
    assert!(proc::info(std::process::id()).is_some());
}

#[test]
fn start_refuses_a_busy_port() {
    let f = fake(true, true, true);
    let held = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    let s = Settings { port: held.local_addr().unwrap().port(), ..Default::default() };
    let env = env_of(&f, s);
    run_setup(&env, no_download(), &|_| {}).unwrap();
    let e = start(&env, &|_| {}).unwrap_err().to_string();
    assert!(e.contains("already in use"), "{e}");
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
