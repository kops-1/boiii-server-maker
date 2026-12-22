# Server-side features: research for the Graphics and In-game tabs

Research done 2026-11-21/22 before building the **Graphics** and **In-game** tabs.
The rule for every feature: it works for a player who joins with a normal BOIII
client and installs nothing else. Anything that needs a Workshop download, a
client mod or a file on the player's PC is out.

How sure each claim is:

- **source**: read in the code (BOIII source or the decompiled base-game scripts).
- **binary**: the name is in the `boiii.exe` file on this PC (string search). It shows that the
  function exists, not how it behaves.
- **community**: forum or README claim, not checked.
- **unknown**: needs a test in the game.

Nothing in this document was tested in the game yet.

## 1. Key findings

1. **The BOIII version matters, on the server and on the player's PC.**
   - The server folder on this PC has `boiii.exe` **V3.0.0** (14 Nov 2026). The game folder has
     **V3.1.0** (21 Nov 2026), which is what the app downloads from
     [Ezz-lol/boiii-free](https://github.com/Ezz-lol/boiii-free/releases/latest).
   - V3.1.0 adds script functions that V3.0.0 does not have, including `say`, `tell` (as a script
     function), `setclientdvar`, `executecommand`, `getcommand`, `setname`, `strftime` and
     `getdate` (binary).
   - A script that calls a function the server's BOIII lacks fails to compile. BOIII then skips
     that whole file ("script not loaded, the map continues without it", source:
     `src/client/component/script.cpp`).
   - Rule for the code: anything that needs V3.1 lives in its own script file, so an older server
     only loses that file. The app can read the version string `BOIII V3.x.y` from the server's
     `boiii.exe` and grey those options out.
2. **Player chat reaches the script.** BOIII sends `player waittill("chat", text)` for every
   `say`/`say_team` (source: boiii-free `src/client/component/chat.cpp`, `notify_chat`). The 2023
   fork EFG_T7 already had it, and V3.0.0 has the `chat` component (binary).
   - `waittill("chat")` compiles on every version; on a build without the notify it never fires.
   - `!save`-style chat commands are therefore possible.
3. **The server can set dvars on the player's game, with limits.** `setclientdvar`
   (source: boiii-free `gsc/func/dvar.cpp`) sends a hidden server command that the **player's**
   BOIII applies. Limits:
   - It needs V3.1 on the server *and* on the player's PC. An older player client ignores it
     silently.
   - The player's game refuses dvars flagged cheat, latched, read-only, init or userinfo.
   - Values are reset to the player's own when they leave the game, and are not saved to their
     config.
   - BOIII removes the cheat flag from `r_fog`, `r_modellodbias` and `r_lodbiasrigid` on the
     player's side (source: `dvar_patches.cpp`). Those three are the only render dvars proven
     changeable this way.
   - Correction (added later): BOIII does ship a list of dvar names,
     `data/lookup_tables/dvar_list.txt` (7194 names). It has `r_aaTechnique`, `r_smaa`,
     `r_bloomEnable`, `r_sceneGamma`, `r_exposureValue`, `r_filmTweakEnable`, `r_ssaoEnable` and
     more.
   - The list has names only, not flags. Shipped T7 marks most render dvars cheat, latched or
     read-only, and the player's BOIII refuses those from a server.
   - BOIII itself makes four changeable on the player's side: `r_fog`, `r_modellodbias`,
     `r_lodbiasrigid` (cheat flag removed) and `r_dof_enable` (its own aiming-blur switch,
     `dvar_patches.cpp`). Only these are used.
   - Anti-aliasing and the others would need a test with a real BOIII 3.1 player. Even then they
     would override each player's own video settings and cost them FPS. A wrong or refused name
     is ignored safely by the player's game.
   - ReShade is a program on each player's PC, so it is out of scope.
4. **Most "map look" changes are per map and few maps have them.** Server-side lighting states,
   map vision sets and fog banks exist only where the map's own scripts registered them (details
   in section 3). There is no server-side exposure bank, sun direction or skybox control.
5. **There is no local command channel besides rcon.**
   - The dedicated server's console window has an input line (source: `console.cpp`), but only
     for a person typing in it.
   - `addcommand`/`getcommand` only reach the script from that console.
   - A command file polled by the script (`readfile`/`fileexists`, already used for saves) is the
     simplest local-only channel. It needs no port, no rcon and no new dependency.
6. **The app cannot see `bsm_loaded` today.** The script sets it as a dvar, and only the
   self-test reads it, over rcon. For live actions the script should write a small status file
   (heartbeat) into `scriptdata\servermaker\`.

## 2. Environment facts

| Fact | How | Status |
| --- | --- | --- |
| `custom_scripts\zm\*.gsc` all load in Zombies; `custom_scripts\zm_<map>\` only on that map | boiii-free `script.cpp` (`load_scripts`, `get_game_type_specific_directory`) | source |
| Each file compiles on its own; a compile error skips only that file and is printed to the console as "COMPILE ERROR" | `script.cpp`, `print_script_log`; the string is in the V3.0.0 binary | source + binary |
| File functions in V3.0.0: `writefile` (overwrite; append with a 3rd argument), `appendfile`, `readfile` (`""` on failure), `fileexists`, `filesize`, `removefile`, `createdirectory`, `directoryexists`; paths relative to `boiii\scriptdata\`, escapes rejected | `gsc/func/io/fs.cpp`; names in both binaries | source + binary |
| `jsonparse`/`jsondump`, `addcommand`, `httpget`, `printmod`, `typename` in V3.0.0 | V3.0.0 binary | binary |
| `say(text)` to everyone in chat, `tell`, `setclientdvar`, `executecommand`, `getcommand` | `gsc/func/chat.cpp`, `dvar.cpp`, `command.cpp`; only in the V3.1.0 binary | source + binary |
| `sv_sayname`: the name shown on server chat messages (default "Server") | `chat.cpp`; in both binaries | source + binary |
| `sv_motd` does not exist; there is no welcome dvar | `getinfo.cpp` | source |
| HUD text: `SetText` takes a plain string; at most 1024 characters per message; the engine has 0xE2D (3629) configstrings. V3.1 reuses one configstring per HUD element (`HECmd_SetText_ReuseCfgString`), so repeated `SetText` no longer fills them up. Whether V3.0.0 has that fix: unknown. | `gsc/hud.cpp`, `game/structs/ui/he.hpp`, `sv.cpp` | source |
| HUD methods `SetValue`, `SetTimerUp`, `SetClock`, `SetShader`, `FadeOverTime`, `MoveOverTime` exist; `NewClientHudElem` is used by the base game | builtin table `core.hpp`; decompiled `_zm.gsc` etc. | source |
| Shaders used with `SetShader` by the base zm scripts: `progress_bar_bg`, `progress_bar_fg`, `progress_bar_fill`, `damage_feedback`, `hud_chalk_1`. `white`/`black`: common lore, unknown here. | decompiled `_zm*.gsc` | source / unknown |
| Length limit of `iprintln`/`iprintlnbold`: no BOIII override; engine limit unknown | — | unknown |

## 3. Graphics candidates

Base-game scripts: decompiled dump [ate47/bo3-source](https://github.com/ate47/bo3-source)
(`scripts/zm/<map>.gsc`, `scripts/shared/visionset_mgr_shared.gsc`,
`scripts/shared/util_shared.gsc`, `scripts/zm/_zm_fog.gsc`). The Mod Tools are not installed on
this PC, so `share\raw\scripts` could not be used.

| # | Candidate | How | Server-side only | Maps | Risk | Effort |
| --- | --- | --- | --- | --- | --- | --- |
| G1 | **No fog / clear view** | `player setclientdvar("r_fog", "0")` on spawn. BOIII made `r_fog` changeable ([dvar_patches.cpp](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/dvar_patches.cpp)). | Yes, but needs V3.1 on the server and on each player's PC; older players just see normal fog | All | Low: the player's game resets it on leaving. Some maps use fog to hide distant geometry, so the view may look worse. | S |
| G2 | **More detail at distance** | `setclientdvar` of `r_modellodbias` / `r_lodbiasrigid` (both made changeable by BOIII) | Yes, same V3.1 condition | All | Medium: costs FPS on the player's PC, and the right values are unknown | S |
| G3 | **Black-and-white / noir looks** | `visionset_mgr::activate("visionset", name, player)` with a vision set the map registered on both sides: Shadows of Evil `zombie_noire`; Kino der Toten `cheat_bw_contrast`, `cheat_bw_invert_contrast` | Yes (stock functions, any BOIII) | Only those maps; check `level.vsmgr["visionset"].info[name]` first, because `activate` has no guard ([visionset_mgr_shared.gsc](https://github.com/ate47/bo3-source/blob/main/scripts/shared/visionset_mgr_shared.gsc)) | Low: both are permanent per-player easter-egg looks (`player_noire_ee` on Shadows of Evil, the "cheat" looks on Kino), and activating one twice changes nothing (`activate_per_player`). Higher-priority vision sets, such as the last-stand one, still win while active. | S |
| G4 | **Lighting state ("night" / power-off look)** | `level util::set_lighting_state(n)`: Shadows of Evil uses 0 and 3, The Giant (`zm_factory`) uses 0 and 1 (power) | Yes, any BOIII (the engine sends it) | Only Shadows of Evil and The Giant among the official maps; Workshop maps unknown | Medium/high: what each state looks like is unknown, and the map sets its own state again on events | S, plus a test |
| G5 | Timed change ("night from round N") | G3/G4 triggered on `level waittill("start_of_round")` | As G3/G4 | As G3/G4 | As G3/G4 | S |
| G6 | Fog banks | `clientfield::set("globalfog_bank", n)` from the base `zm_fog` system | Yes | Only maps that load `zm_fog` (among the official maps checked, only Revelations, `zm_genesis`). Detect with `level.system_funcs["zm_fog"]`. | High: a wrong clientfield is a script error or a player disconnect; banks are unknown | M |
| G7 | Brighter / darker | No server-side exposure bank (no hit in any base script). Only via an unknown, unverified client dvar through `setclientdvar`. | Unknown | — | Unknown | probe first |
| G8 | Sun direction, skybox, exposure banks | No server-side function found | No | — | — | dropped |
| G9 | `SetBlur`, `ShellShock`, double vision | Exist, but they are effects, not improvements | Yes | All | Annoys players | dropped |

Per-map detection: vision sets through `level.vsmgr[type].info[name]`; lighting state and fog by a
small list of verified maps (`level.script`); systems through `level.system_funcs[name]`
([system_shared.gsc](https://github.com/ate47/bo3-source/blob/main/scripts/shared/system_shared.gsc)).

**Verdict:** the "Default / Brighter / Darker / Clear / Night" presets cannot be built from what
maps have. What is real:

- G1 "fog off" and G2 "more detail" for players on BOIII 3.1.
- G3 noir/black-and-white on two official maps.
- G4 lighting states on two official maps, once tested in the game.

## 4. In-game candidates

Notifies and functions confirmed in the decompiled base scripts:

- `level notify("start_of_round")`, `"end_of_round"`, `"between_round_over"`, `"end_game"` (`_zm.gsc`).
- `self notify("player_downed")`, `"player_revived", reviver`, `"bled_out"` (`_zm_laststand.gsc`).
- `level notify("powerup_dropped", powerup)` (`_zm_powerups.gsc`).
- `zombie_utility::get_current_zombie_count()` and `level.zombie_total` (`zombie_utility.gsc`,
  `_zm.gsc`).

All of these work with any BOIII version unless marked.

| # | Candidate | How | Server-side only | Maps | Risk | Effort |
| --- | --- | --- | --- | --- | --- | --- |
| H1 | Zombies left this round | `level.zombie_total + zombie_utility::get_current_zombie_count()`, one `NewClientHudElem` per player, `SetValue` once a second | Yes | All that use the base round system; Workshop maps with their own round logic may show odd numbers | Low | S |
| H2 | Own health number | `self.health` / `self.maxhealth`, `SetValue` | Yes | All | Low | S |
| H3 | Round time and total game time | `SetTimerUp(0)` reset on `start_of_round`; game time from the first spawn | Yes | All | Low | S |
| H4 | Round-start banner | On `start_of_round`, a HUD text with `FadeOverTime`, or `iprintlnbold` | Yes | All | Low (the game already shows the round in chalk) | S |
| F1 | Player joined / left | `level waittill("connected")`, `player waittill("disconnect")`; `iprintln` | Yes | All | Low (the game may already print joins) | S |
| F2 | Player down / revived / bled out | The laststand notifies above | Yes | All | Low | S |
| F3 | Power-up dropped | `level waittill("powerup_dropped", p)`, `p.powerup_name` | Yes | All | Low | S |
| A1 | Welcome message on first spawn | Text in a dvar, `iprintlnbold` to that player | Yes | All | Low | S |
| A2 | Rotating messages every N minutes | Messages in one dvar separated by `\|` (`cfg_quote` allows it); `iprintln` to everyone, or chat via `say` on V3.1 | Yes | All | Low | S |
| A3 | "Restarting in N seconds" | The app writes a command; the script counts down; the app waits N seconds, then stops or restarts (also before the Workshop rotation restart) | Yes | All | Low; the stop is delayed by N seconds | M |
| A4 | Live "Send to all players" | Command file → `iprintlnbold` (any version), or `say` in chat on V3.1 | Yes | All | Low | S |
| S1 | "Save now" from the app (slot 1-3) | Command file → the existing `bsm_save_game` | Yes | All | Low | S |
| S2 | Announce saves and loads to everyone | The existing `bsm_tell_all` | Yes | All | Low | S |
| S3 | Autosave every N rounds | New `bsm_autosave_every`; `bsm_autosave` stays for old configs | Yes | All | Low | S |
| S4 | Save before the app stops or restarts | Save command, wait for the acknowledgement (with a time limit), then stop | Yes | All | Medium: if the script does not answer, the app stops anyway after the time limit | M |
| S5 | Who may save in game: everyone, or the menu name list | `bsm_save_players` mode, reusing `bsm_allowed` | Yes | All | Low | S |
| S6 | Quick save from chat: `!save 1`, `!load 1` | `player waittill("chat", text)` (BOIII notify, see 1.2) | Yes | All | Low: on a build without the notify it simply does nothing. Chat text is visible to everyone. | S |
| S6b | Quick save by button combo | For example hold USE and press MELEE twice; must not clash with the menu combo (AIM + MELEE) or the game | Yes | All | Medium: clashes with map interactions | S |
| X1 | `!`-commands for info (`!time`, `!zombies`) | Same chat hook | Yes | All | Low | S |
| X2 | Server name on chat messages | `sv_sayname` in the config | Yes | All | Low | XS |

## 5. Live commands: the channel

Chosen design: a **command file**, as proposed in the task. Alternatives that were rejected:

| Option | Why not |
| --- | --- |
| rcon | Off on purpose; it would open the server to remote commands. |
| Typing into the server's console window | Made for a person; automating input into a hidden window is fragile. |
| `addcommand` / `getcommand` | Only reach the script from that same console. |
| `executecommand` | Not needed for this, and only in V3.1. |
| `httpget` | The script would poll a local web server, which opens a port. Out of scope. |

Proposed format, in `boiii\scriptdata\servermaker\`:

- `commands.txt`, written by the app as a temp file and then renamed over the old one, so the
  script never reads half a file:

  ```text
  BSMCMD;1
  <seq>;<command>;<argument>
  ...
  end
  ```

  - Commands: `say`, `save`, `countdown`.
  - The argument is validated by the app with the same rules as `cfg_quote`, plus a length limit.
  - The script ignores the file until the `end` line is present.
- `ack.txt`, written by the script: `<last seq run>`. The app compares it with what it sent and
  shows "delivered" or "not delivered" after a time limit.
- `status.txt`, written by the script every few seconds: `BSMSTATUS;1`, then the map, the round,
  the player count and a counter. This replaces reading `bsm_loaded` over rcon. While the counter
  moves, the script is loaded and live actions are enabled.
- On every server start the app deletes all three files, so commands from an old game never run.

## 6. Player-side extras (advice only)

- **Field of view and FPS cap** are already in the game's own Options menu, so a copy-paste
  command adds nothing.
- **`r_fog 0`** works as a console command for a player whose BOIII made it changeable. It is the
  only useful candidate for a "Copy player command" button.
- **Recommendation:** skip this button, unless G1 is not built.

## 7. Shortlist

**Graphics**, recommended:

- **G1 Fog off.** Needs V3.1 on the server and on each player's PC; players on older versions see
  normal fog. The tab says so.
- **G3 Map looks**, only where the map has them (noir on Shadows of Evil, black-and-white on Kino
  der Toten). Other maps are greyed out with the reason.

Graphics, possible after an in-game test:

- **G4** lighting states on Shadows of Evil and The Giant.
- **G5** a timed change from round N.
- **G2** more detail at distance.
- **G7** probing brightness dvars.

Graphics, dropped:

- **G6** fog banks (only one official map, high risk).
- **G8** sun, skybox and exposure (not possible from the server).
- **G9** blur and shellshock effects.

**In-game**, recommended (all low risk, any BOIII version unless marked):

- **HUD:** H1 zombies left, H2 health, H3 round time and game time, H4 round banner.
- **Feed:** F1 joined/left, F2 down/revived, F3 power-up dropped.
- **Announcements:** A1 welcome, A2 rotating messages, A3 countdown before stop or restart,
  A4 live send.
- **Saves:** S1 Save now, S2 announce, S3 every N rounds, S4 save before stop, S5 who may save,
  S6 `!save` chat commands.
- **Live channel:** the command file plus status file from section 5.

In-game, optional:

- **S6b** button-combo quick save.
- **X1** info chat commands.
- **X2** `sv_sayname`.
- Chat output (`say`) for announcements on V3.1, with `iprintlnbold` as the fallback.

**Not testable with the bot harness:** anything that needs rounds to start (H1, H3, H4, S3), a
real screen (how the HUD looks), real chat (S6), or a V3.1 player client (G1, G2).

### What was built

The recommended items above (G1, G3, all recommended In-game items and the live channel).
Each script is a separate file in `boiii\custom_scripts\zm\`, installed only while one of its
options is on:

| Script | Options |
| --- | --- |
| `servermaker_menu.gsc` | Save options, chat commands, live commands |
| `servermaker_hud.gsc` | On-screen info, feed lines, announcements |
| `servermaker_visuals.gsc` | Map look: black and white, negative, flare or Turned, from the vision sets Shadows of Evil and Kino der Toten register on both sides; vision sets that fade by themselves are skipped |
| `servermaker_display.gsc` | Fog off and no aiming blur (`r_fog 0`, `r_dof_enable 0`; V3.1 only) |

Later additions:

- **Styles:** six styles for everything shown in the game (colours, optional panel, position, size,
  title line).
- **Arabic:** the window's language, English or Arabic. In-game text stays English, because this
  PC's game only has the English language files, and the game draws text with the fonts of its
  installed language.

The command channel and its files are described in `crates/bsm-core/src/live.rs`. In-game
results are in `docs/TESTING.md`.

## 8. Sources and credits

- BOIII source (the fork the app downloads): https://github.com/Ezz-lol/boiii-free (commit
  `4e60eb5`, 2026-11-18):
  - `src/client/component/script.cpp`, `chat.cpp`, `console.cpp`, `getinfo.cpp`,
    `dvar_patches.cpp`.
  - `src/client/component/gsc/func/dvar.cpp`, `gsc/func/io/fs.cpp`, `gsc/hud.cpp`.
  - `docs/gsc-scripting.md`.
- Older fork with the same chat notify: https://github.com/ammadisleet/EFG_T7
  (`src/client/component/chat.cpp`).
- Decompiled T7 scripts: https://github.com/ate47/bo3-source (`scripts/zm/_zm.gsc`,
  `_zm_laststand.gsc`, `_zm_powerups.gsc`, `_zm_fog.gsc`, `zm_zod.gsc`, `zm_factory.gsc`,
  `zm_theater.gsc`, `scripts/shared/visionset_mgr_shared.gsc`, `system_shared.gsc`,
  `ai/zombie_utility.gsc`).
- Lighting state discussion (community): https://www.ugx-mods.com/forum/scripting/87/how-do-i-use-setlightingstate/13922/
- Ideas only, no code taken:
  - HUD counters and kill feeds are common in Workshop "enhancement" mods such as All-around
    Enhancement.
  - Script collections: https://github.com/Resxt/T7-Scripts.
- No public server-only GSC menu for BOIII was found to compare with.
