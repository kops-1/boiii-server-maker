//! The whole window without a screen: every page is drawn in both languages
//! and in different sizes, by an [`App`] that starts no threads and reads
//! nothing from this PC.

use crate::i18n::{self, shape};
use crate::pages::Picker;
use crate::*;
use bsm_core::content::Kind;
use bsm_core::left_out::{self, Cause, Part};
use bsm_core::netcheck::Listing;
use bsm_core::saves::SavedPlayer;
use bsm_core::server::{CheckState, Culprit, How};
use bsm_core::settings::Preset;
use egui::accesskit::{Node, NodeId, Role};
use egui::{Context, Event, FullOutput, Key, Modifiers, RawInput, Rect, Shape, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

const LOW: Vec2 = egui::vec2(SMALLEST[0], SMALLEST[1]);
const USUAL: Vec2 = egui::vec2(1120.0, 800.0);

const TABS: [Tab; 11] = [
    Tab::Host,
    Tab::Rules,
    Tab::Mods,
    Tab::Cheats,
    Tab::Graphics,
    Tab::InGame,
    Tab::Friends,
    Tab::Automation,
    Tab::Scores,
    Tab::Setup,
    Tab::Log,
];

fn player(slot: u8, name: &str) -> Player {
    let id = format!("7656119800000000{slot}");
    Player { slot, id, name: name.into(), ping: Some(48), public_peer: false, different_public_ip: false }
}

fn status(state: State, players: usize) -> Status {
    let info =
        [("mapname", "zm_zod".into()), ("sv_maxclients", "8".into()), ("clients", players.to_string())];
    Status {
        state,
        pid: Some(1),
        port: 27017,
        managed: true,
        info: info.into_iter().map(|(key, value)| (key.to_string(), value)).collect(),
        log: None,
        stopped_by: None,
        warnings: Vec::new(),
    }
}

/// A window with something in every list, and long names.
fn full() -> App {
    let mut s = Settings {
        server_name: "Friday night zombies with everybody from the old school".into(),
        password: "brains".into(),
        max_players: 8,
        menu: true,
        live: true,
        welcome_on: true,
        messages_on: true,
        save_menu_players_only: true,
        map_look: "bw".into(),
        rotation: vec!["zm_zod".into(), "zm_town_reimagined".into()],
        script_mods: vec!["Better mystery box".into()],
        discord_webhook: "not an address".into(),
        announce_minutes: 15,
        ..Settings::default()
    };
    s.rules.weapon_set = "smg".into();
    s.rules.welcome = "Hello".into();
    s.continue_save = "1".into();
    let preset = Preset { map: "zm_town_reimagined".into(), ..s.to_preset() };
    s.presets.insert("Friday night with everybody".into(), preset);

    let item = |kind, id: &str, name: &str, title: &str| Item {
        kind,
        id: id.into(),
        name: name.into(),
        title: title.into(),
        path: PathBuf::new(),
    };
    let long = "TOWN REIMAGINED: the remastered edition with new weapons and perks";
    let mut app = App::with(s, Tab::Host);
    app.discovered = true;
    app.discovery = Discovery {
        checks: vec![Check {
            name: "Server files",
            state: CheckState::Missing,
            detail:
                r"C:\Program Files (x86)\Steam\steamapps\common\Call of Duty Black Ops III\UnrankedServer"
                    .into(),
        }],
        maps: vec![
            item(Kind::OfficialMap, "", "zm_zod", "Shadows of Evil"),
            item(Kind::WorkshopMap, "123", "zm_town_reimagined", long),
        ],
        mods: vec![item(Kind::Mod, "456", "mod", long)],
        script_mods: vec![ScriptMod {
            name: "Better mystery box".into(),
            folder: PathBuf::new(),
            files: vec!["custom_scripts/zm/box.gsc".into()],
            changes: Vec::new(),
            needs: Vec::new(),
        }],
        by_hand: vec!["by_hand.gsc".into()],
        server_dir:
            r"C:\Program Files (x86)\Steam\steamapps\common\Call of Duty Black Ops III\UnrankedServer".into(),
        ..Discovery::default()
    };
    for map in ["zm_zod", "zm_town_reimagined"] {
        app.pictures.insert(map.into(), None); // or it looks for a file
    }
    app.status = Some(status(State::Running, 2));
    app.players = vec![player(0, "Alex"), player(1, "A player with a long name")];
    app.vitals = Some(Vitals { memory: 3 << 30, started: 1 });
    app.banned = vec![Banned { id: "1".into(), name: "Somebody".into(), when: 0 }];
    app.update = Some("9.9.9".into());
    app.live = Some(LiveStatus { map: "zm_zod".into(), round: 12, players: 2, age: Duration::ZERO });
    app.settings_error = Some("The password must not contain spaces.".into());
    app.started_with = Some(Settings::default());
    app.mended = Some(Mended { frozen: false, at: 1, times: 3 });
    app.newer = vec![Newer { title: long.into(), id: "123".into(), here: true }];
    app.script_errors = vec![(
        ScriptError {
            file: "custom_scripts/zm/box.gsc".into(),
            line: 12,
            text: "unknown function".into(),
            stops: false,
        },
        Some("Better mystery box".into()),
    )];
    app.saves = ["1", "auto"]
        .map(|slot| Save {
            slot: slot.into(),
            map: "zm_zod".into(),
            round: 24,
            power: true,
            players: vec![SavedPlayer {
                name: "Alex".into(),
                points: 12500,
                weapons: vec!["ar_standard".into()],
                perks: 4,
            }],
            when: 1,
        })
        .into();
    let address = |ip: &str, kind| net::Addr { ip: ip.parse().unwrap(), kind, adapter: "Ethernet".into() };
    app.addresses =
        vec![address("192.168.1.20", net::AddrKind::Lan), address("26.1.2.3", net::AddrKind::Radmin)];
    app.net_findings = Some(vec![(Level::Warn, "The BOIII server list did not answer.".into())]);
    app.log = vec!["--- Start server ---".into(), "ERROR: something".into()];
    app
}

/// A new PC, where nothing has been done yet.
fn new_pc() -> App {
    let mut app = App::with(Settings::default(), Tab::Host);
    app.discovered = true;
    app.pictures.insert(app.settings.map.clone(), None);
    app.status = Some(status(State::Stopped, 0));
    app
}

struct Screen {
    ctx: Context,
    size: Vec2,
    time: f64,
}

impl Screen {
    fn new(size: Vec2) -> Self {
        let ctx = Context::default();
        apply_style(&ctx);
        egui_extras::install_image_loaders(&ctx);
        ctx.enable_accesskit();
        Screen { ctx, size, time: 0.0 }
    }

    fn frame(&mut self, app: &mut App, events: Vec<Event>) -> FullOutput {
        self.time += 1.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..RawInput::default()
        };
        self.ctx.run(input, |ctx| app.draw(ctx, &mut Vec::new()))
    }

    /// The picture after sizes and fades have settled.
    fn settled(&mut self, app: &mut App) -> FullOutput {
        for _ in 0..4 {
            self.frame(app, Vec::new());
        }
        self.frame(app, Vec::new())
    }
}

fn press(key: Key) -> Vec<Event> {
    vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
}

fn nodes(output: FullOutput) -> Vec<(NodeId, Node)> {
    output.platform_output.accesskit_update.expect("a tree").nodes
}

/// What somebody can use, in contrast to text and frames.
fn is_control(node: &Node) -> bool {
    use Role::*;
    let roles = [Button, CheckBox, RadioButton, SpinButton, TextInput, MultilineTextInput, ComboBox, Slider];
    roles.contains(&node.role()) || node.is_selected().is_some()
}

/// Every text in the picture, with where it is and what of it is seen.
fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect, Rect)> {
    fn add(shape: &Shape, clip: Rect, all: &mut Vec<(String, Rect, Rect)>) {
        match shape {
            Shape::Text(text) if !text.galley.text().trim().is_empty() => {
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                all.push((text.galley.text().into(), rect, clip));
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| add(shape, clip, all)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for shape in shapes {
        add(&shape.shape, shape.clip_rect, &mut all);
    }
    all
}

/// What is cut off at a side, or lies on something else.
fn mistakes(output: FullOutput, size: Vec2, sketch: bool) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let texts = texts(&output.shapes);
    for (n, (text, rect, clip)) in texts.iter().enumerate() {
        if rect.left() < clip.left() - 1.0 || rect.right() > clip.right().min(size.x) + 1.0 {
            found.insert(format!("cut off: {text:?} {rect:?} in {clip:?}"));
        }
        // Every card and notice ends 15 points before the window does.
        if rect.left() > 200.0 && rect.right() > size.x - 15.0 {
            found.insert(format!("in the margin: {text:?} {rect:?}"));
        }
        for (other, place, hidden) in texts.iter().skip(n + 1) {
            // The sketch of a player's screen is no text to read.
            let both = rect.shrink(2.0).intersect(place.shrink(2.0)).intersect(*clip).intersect(*hidden);
            if !sketch && both.is_positive() {
                found.insert(format!("{text:?} {rect:?} lies on {other:?} {place:?}"));
            }
        }
    }
    let controls: Vec<(String, Rect)> = nodes(output)
        .into_iter()
        .filter(|(_, node)| is_control(node))
        .filter_map(|(_, node)| {
            let b = node.bounds()?;
            let rect = Rect::from_min_max(
                egui::pos2(b.x0 as f32, b.y0 as f32),
                egui::pos2(b.x1 as f32, b.y1 as f32),
            );
            Some((node.name().unwrap_or_default().to_string(), rect))
        })
        .collect();
    for (n, (name, rect)) in controls.iter().enumerate() {
        if rect.left() < 0.0 || rect.right() > size.x - 15.0 {
            found.insert(format!("outside: {name:?} {rect:?}"));
        }
        for (other, place) in &controls[n + 1..] {
            let page = rect.left() > 200.0 && place.left() > 200.0;
            if page && rect.shrink(1.0).intersects(place.shrink(1.0)) {
                found.insert(format!("{name:?} {rect:?} lies on {other:?} {place:?}"));
            }
        }
    }
    found
}

#[test]
fn every_page_fits_into_the_smallest_window_in_both_languages() {
    let _turn = i18n::in_language("en");
    let mut found = Vec::new();
    for size in [LOW, USUAL] {
        let mut screen = Screen::new(size);
        for language in ["en", "ar"] {
            i18n::set_language(language);
            for (state, mut app) in [("full", full()), ("new", new_pc())] {
                for tab in TABS {
                    app.tab = tab;
                    let output = screen.settled(&mut app);
                    for mistake in mistakes(output, size, tab == Tab::InGame) {
                        found.push(format!("{} {language} {state} {}: {mistake}", size.x, tab as usize));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "{} mistakes:\n{}", found.len(), found.join("\n"));
}

#[test]
fn a_screen_reader_gets_arabic_letters_in_their_usual_order() {
    let _turn = i18n::in_language("ar");
    let mut screen = Screen::new(USUAL);
    let mut app = full();
    for tab in TABS {
        app.tab = tab;
        for (_, node) in nodes(screen.settled(&mut app)) {
            let name = node.name().unwrap_or_default();
            // `shape` makes other letters for the picture, from the last one to the first.
            let drawn = name.chars().any(|c| shape::is_rtl(c) && !('\u{0600}'..='\u{06FF}').contains(&c));
            assert!(!(is_control(&node) && drawn), "page {}: {name}", tab as usize);
        }
    }
    let output = screen.settled(&mut app);
    let host = i18n::tl("Host");
    assert!(nodes(output).iter().any(|(_, node)| node.name().is_some_and(|n| n.starts_with(&host))));
}

#[test]
fn the_tab_key_reaches_every_control_of_every_page() {
    let _turn = i18n::in_language("en");
    let mut off = full();
    off.status = Some(status(State::Stopped, 0));
    off.players.clear();
    off.settings.autosave = false;
    for mut app in [full(), off] {
        for tab in TABS {
            app.tab = tab;
            let mut screen = Screen::new(LOW);
            let all: Vec<_> = nodes(screen.settled(&mut app))
                .into_iter()
                .filter(|(_, node)| is_control(node) && !node.is_disabled())
                .collect();
            let mut reached = BTreeSet::new();
            for _ in 0..all.len() + 8 {
                let output = screen.frame(&mut app, press(Key::Tab));
                reached.extend(output.platform_output.accesskit_update.map(|tree| tree.focus.0));
            }
            let missed: Vec<_> =
                all.iter().filter(|(id, _)| !reached.contains(&id.0)).filter_map(|(_, n)| n.name()).collect();
            assert!(missed.is_empty(), "page {}: {missed:?}", tab as usize);
        }
    }
}

#[test]
fn the_bottom_of_the_sidebar_and_the_buttons_of_a_dialog_stay_in_a_low_window() {
    let _turn = i18n::in_language("en");
    for language in ["en", "ar"] {
        i18n::set_language(language);
        let mut screen = Screen::new(LOW);
        let mut app = full();
        let output = screen.settled(&mut app);
        for wanted in ["9.9.9", VERSION] {
            let texts = texts(&output.shapes);
            let (_, rect, clip) = texts.iter().find(|(text, ..)| text.contains(wanted)).expect(wanted);
            assert!(clip.contains_rect(*rect) && rect.bottom() < LOW.y, "{wanted}: {rect:?}");
        }
        let text = "A long explanation that takes a line of its own.\n".repeat(60);
        app.dialog = Some(Dialog { text, ..Dialog::about_the_server(true) });
        let nodes = nodes(screen.settled(&mut app));
        let cancel = i18n::tl("Cancel");
        let (_, node) = nodes.iter().find(|(_, node)| node.name() == Some(&cancel)).expect("Cancel");
        let bounds = node.bounds().unwrap();
        assert!(bounds.y0 > 0.0 && bounds.y1 < f64::from(LOW.y), "{bounds:?}");
    }
}

#[test]
fn a_page_chosen_with_the_keyboard_comes_into_sight_in_the_list() {
    let _turn = i18n::in_language("en");
    let mut screen = Screen::new(LOW);
    let mut app = full();
    let log = |output: &FullOutput| {
        let texts = texts(&output.shapes);
        texts
            .iter()
            .any(|(text, rect, clip)| text == "Log" && rect.left() < 200.0 && clip.contains_rect(*rect))
    };
    assert!(!log(&screen.settled(&mut app)), "it is further down");
    app.tab = Tab::Log;
    for _ in 0..4 {
        screen.settled(&mut app);
    }
    assert!(log(&screen.settled(&mut app)));
}

#[test]
fn the_map_gallery_fits_into_the_smallest_window() {
    let _turn = i18n::in_language("en");
    let mut screen = Screen::new(LOW);
    let mut app = full();
    app.picker = Some(Picker::Rotation);
    let output = screen.settled(&mut app);
    let all = Rect::from_min_size(egui::Pos2::ZERO, LOW);
    for wanted in ["Done", "More maps"] {
        let texts = texts(&output.shapes);
        let (_, rect, _) = texts.iter().find(|(text, ..)| text.contains(wanted)).expect(wanted);
        assert!(all.contains_rect(*rect), "{wanted}: {rect:?}");
    }
}

#[test]
fn a_long_job_does_not_draw_the_window_all_the_time() {
    let _turn = i18n::in_language("en");
    let mut screen = Screen::new(USUAL);
    let mut app = new_pc();
    app.busy = Some("Setup".into());
    app.net_check_running = true;
    for tab in [Tab::Host, Tab::Friends] {
        app.tab = tab;
        app.dialog = None;
        let wait = |output: FullOutput| output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        let delay = wait(screen.settled(&mut app));
        assert!(delay >= Duration::from_millis(200) && delay <= Duration::from_secs(1), "{delay:?}");
        app.dialog = Some(Dialog::notice("Go public", "Go on?"));
        let delay = wait(screen.settled(&mut app));
        assert!(delay > Duration::from_secs(60), "it waits for an answer: {delay:?}");
    }
}

#[test]
fn what_cannot_be_taken_back_is_asked_about_first() {
    let _turn = i18n::in_language("en");
    let ctx = Context::default();
    let mut app = full();
    let asks = |app: &mut App, action: Action| {
        app.ask_or_perform(&ctx, action);
        app.dialog.as_ref().map(|d| (d.title.clone(), d.text.clone(), d.yes)).unwrap_or_default()
    };
    let dropped =
        "2 players are in the game. They are dropped, and the game is lost unless it was saved.".to_string();
    assert_eq!(asks(&mut app, Action::Stop), ("Stop the server?".into(), dropped.clone(), "Stop server"));
    assert_eq!(asks(&mut app, Action::Restart), ("Restart the server?".into(), dropped, "Restart now"));
    app.status = Some(status(State::Running, 1));
    assert!(asks(&mut app, Action::Stop).1.starts_with("One player is in the game."));
    let save = asks(&mut app, Action::DeleteSave("1".into()));
    assert_eq!(save.1, "Slot 1, round 24 on Shadows of Evil. This cannot be undone.");
    assert_eq!(asks(&mut app, Action::RemoveScriptMod("Box".into())).0, "Remove Box?");
    assert!(app.busy.is_none() && app.saves.len() == 2, "nothing has happened yet");

    let name = "Friday night with everybody";
    let answer = |app: &mut App, yes: Option<bool>| {
        asks(app, Action::DeletePreset(name.into()));
        assert!(app.agreed_to().is_none(), "no answer yet");
        let reply = app.dialog.take().and_then(|dialog| dialog.reply).unwrap();
        if let Some(yes) = yes {
            reply.send(yes).unwrap();
        }
        drop(reply);
        app.agreed_to()
    };
    assert!(answer(&mut app, Some(false)).is_none() && app.asked.is_none());
    assert!(answer(&mut app, None).is_none() && app.asked.is_none(), "another message took its place");
    let agreed = answer(&mut app, Some(true)).expect("yes");
    app.perform(&ctx, agreed);
    assert!(app.settings.presets.is_empty());
}

#[test]
fn nobody_is_asked_about_a_server_without_players() {
    let _turn = i18n::in_language("en");
    let mut app = full();
    app.status = Some(status(State::Running, 0));
    // A job is running already, so that none starts here.
    app.busy = Some("Setup".into());
    for action in [Action::Stop, Action::Restart] {
        app.ask_or_perform(&Context::default(), action);
        assert!(app.dialog.is_none());
    }
}

#[test]
fn a_new_user_sees_the_first_steps_and_what_windows_asks() {
    let _turn = i18n::in_language("en");
    let mut app = App::with(Settings::default(), Tab::Host);
    let game_dir = Some(PathBuf::from("game"));
    app.tx.send(Message::Discovered(Discovery { game_dir, ..Discovery::default() })).unwrap();
    app.handle_messages(&Context::default());
    assert!(app.tab == Tab::Host);
    app.pictures.insert(app.settings.map.clone(), None);
    app.status = Some(status(State::Starting, 0));
    let mut screen = Screen::new(USUAL);
    let mut shows = |app: &mut App, words: &str| {
        texts(&screen.settled(app).shapes).iter().any(|(text, ..)| text.contains(words))
    };
    assert!(shows(&mut app, "First steps"));
    assert!(shows(&mut app, "whether boiii.exe may use the network, choose Allow"));
    app.settings.guide_done = true;
    assert!(!shows(&mut app, "choose Allow"), "not at every start");
}

fn finished_game() -> Game {
    let mut game = Game::default();
    (game.map, game.round) = ("zm_zod".into(), 12);
    let name = "Alex".into();
    game.players = vec![scores::PlayerScore { name, kills: 1200, points: 9000, downs: 2, headshots: 90 }];
    game
}

/// What the window can show at some time, beside [`full`] and [`new_pc`].
fn moments() -> Vec<Box<App>> {
    let with = |change: &dyn Fn(&mut App)| {
        // Boxed: so many windows are too much for the stack.
        let mut app = Box::new(full());
        app.settings.continue_save.clear();
        app.settings.show_all_tools = true;
        change(&mut app);
        app
    };
    let mut all = vec![Box::new(full()), Box::new(new_pc()), with(&|_| {})];

    // Lists that are empty, and what the program is busy with.
    all.push(with(&|app| {
        app.players.clear();
        app.banned.clear();
        app.saves.clear();
        app.discovery.maps.clear();
        app.discovery.mods.clear();
        app.discovery.script_mods.clear();
        app.log.clear();
        app.net_check_running = true;
        app.busy = Some("Go public".into());
    }));

    // The server: gone, loading, crashed, and for whom it is open.
    all.push(with(&|app| {
        app.status = Some(status(State::Stopped, 0));
        app.players.clear();
        app.settings.use_playit = true;
        app.settings.playit_address = "no port".into();
        app.settings.script_mods.push("Gone".into());
        app.settings.mod_id = "789".into();
        app.settings.menu_players = "Alex".into();
    }));
    let now = Instant::now();
    for (minutes, warnings) in [(0, 0), (1, 1), (2, 0), (7, 2)] {
        all.push(with(&|app| {
            let mut loading = status(State::Starting, 0);
            loading.warnings = vec!["file missing".into(); warnings];
            let since = now.checked_sub(Duration::from_secs(60 * minutes)).unwrap_or(now);
            app.seen = Seen::next(None, &loading, since);
            app.status = Some(loading);
        }));
    }
    all.push(with(&|app| {
        app.seen = Seen::next(None, &status(State::Starting, 0), now);
        app.status = Some(Status { log: Some("server.log".into()), pid: None, ..status(State::Stopped, 0) });
        app.discovered = false;
    }));
    let hows = [How::Mistake, How::Crash, How::GameError { files: true }];
    let files = ["scripts/box.gsc", "", "custom_scripts/zm/servermaker_hud.gsc", "custom_scripts/zm/own.gsc"];
    let parts = [None, Some(Part::Menu), Some(Part::ScriptMod("Better mystery box".into()))];
    for (n, file) in files.into_iter().enumerate() {
        all.push(with(&|app| {
            let error =
                ScriptError { file: file.into(), line: 12, text: "unknown function".into(), stops: true };
            let part = parts[n % 3].clone();
            let stopped_by = Some(Culprit { error, part, how: hows[n % 3], report: None });
            app.status = Some(Status { stopped_by, ..status(State::Starting, 0) });
        }));
    }
    let states =
        [Listing::Listed, Listing::Missing, Listing::Unavailable, Listing::Unverified, Listing::NoReply];
    for (n, state) in states.map(Some).into_iter().chain([None]).enumerate() {
        for (address, works) in
            [("203.0.113.7:27017", false), ("123456789012", false), ("123456789012", true)]
        {
            all.push(with(&|app| {
                app.public =
                    Some(Opening { discover: n > 2, address: address.into(), port: 27017, mapping: None });
                app.settings.listed = n % 2 == 0;
                app.listing.state = state;
                app.listing.listed_after_join = n == 0;
                app.code_works = works;
                app.old_invite = Some("203.0.113.8:27017".into());
                app.players[0].public_peer = n < 4;
                app.players[0].different_public_ip = n < 2;
                app.mended = Some(Mended { frozen: true, at: 1, times: n as u32 });
                app.newer[0].here = false;
            }));
        }
    }

    // What the program is busy with, and what it has written down.
    all.push(with(&|app| {
        app.pending_public = Some(PendingPublic::new(app.settings.clone(), ServerTool::Installing));
        app.status = Some(status(State::Stopped, 0));
        app.recap = Some(scores::Recap { map: "zm_zod".into(), round: 12, best_round: 24, headshots: 120 });
        app.scores = vec![finished_game(); 4];
        app.unread = Some("read settings.json: in use".into());
    }));
    all.push(with(&|app| {
        app.scores_by_player = true;
        app.scores = vec![finished_game()];
    }));
    let folder = std::env::temp_dir().join(format!("bsm-left-out-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for part in [Part::Menu, Part::Hud, Part::Players, Part::ScriptMod("Better mystery box".into())] {
        left_out::add(&folder, &part, "servermaker.gsc, line 12: unknown function", Cause::Crash).unwrap();
    }
    let out = left_out::list(&folder, &full().settings);
    std::fs::remove_dir_all(&folder).unwrap();
    all.push(with(&|app| app.left_out = out.clone()));

    // Pictures of maps to choose from, questions, and what is said for a moment.
    for picker in [Picker::Map, Picker::Rotation] {
        all.push(with(&|app| app.picker = Some(picker)));
    }
    let ctx = Context::default();
    let asked: [fn() -> Action; 6] = [
        || Action::Stop,
        || Action::Restart,
        || Action::DeleteSave("auto".into()),
        || Action::DeletePreset("Friday night with everybody".into()),
        || Action::RemoveScriptMod("Better mystery box".into()),
        || Action::DeleteSave("1".into()),
    ];
    for action in asked {
        all.push(with(&|app| app.ask_or_perform(&ctx, action())));
    }
    all
}

/// Latin words that are right in an Arabic window, and why.
const LATIN: [(&str, &str); 9] = [
    (
        "names",
        "BOIII Boiii Server Maker English Steam Windows Discord GitHub Radmin VPN Playit ReShade Black Ops III \
         Zombies DLC GobbleGum Pack Punch Ray Gun Shadows Evil Kino der Toten Turned Call Duty Unranked \
         Dedicated steamcmd UDP UPnP NAT PMP",
    ),
    ("in this test", "Alex Sam Smith Reimagined Friday night with everybody Better mystery box zm town reimagined \
         brains unknown function file missing in use"),
    ("files, addresses and commands", "exe gsc zip json host port https com api webhooks webhook playit boiii connect password status"),
    ("in the program's folders", "Program Files steamapps common UnrankedServer servermaker hud own hand settings"),
    ("typed in the chat of the game", "help round stats players give NAME POINTS stuck save load"),
    ("keys", "Esc Ctrl Enter Page Down AIM FIRE USE MELEE"),
    (
        "in the menus of the game, of Discord and of Steam, which are in English there too",
        "Social Friends Options Players Edit Channel Integrations Webhooks New Webhook Copy URL discord Properties \
         Installed Verify auto",
    ),
    (
        "what BOIII says",
        "Could not reach your friend Offline response Missing map workshop dependencies Invalid protocol sub Bad \
         name different clientfields Connecting The the menus party",
    ),
    ("what the game shows", "ROUND Power Max Ammo joined left"),
];

/// Whole texts that are in English on purpose.
fn stays_english(text: &str) -> bool {
    let sketch =
        ["Zombies left", "Health", "Round time", "Game time", "Server restarting in 10", "Alex revived Sam"];
    let sent = ["Server restarts in 5 minutes", "Last round, then we change the map", "Good game!"];
    // The invite goes to friends as it is, and the log is in English.
    let invite = text.starts_with("Friend code 1") || text.starts_with("Welcome to the server!");
    invite || sketch.contains(&text) || sent.contains(&text) || text.starts_with("--- Start server ---")
}

#[test]
fn no_text_of_the_window_is_left_in_english() {
    let _turn = i18n::in_language("ar");
    let mut screen = Screen::new(USUAL);
    let mut english: BTreeMap<String, String> = BTreeMap::new();
    let known: BTreeSet<&str> = LATIN.iter().flat_map(|(_, words)| words.split_whitespace()).collect();
    for (number, mut app) in moments().into_iter().enumerate() {
        // Names without a word that could be left in English by mistake.
        app.settings.server_name = "Friday".into();
        app.discovery.maps.iter_mut().skip(1).for_each(|map| map.title = "Reimagined".into());
        app.discovery.mods.iter_mut().for_each(|one| one.title = "Reimagined".into());
        app.newer.iter_mut().for_each(|newer| newer.title = "Reimagined".into());
        app.players.iter_mut().skip(1).for_each(|player| player.name = "Sam".into());
        app.banned.iter_mut().for_each(|banned| banned.name = "Smith".into());
        let wanted: &[Tab] = if number < 5 { &TABS } else { &[Tab::Host, Tab::Friends, Tab::Scores] };
        for &tab in wanted {
            app.tab = tab;
            // The first picture says all but how high the header is.
            screen.frame(&mut app, Vec::new());
            let output = screen.frame(&mut app, Vec::new());
            let mut shown: Vec<String> = texts(&output.shapes).into_iter().map(|(text, ..)| text).collect();
            shown.extend(nodes(output).iter().filter_map(|(_, node)| node.name().map(str::to_string)));
            for text in shown.into_iter().filter(|text| !stays_english(text)) {
                for word in text.split(|c: char| !c.is_ascii_alphabetic()).filter(|word| word.len() > 2) {
                    if !known.contains(word) {
                        english.entry(word.to_string()).or_insert_with(|| text.clone());
                    }
                }
            }
        }
    }
    assert!(english.is_empty(), "{english:#?}");
}
