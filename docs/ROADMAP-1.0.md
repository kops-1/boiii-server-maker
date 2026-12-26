# Boiii Server Maker 1.0 release plan

**One click on Go public.** The app gets the missing files, starts a Zombies map and handles networking in the background. Anyone with the map and a compatible BOIII client can find the server in the public Internet list, select **Join** and play.

Start with the app and a Steam copy of Black Ops III Zombies on Windows 10 or 11 x64. The goal is no manual downloads, router configuration or account for the host. Players use the regular BOIII list without a separate client, code or paid service.

For strict CGNAT, the [experimental game gateway](GATEWAY.md) supports an embedded community directory and optional private pairing. The directory has no approved hosts yet. Before release, verify a real list join from a second network and measure in-game latency on mobile data. A successful gateway ping alone does not meet either requirement. See the [agent guide and evidence](research/community-gateways.md).

**Two checks decide whether 1.0 can ship.** Start them in parallel and repeat both on the final packages.

| What has to work | What happens today | First proof |
| --- | --- | --- |
| Public play on mobile data | PCP and automatic list checks pass local simulations. Without a mapping the app tries native heartbeats and checks the server ID while registering a backup friend code. The [mobile test](TESTING.md#friend-code-4g5g) used a scripted player on the same PC. | Host on 4G and 5G, including a confirmed carrier-grade NAT (CGNAT) connection. A stranger on another network joins from the public list and plays a round. |
| One click from a fresh install | The [header button](../crates/bsm-app/src/main_window/actions.rs) requests Steam files and resumes automatically. A real fresh install still needs testing. | A first-time host starts with no dedicated server or BOIII files. One press takes them from the Host page to public play without help. |

## 1. Prove public play on 4G and 5G first

[BOIII 3.1’s browser](https://github.com/Ezz-lol/boiii-free/blob/v3.1.0/src/client/steam/interfaces/matchmaking_servers.cpp) queries the addresses in the Internet list. Friends use a separate lookup. Here, [public.rs](../crates/bsm-core/src/public.rs) announces an IPv4 address and port, while [direct.rs](../crates/bsm-core/src/direct.rs) accepts introduced friends on a separate socket. Simply announcing a friend-code server leaves the browser’s first query unsolved.

- [ ] **Establish a baseline.** On home broadband, trace the game port, BOIII’s listed address and port, the browser query and the join. Repeat on mobile data. Record the first failing step. Distinguish mobile public IPv4 from confirmed CGNAT.
- [ ] **Try direct access automatically.** Reuse public IPv4, UPnP and NAT-PMP where available. Test whether the network already passes outside queries to the game port. Prototype [Port Control Protocol](https://www.rfc-editor.org/rfc/rfc6887.html#section-1) where the carrier supports it. Verify the listed port reaches the right server even if the external port changes.
- [ ] **Resolve the blocked case.** The [public join experiment](research/public-join.md) passed with a simulated directory and a reachable player. BOIII still needs a public directory entry that can trigger an introduction before querying the host. Keep this gate open until a released client passes. Game traffic must stay direct.
- [ ] **Confirm with real players.** Use an unmodified client with no prior friendship, invite, address or Favorites entry. Check discovery, join, a playable round, two simultaneous players and rejoining after an address change. Verify that **Close to the internet** stops advertising, releases app-created mappings and reports any remaining exposure.

[Some NATs prevent direct peer connections](https://www.rfc-editor.org/rfc/rfc5128.html#section-3.3). Record the networks that worked and the ones that failed. On a blocked network, explain the limitation, retry when connectivity changes and offer **Friends only** separately. A friend-code session, a heartbeat or a listing by itself cannot pass the public-play check.

## 2. Make one click do the work

Open on **Host**. Beside **Go public**, show the map, download size, who can join and what will change on the firewall and router. The click authorizes those actions. Keep **Start at home** separate and put manual settings under **Advanced**.

1. **Choose working defaults.** Use Shadows of Evil, four slots, public listing on, no password and the mod menu off. Preserve returning users’ choices, including private settings. Flag missing content or unrestricted menu access before publishing.
2. **Get files in the background.** Find Steam libraries, check space and reuse installed files. Verify which Steam install path can run unattended. If the server is missing, request `steam://install/545990` once through Steam. If already downloading, wait. Recheck the installation and use [setup](../crates/bsm-core/src/server/setup.rs) to fetch and verify BOIII files and prepare the map.
3. **Resume exactly once.** Replace the extra Setup and Continue prompts with one pending hosting request. Show progress and **Cancel**. Keep working when minimized. Leave required sign-in, Steam Guard, install approval and Windows permission prompts to Steam and Windows. Resume on approval. A refusal or cancellation clears the request, even if files arrive later.
4. **Open and verify.** Choose a free port, wait for the selected map to respond and announce its actual public address. Show **Checking public access** until the master lists it. Show **Listed · join unverified** until an outside player connects. Clear stale status after an outage or address change.
5. **Keep it running.** Renew mappings, follow address changes and recover after a crash with the window closed. Stop retries on deliberate stop. Check that local hosting, passive file detection and cancelled requests never publish or invite friends.

**Acceptance test.** Use the visible button on a new profile, then repeat with the files installed. Count one app action each time, zero visits to Setup and zero duplicate downloads or starts. Record external prompts separately. Repeat with an interrupted download, a full disk, a busy port, denied permission and cancellation. Offer one relevant recovery action and keep completed work.

## 3. Make the next game easier and more fun

Keep normal Zombies as the default. Offer these extras without requiring setup or downloads from players. Start with the ready alert, save recovery and quick-play presets. Build the recap and voting on a reliable [end-of-game event](../crates/bsm-core/src/server/rotation.rs).

| Quality of life | How it should work |
| --- | --- |
| **Play here** | Launch BOIII and join the running local server on its actual port without pasting a command. Verify client support first. Never launch a second game or put a password on the command line. |
| **Continue last game** | Host offers **Resume locally** while stopped. BSM checks the installed map and selected rotation, then saves a copy beside the slot as `before_resume_<slot>.txt`. Test restoration after a real player spawns. |
| **Apply after this game** | Queue map and rule changes, show what will change and allow Undo. Wait for the game to end before restarting. |
| **Ready alert** | Implemented in the main window. A background start or map failure flashes the taskbar. Returning to BSM shows the current status. Verify with a minimized window on Windows before release. Local readiness is separate from public reachability. |

| Game night options | What players get |
| --- | --- |
| **Quick play** | Implemented in [Game rules](../crates/bsm-app/src/main_window/pages/rules.rs). **Box Party** keeps the 10-point mystery box in one place. **Round 10 Rush** starts a new game at round 10 with upgraded shotguns. **Roulette** changes weapons every round. Switching picks restores the previous settings first. Undo lasts for the session until a controlled rule changes. The Host shortcuts share selection and Undo with Game rules. Verify all eight modes in game before release. |
| **Surprise me** | Host picks an installed map from the rotation or an official map if no rotation is set. It skips the current map and avoids the last recorded map when possible. Players still need any applicable DLC. |
| **Team challenge** | Scores shows the last recorded game's progress toward 100 combined headshots and the best round on that map. The recap reads [saved results](../crates/bsm-core/src/scores.rs) in import order before ranking them. |
| **Vote for the next map** | Offer a rematch or the next eligible maps in chat. Count one vote per player. A tie or no votes keeps the planned rotation. Apply the winner only after the match. |

Test with real players, including a late join and a reconnect. A queued host choice takes priority over a vote. Game modes leave passwords, visibility, bans and save slots untouched.

## 4. Protect existing servers

The six original reviews reported 77 findings, roughly 65 distinct. Track each fix with a regression test or a reproducible manual check. Start the process tests alongside the first two milestones.

- [ ] **Automation.** Commit a stand-in server, simulated Steam downloads and local router and master services. Isolate them with `BSM_DATA_DIR` and `BSM_STEAM_DIR`. Test CLI exit codes, duplicate starts, public access, background handoff and intentional stops without a game or real router.
- [ ] **Recovery.** Advance a test clock through repeated 15-minute map timeouts. Bound retries and show the cause. Recover after a temporary port or disk error. Exercise log rotation and lease renewal over simulated weeks. Player names must never trigger crash recovery or fake a completed game.
- [ ] **Data and privacy.** Test locked files, interrupted writes, one invalid setting and simultaneous window and CLI edits. Preserve settings, saves, scores, bans and `servermaker_custom.cfg`. Check both problem reports for current and old passwords, friend codes, webhooks and addresses.
- [ ] **Content.** Prepare new DLC before a restart. Repair stale app-owned Workshop links and detect same-size sound corruption. Preserve real folders, user-selected links and their targets. Verify a broken script mod can be disabled.
- [ ] **Game scripts.** Fix repeated `bsm_autoload` and the two writers of `bsm_welcome`. Test each welcome alone, both together and both off. Restore above round one with a late player, autosave and weapon rules. Check for duplicate points or counters. Finish the game and start the next on the same server.
- [ ] **Accessibility.** Inventory and translate remaining window text. Test every page at minimum size and on a scaled laptop in English and Arabic. Check keyboard focus, destructive confirmations, firewall errors and commands such as `!save 1`. Have a native speaker review the Arabic hosting flow.

## 5. Release only the build that passed

- [ ] Remove the bundled `server_lobby_selector.lua`, its embedded copy and setup writer. Update repair tests. Start and rotate a clean BOIII server without a leftover copy. Preserve user-edited files on upgrade.
- [ ] Pin the build toolchain, lock the packaging build and check advisories, licences and build provenance. Include the project licence and required library and font notices in both downloads. Decide on signing before testing the final files.
- [ ] Set the workspace version to `1.0.0` and refresh `Cargo.lock`. Make the [release workflow](../.github/workflows/release.yml) require [Windows CI](../.github/workflows/ci.yml) and test both outputs of `cargo xtask package` before drafting.
- [ ] Automate clean install, upgrade from the actual `v0.51.0` tag, rollback after a failed update, launch of both windows and `bsm --version`, then uninstall. Verify that user files survive and the portable ZIP uses adjacent data. Start, restart and stop a real server with the upgraded settings.
- [ ] Repeat the two launch checks on the final packages. Run the [local bot checks](menu-selftest/README.md) separately from real multiplayer. Record build hashes, Windows and BOIII versions, network type, prompts, results and outstanding failures in [testing notes](TESTING.md). Resolve all must-fix findings from independent networking and release reviews.
- [ ] Update the [quick start](../README.md), [installed guide](../installer/README.txt), [changelog](../CHANGELOG.md) and [publishing checklist](PUBLISHING.md). Document tested coverage, service contacts, private reporting and 1.x compatibility. The owner enables private reporting and publishes `v1.0.0` as a normal release after checking both hashes. Verify both downloads and update discovery.

**After 1.0** revisit the egui upgrade and consolidate duplicate welcome and zombie-counter controls without changing existing settings.
