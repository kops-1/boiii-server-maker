# Prompt: add the "Graphics" and "In-game" tabs

Paste everything below the line into a new Claude Code session opened in this repository.

---

You are working in **Boiii Server Maker**, a Rust (egui) Windows app that sets up and hosts Black Ops III Zombies dedicated servers for the BOIII client. Read `README.md`, `CONTRIBUTING.md`, `docs/TESTING.md` and `docs/menu-selftest/README.md` first.

## Goal

Add two new sidebar tabs to the main window:

1. **Graphics**: visual enhancements the host can switch on, which every player sees **without installing anything**.
2. **In-game**: quality-of-life HUD/UX features the host can pick one by one, plus **server announcements** and better **save game** controls.

The hard rule for both: **server-side only.** Players join with a stock BOIII client. No Workshop download, no client mod, no file a player has to install. If a feature can only work with something on the player's PC, it does not ship as a feature. At most it can be shown as optional advice (see "Player-side extras" below).

## How the app works today (verify, then build on it)

- Tabs: the `Tab` enum in `crates/bsm-app/src/main_window/main.rs` and the `TABS` array in `crates/bsm-app/src/main_window/pages/mod.rs`. Each tab has one file in `pages/`. `pages/cheats.rs` is the closest model: `card(...)`, `switch_row(...)`, `muted(...)` widgets, and a restart banner when the server is running.
- Settings: `crates/bsm-core/src/settings.rs` (`Settings`, `Preset`, both `#[serde(default)]`). `any_script_option()` decides whether the in-game script is installed at all.
- Server config: `config_text()` in `crates/bsm-core/src/server/config.rs` writes `set bsm_* "..."` dvars. `cfg_quote()` rejects quotes, backslashes, semicolons and line breaks. Note `rcon_password ""`: remote console is **off** on purpose.
- In-game script: `crates/bsm-core/assets/servermaker_menu.gsc`, installed to `boiii\custom_scripts\zm\servermaker_menu.gsc` by `install_scripts()` **only while an option is on**. Everything off means a normal game with no extra script. Keep that invariant.
- The script already uses `NewClientHudElem`/`SetText` (menu HUD), `iprintlnbold`, `LogPrint`, and BOIII's `writefile`/`readfile`/`fileexists` (saves in `<server>\boiii\scriptdata\servermaker\save_<slot>.txt`, format in `crates/bsm-core/src/saves.rs`).
- Saves: slots `1`, `2`, `3`, `auto`; autosave each round (`bsm_autosave`); continue on start (`bsm_autoload`). The Host tab has the "Saved games" card.
- The main UI, the classic UI (`crates/bsm-app/src/classic.rs`) and the CLI (`crates/bsm-app/src/cli.rs`) share `bsm-core`. Consider all three.

## Phase 1: research (do this before writing code)

Find what is actually possible server-side on BOIII/T7. Use web search, and read the base game's own scripts if the Black Ops III Mod Tools are installed (`<game>\share\raw\scripts\...`), which is the most reliable reference for which GSC functions exist.

Leads to check. These are leads, not facts; confirm each one:

- BOIII and its forks/successors on GitHub: how `custom_scripts` loading works, and which extra GSC functions BOIII adds (file I/O, chat or command hooks, anything for HUD).
- T7 GSC references and tools: function lists and API dumps, decompiled base scripts, compiler projects (for example shiversoftdev's t7-compiler and Ate47's atian-cod-tools), and per-function references such as Zeroy's.
- Modding communities: ModMe forums, UGX-Mods, DevRaw, BO3 modding Discords, r/CODZombies, and server-script/menu projects that run on BOIII dedicated servers.
- Popular Workshop mods (for example "All-around Enhancement") and client graphics packs, **only as a source of ideas**. Their own features need a client download, so do not copy them in.

For **Graphics**, check in particular:

- Which visual changes a server script can trigger that the client already has: lighting states (`util::set_lighting_state`), exposure banks, world fog banks, vision sets already registered by the map/base game (`visionset_mgr`), sun and sky changes. Watch for the catch: vision sets must be registered on both server and client at load, so a server can only switch to ones the map's own client scripts registered. Activating an unregistered one may desync or crash.
- Which of these differ per map, and how to detect at runtime that a map supports one, so the script can skip quietly instead of erroring.
- Whether any client render dvar can be pushed from the server on BOIII. Assume no until proven.

For **In-game**, check in particular:

- HUD elements that work with stock assets: font strings, bars, shaders that ship with the base game.
- Whether BOIII exposes player chat to GSC (for `!save`-style commands). If not, use menu entries and button combos instead.
- How to print to everyone (`IPrintLnBold`, `IPrintLn`, HUD banners) and how long each text can be.

**Deliverable of phase 1:** write `docs/research/serverside-features.md`. For each candidate give: what it does, how (function/dvar), source link, server-side only (yes/no/unknown), works on which maps, risk, and effort. Then **stop and show me the shortlist** for each tab, so I can pick which features to build. Do not implement anything I did not pick.

## Phase 2: build what I picked

### Graphics tab (`pages/graphics.rs`)

Candidate options (keep only the ones research proves and I pick):

- Visual presets built only from what the map already has, for example "Default", "Brighter", "Darker / horror", "Clear (less fog)", "Night" where the map has a matching lighting state, exposure bank or fog bank.
- Per-map availability: show which presets the selected map supports. Unsupported ones are greyed out with a short reason, never silently broken.
- Optional timed change (for example switch to night from round N), only if it can be done safely.

### In-game tab (`pages/ingame.rs`)

Each item is its own switch, off by default:

- **HUD:** zombies left this round, own health number or bar, round timer and total game time, round-start banner with the round number.
- **Feed messages:** player joined/left, player down/revived, optionally power-up dropped.
- **Announcements:** a welcome message shown on spawn (custom text); rotating messages with an interval in minutes; a "restarting in N seconds" countdown before the app stops or restarts the server, including the Workshop rotation restart; and a **live "Send to all players" box** while the server is running.
- **Save game:**
  - A "Save now" button in the app while the server runs (choose slot 1-3).
  - Announce to everyone when a save or load happens.
  - Autosave every N rounds (generalise today's every-round switch; keep the `auto` slot).
  - Save automatically before the app stops or restarts the server.
  - Who may save from in game: everyone, or the same name list as the mod menu.
  - Optional in-game quick save for allowed players without opening the full menu (button combo, or chat command if research says chat is readable).

### Live commands to a running server

Announcements and "Save now" need the app to talk to a running server. Keep rcon off. Preferred design: a command file the script polls (for example `boiii\scriptdata\servermaker\commands.txt` with lines `<seq>;<command>;<argument>`), using the `writefile`/`readfile`/`fileexists` functions the saves already use. The script remembers the last sequence number it ran and writes an acknowledgement file, so the app can show "delivered" or "not delivered". Put the app side in a new `bsm-core` module with unit tests for the format. If research shows a better local-only channel, explain why before using it.

### Rules for the code

- New settings go in `Settings` with `#[serde(default)]`, so old `settings.json` files still load. Add them to `Preset` where it makes sense (graphics preset and HUD switches: yes; live text: no).
- New dvars use the `bsm_` prefix and are documented in the script's header comment, like the existing ones.
- Free text (welcome message, announcements) goes through `cfg_quote` or a stricter validator, with a length limit and a clear error in the UI. Decide a separator for multiple messages that `cfg_quote` allows.
- Update `any_script_option()` (or split it per script) so the invariant holds: nothing on means no script in the server folder.
- Script layout: keep each script about one thing. Either extend `servermaker_menu.gsc` or add `servermaker_hud.gsc` / `servermaker_visuals.gsc` installed and removed the same way. Keep the save code in one place and do not duplicate it.
- Every in-game feature must fail quietly on maps that lack what it needs: no script errors, no stopped threads.
- Do not change the save file format in a way that breaks existing saves. If you extend it, old files must still load, with a test.
- Start-time options show the existing restart banner when the server is running. Live actions are enabled only while the server runs and the script has loaded (`bsm_loaded`).
- CLI: add flags for the new options and commands such as `bsm.exe say "text"` and `bsm.exe save 1`. Classic UI: add the options if they fit, or state in the PR why not.
- Copy no code from other mods or menus; this repo is MIT. Credit ideas in the research document only.
- No new dependencies unless needed; explain any you add.

### Player-side extras (advice only, optional)

If research finds useful client console settings (for example field of view or an FPS cap) that a player can paste once into the BOIII console without installing anything, you may add a "Copy player command" button on the Graphics tab, like the arrow-key command on the Cheats tab. Label it clearly as optional and per player. Verify every dvar against BOIII first.

## Testing and checks

- `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` must pass.
- Unit tests for: new config lines, text validation, old settings files loading with defaults, `any_script_option()`, the command-file format, and the save format compatibility if touched.
- In-game: extend the self-test harness in `docs/menu-selftest/` to run the new script functions on a bot, and check the hidden console for compile errors (`read-console.ps1`). Test an official map, a Workshop map and a map with a mod.
- Update `docs/TESTING.md` honestly: say what was tested in game and what was not (for example, anything that needs a real player's screen or rounds to start).
- Update `README.md` (features table) and `installer/README.txt` (user guide) for the new tabs.

## Out of scope

- Anything that needs players to download or install something, including Workshop mods, ReShade, texture packs and client DLLs.
- Turning on rcon, or anything that opens a new network port.
- Changing firewall, router or system settings.

## Working style

- Leave unrelated uncommitted changes alone.
- Do not commit or open a PR until I ask. When I do, add no Claude or AI attribution lines.
- When you finish, list what works server-side, what was dropped and why, and what still needs a real-player test.
