# Testing notes

Historical validation recorded before the repository cleanup. These results were reported on one Windows 11 PC; they are not a cross-machine compatibility guarantee or a fresh test run.

**Tested**

- 63 unit tests.
- Install to a clean folder, setup, start, status, stop and uninstall from the installed copy; a portable copy on another drive running a second server at the same time.
- Starting an official map, a workshop map, and a workshop map together with a mod.
- The mod menu, run on a bot inside the server on three setups (official map, workshop map, map with a mod): every menu opened, every action ran without a script error, every weapon of the map was given, every upgradable weapon was Pack-a-Punched, every power-up was dropped, perks and points changed as expected.
- A map rotation of an official and a workshop map, through two map changes.
- The scoreboard: a finished game was written by the server and shown in the app.
- Repair: after a real power loss it replaced exactly the damaged files.
- Save and continue: points, all perks, the power and two weapons (one Pack-a-Punched with attachments) with their exact ammo were saved, wiped, and restored by Load; and restored again after a full server restart, both by Load from the menu and by Continue on start.
- The game launch next to a running server.
- The fallback to the classic window when the graphics driver was in an error state.

**Not tested**

- A second PC.
- The mod menu on a real player's screen: how it looks, the button handling, the arrow keys, and effects that only show in play. Round skipping could not be observed, because the game does not start rounds with only a bot.
- Joining through the pasted command, friends joining from outside, and friends being offered a workshop download.
- The steamcmd download (it needs the account owner to sign in) and the automatic download of `boiii.exe` (a copy was always present).
- A rotation of official maps only.
- Save and continue with real players: matching by name was only exercised with test bots, whose names change on every join. Restoring a round number above 1 and autosave at a new round could not be observed, because rounds do not start with only a bot.
- Gobblegums, shields and other equipment are not saved.
- Other mods and other workshop maps than the ones tried.
- Clicking through the main window by hand; its pages were inspected in screen captures and its actions run through `--do`.

## Graphics and In-game tabs

Tested on 22 Nov 2026 on one Windows 11 PC, with BOIII 3.1.0 on the server unless noted. The bot runs used self-test mode 5 (`run-selftest.ps1 -InGame`, see the [self-test guide](menu-selftest/README.md)).

**Tested**

- Unit tests (78 in total, 14 new) cover:
  - the new config lines;
  - message text rules;
  - old settings files loading with defaults;
  - which script each option needs;
  - installing and removing each script;
  - the fog script being left out below BOIII 3.1;
  - the command file, acknowledgement and status formats;
  - the BOIII version check.
- On a bot, on three setups: Shadows of Evil (official), Town Reimagined (Workshop map), and Town Reimagined with All-around Enhancement. On each:
  - Every new script compiled and loaded, with no script error in the server console.
  - Chat command parsing (`!save 2`, `!LOAD`, a bad slot, plain text).
  - A player save announced to everyone.
  - A save through BOIII's chat notify (`!save 1`).
  - The command file, run directly in the game: newest number, an incomplete file ignored, an unknown command acknowledged as failed, a save to `auto`.
  - The countdown display.
  - The status file.
- The HUD script on each setup:
  - started for the bot;
  - zombies-left function;
  - power-up names;
  - the round banner appearing and disappearing;
  - a feed line.
- The app's side of live actions, against each running test server:
  - `bsm status` showed the in-game script's report;
  - `bsm say` and `bsm save 3` were confirmed by the game ("Delivered") and the save file was written;
  - `bsm stop` showed the countdown, saved to `auto`, then stopped.
- Black and white: on Shadows of Evil the script found and switched on `zombie_noire`; on Town (no such look) it did nothing.
- Fog off: on BOIII 3.1.0 the fog script compiled, loaded and sent its setting to the bot without errors. On the first run the server's `boiii.exe` was still 3.0.0 at setup, so the fog script was left out as designed; BOIII then updated itself to 3.1.0 when the server started, and the next start included it.
- BOIII 3.0.0 (started with `-noupdate`, all scripts in place):
  - The menu, HUD and look scripts compiled and passed the same checks.
  - The fog script also compiled and ran without errors there. The app still installs it only on 3.1 or newer, because only 3.1 is known from its source to send the setting to players.
- The full menu self-test (mode 1) on Shadows of Evil after the change, to check the shared save code.
- Styles: a run with Neon, right side, large text and a title line. The HUD script picked the theme (right side, scale 1.5, panel, title) and ran with no script error. A run with Gold also had no script error. Unit tests keep the colours in the app and in both scripts the same.
- Map looks and the display script (fog off plus no aiming blur, renamed from the fog script): a run on Shadows of Evil with both on and the black-and-white look. The display script compiled and ran; the look picker chose `zombie_noire`; no script error. Setup removes the old `servermaker_fog.gsc`.
- The self-test runner now reads the console of the test server's own process. Before, it took the first BOIII process, which was the wrong one when a game was running on the same PC.

**Not tested**

- Anything a real player sees:
  - how the HUD, styles, panel, banner, countdown and feed lines look;
  - colour codes in feed lines and announcements;
  - whether the map looks, fog off and no aiming blur show on a player's screen;
  - the display settings with a BOIII 3.1 player and with an older one.
- Anything that needs rounds to start, which a lone bot does not: the zombies-left number during a round, round and game timers counting, the round banner at a real round start, and autosave every N rounds.
- Feed lines for downs, revives and power-ups during play, and rotating messages after their interval.
- Real chat from a player's game (the test sent BOIII's chat notify from the script itself).
- The countdown before a Workshop rotation restart, and the main window's Graphics and In-game pages clicked through by hand.
- Kino der Toten's looks: black and white, negative, flare and Turned. The map is not installed on the test PC.
- The Arabic window language: the letter shaping and right-to-left line order have unit tests, but the translated pages still need a person who reads Arabic to look at every page.


