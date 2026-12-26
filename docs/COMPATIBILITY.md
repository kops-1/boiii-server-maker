# What stays the same in 1.x

For scripts, scheduled tasks and your own tools. "Stays" means: every 1.x version understands it as 1.0 does. New commands, options and files can be added at any time. Anything not listed here can change.

## The command line (`bsm.exe`)

**Commands that stay:** `status`, `setup`, `start`, `resume`, `public`, `watch`, `play`, `favorite`, `stop`, `save`, `players`, `kick`, `ban`, `unban`, `say`, `maps`, `mods`, `rules`, `scripts`, `next`, `scores`, `saves`, `join`, `log`, `update`, `report`, `fetch-server`, `import-data`, `version` (also `--version`) and `help`.

**Options that stay:** all that `bsm help` of 1.0 lists, with their values. Options under "saved for next time" are also used by the window.

`debug-proc`, `--unseen` and environment variables whose name starts with `BSM_`, except `BSM_DATA_DIR`, are for development.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Done. |
| 1 | An error, also a word that `bsm` does not know. The reason is written to the error output. |
| 2 | Nothing was done, because something is missing (server files, BOIII in the game folder) or because you said no. |
| 3 | It did not get through. `start --wait`: the server was not ready in that time. `public`: the server runs, but no way in was found. `save`, and `say` with live actions on: the game did not take it. |

Good to know:

- `status` ends with 0 whether the server runs or not.
- `update` ends with 0 whether there is a newer version or not, and with 1 when GitHub could not be asked.
- `start` without `--wait` ends with 0 as soon as the server process is started.
- 0 from `public` means that there is an address or a friend code. It does not prove that somebody outside can join.

### Output

The texts are for people and can change in any version. There is no output for programs, such as JSON. Use the exit codes.

## The installer

These stay: `--silent`, `--dir DIR`, `--no-start-menu`, `--desktop` and `--launch`, and `uninstall.exe --uninstall --silent`. The exit code is 0 or 1.

The file names in a release stay too: `BoiiiServerMakerSetup.exe`, `BoiiiServerMaker-portable.zip` and `SHA256SUMS.txt`.

## Files

| What | What stays |
| --- | --- |
| The data folder, `%LOCALAPPDATA%\BoiiiServerMaker` | Its place, `BSM_DATA_DIR` to change it, and `portable.txt` for a `data` folder beside the programs. |
| Your settings, scores, saved games, bans, presets and script mods | Every 1.x version reads those of an earlier 1.x version, and of 0.51.0. An older version may not know what a newer one has written. |
| `<server folder>\zone\servermaker_custom.cfg` | It is yours. The app reads it and never overwrites it. |
| `BoiiiServerMaker.exe`, `BoiiiServerMakerClassic.exe`, `bsm.exe` | Their names, and `BoiiiServerMaker.exe --do start` and `--do public`. |

The inside of `settings.json` and all other files, the other `servermaker_*` files on the server, and the log are not for editing or reading by other programs. They can change.

## What does not depend on this project

BOIII, its server list and friend codes, Steam and the game change on their own schedule. When one of them changes, a new version of this app may be needed for what worked before.
