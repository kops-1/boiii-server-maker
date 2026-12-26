<p align="center">
  <img src="assets/branding/banner.png" alt="Boiii Server Maker: host Black Ops III Zombies dedicated servers on Windows" width="100%">
</p>

# Boiii Server Maker

**Set up, host, and manage Black Ops III Zombies dedicated servers on Windows.**

A desktop app for the BOIII client. Pick a map, press **Go public**, and send your friends the invite. The app sets up the server, opens the way in, and starts the server again if it crashes. Up to 8 players, weapon sets and script mods run on the server: friends need only the game, BOIII and the map.

**Version:** 0.51.0 · **Platform:** Windows 10/11 (64-bit) · **License:** [MIT](LICENSE)

[Quick start](#quick-start) · [Going public](#going-public) · [Troubleshooting](#limitations-and-troubleshooting) · [User guide](installer/README.txt) · [Build from source](#build-from-source) · [Contributing](CONTRIBUTING.md)

![The Host page: a running server with five of eight players, and the buttons Stop server, Go public, Play and Copy invite](docs/images/host.png)

| Game rules | Script mods | Scoreboard |
| --- | --- | --- |
| [![Game rules page with weapon sets such as Lucky dip, Roulette and Gun game](docs/images/rules.png)](docs/images/rules.png) | [![Mods page with three script mods switched on together](docs/images/mods.png)](docs/images/mods.png) | [![Scores page with the best finished games](docs/images/scores.png)](docs/images/scores.png) |

<sub>Pictures of the real window with a test server and made-up players.</sub>

> No game files or BOIII client binaries are included in this repository or installer. Setup uses your own Black Ops III installation and the Steam dedicated server tool. This independent project is not affiliated with Activision, Treyarch, Valve, or the BOIII project.

## Features

| Feature | What you can do |
| --- | --- |
| **One-click public server** | The main **Go public** button requests missing files through Steam, starts the server, asks for firewall and router access, copies the invite and checks BOIII's public list. |
| **4G/5G gateway preview** | Go public can select the fastest available built-in gateway. No hosted gateway has been verified yet. [Private setup](docs/GATEWAY.md) and [agent test evidence](docs/research/community-gateways.md) are available. |
| **Keeps running** | Starts the server again when it crashes or stops answering, also with the window closed, and, if you switch on **Start with Windows**, after a reboot. Says what happened when you come back. |
| **5 to 8 players** | More than the game's four, with a script on the server. Players need no mod. |
| **Quick play** | In Simple view, choose **Easy start** or **Shuffle mode** on Host. Open **Game night extras** for co-op, tours and other options. Choose **Game rules** for all eight modes. Undo restores your earlier settings during the same session. |
| **Game rules** | Weapon sets, roulette, gun game, mystery box, start round, zombie counter, chat commands and more, all on the server. |
| **Script mods** | Run several `.gsc` mods together. They work for every player without a download. One Workshop mod can run as well; BOIII offers it to players who join. |
| **Automatic setup** | Finds your Steam libraries, prepares the server files and writes the configuration. Gets missing server files through Steam or SteamCMD. |
| **Maps** | Pick installed official Zombies maps and subscribed Workshop maps from a gallery with pictures. Play several in rotation, and save map, mod and rules as presets. |
| **Players** | See who is in the game, kick or ban somebody, and send everybody a message. |
| **In-game menu** | Weapons, camos, perks, GobbleGums, points, power-ups, movement, zombies, rounds and player actions. You can limit it to certain player names. |
| **Graphics** | Use a colour grade the map has (black and white, negative, flare, Turned) and turn off fog and aiming blur in players' games (BOIII 3.1 or newer). Players install nothing. |
| **In-game info** | Show zombies left, health, timers, and a round banner on screen; feed lines for joins, downs, and power-ups; welcome and rotating messages; a restart countdown and live messages from the app. Six styles (Classic, Blood, Neon, Gold, Toxic, Ghost), position, size, and a title line give each server its own look, with a preview in the app. |
| **Save and continue** | Three save slots and an autosave every round, or every few rounds, bring back the round and the players after a restart. Save with the in-game menu, `!save 1` in the chat, or **Save now** in the app. |
| **Scoreboard** | Finished games, and a ranking of the players of all of them. |
| **Automation** | Daily restart, stop when empty, timed messages, and one Discord message that always shows the state of the server. |
| **Help when it fails** | Names the script, map, file or program that is in the way, and offers the way out. **Copy problem report** collects what a bug report needs, without passwords and addresses. |
| **English and Arabic** | Switch the language of the window at the bottom of the sidebar. Texts without a translation stay English. |

Only **Go public** changes firewall or router settings, and only after you agree. **Stop server** closes the router's port again; the firewall rule for `boiii.exe` stays until you remove it. Everything else, including **Check network**, only looks.

## Requirements

- Windows 10 or 11, 64-bit.
- A Steam installation of **Call of Duty: Black Ops III** with Zombies content.
- **Call of Duty: Black Ops III – Unranked Dedicated Server** files; setup can help install these if missing.
- An internet connection for initial downloads. Workshop maps and mods must be installed through Steam.

## Quick start

**Install:** download `BoiiiServerMakerSetup.exe` from the [Releases](https://github.com/kops-1/boiii-server-maker/releases) page and run it. It needs no administrator rights. To try the app without installing, unpack `BoiiiServerMaker-portable.zip` instead; it keeps everything in its own folder.

**If Windows warns you:** the files are not code-signed, so SmartScreen may say "Windows protected your PC". Check first that you have the real file (below), then press **More info > Run anyway**.

**Check a download:** in PowerShell, compare the output of the first command with the line in `SHA256SUMS.txt` on the same release page. With the [GitHub CLI](https://cli.github.com), the second one also proves that GitHub built the file from this repository (for versions after 0.51.0).

```powershell
Get-FileHash .\BoiiiServerMakerSetup.exe
gh attestation verify .\BoiiiServerMakerSetup.exe --repo kops-1/boiii-server-maker
```

**Host for friends on the internet:**

1. Open **Boiii Server Maker** and choose a map on the **Host** page.
2. Press **Go public** in the header. If the server tool is missing, approve its install in Steam (about 5 GB). Leave the app open or minimized. It continues automatically. Windows may ask for firewall permission. Advanced setups can require confirmation.
3. **Listed** means BOIII's master returned your server address. Players can look for its name in the Internet list and select Join. Only an outside join confirms that it works. **For friends** means the server is unlisted. Use the friend code instructions below.
4. Press **Play** to join on this PC the same way.

**Host at home only:** press **Start server** instead, wait for **Running**, and use **Copy invite**.

See the [complete user guide](installer/README.txt) for setup, controls, and troubleshooting.

### Going public

The main **Go public** button explains the changes before you press it. The following steps run automatically.

1. Prepares and starts the server, like **Start server**. If the UDP port is taken, it uses the next free one.
2. Adds a Windows Firewall rule for `boiii.exe` (inbound, UDP). Windows asks for administrator permission; only Windows' own `netsh` command runs with it.
3. Asks your router to forward the port, with UPnP or NAT-PMP. The router drops it by itself after some time (a week with most, two hours with some), and this program asks again in time. **Stop server** closes it straight away.
4. Finds your public address, tries it, and copies the invite.

If the server runs already and you have changed its password or who may use the mod menu since, it is restarted first, because the server only reads those when it starts.

**Friends → Remember Go public approval** is on by default. After a successful start, BSM skips its own repeat confirmation for the same server and access settings. A change to the server identity, port, listing, forwarding, password requirement or mod menu permissions prompts again. Switch it off to ask every time. Windows and Steam still handle their own approvals.

**On 4G/5G** the app also tries [PCP](https://www.rfc-editor.org/rfc/rfc6887.html#section-1) through the default gateway when normal forwarding fails. This can provide a direct public UDP port if the gateway and carrier support it. No tunnel or paid service is involved. A carrier that blocks inbound traffic and offers no public mapping can still prevent public hosting.

**Without PCP or a router mapping**, Go public asks BOIII to advertise from the game port when listing is enabled. The app refreshes the heartbeat every minute and checks the Internet list for the server ID at the carrier’s public address. **List unverified** means the check could not identify the server. Some networks block the host’s own query. The Friends page separately reports a connected player with a public IP. Only a player joining from the Internet list on another network can confirm that specific route.

The app also requests a **friend code** as a backup. Turn off listing on the Friends page to stop public announcements.

1. Press **Go public**. The invite with the friend code is copied; send it to your friends.
2. They add it once in BOIII's launcher: **Friends > Add Friend**. The code stays the same.
3. In the game they open **Social > Friends**, pick your server and press **Join Game**.

**Invite my BOIII friends** on the Friends page does step 2 for friends who are in your BOIII already and in the game at that moment.

This works like joining a friend's party in BOIII. BOIII's master server tells both PCs each other's address, and both send at the same time, which opens the way through both networks. The game then goes straight from their PC to yours, without a detour, so the ping is as low as your connection allows. Friends need BOIII 3.1 or newer. If a friend's network is as strict as yours, it can fail for that friend; another connection on their side or a VPN helps.

If you already forward a port yourself, switch on **I opened the port myself** on the Friends page (or `--forwarded on`). The app then skips router requests and follows changes to the public address.

**While the server runs,** the app

- starts it again when it crashes or stops answering, and tells you so. With **Autosave every round** on, the players go on from the last round. If it keeps crashing, it runs without the mod menu, the game rules, the room for more than 4 players and the script mods until you press **Use it again**;
- keeps the PC awake while it is public (also for friends only), or while somebody is playing;
- asks for the port again every 10 minutes, and as soon as the network is back (a router forgets it when it restarts);
- says when your internet address has changed and friends need a new invite.

**You can close the window.** It asks whether the server shall go on. If so, a small program without a window (`bsm.exe`) looks after it until the server is stopped or you open the window again, which then shows what happened meanwhile. From a terminal, `bsm watch` does the same, or `bsm watch --background`.

**For a server that is always on,** switch on **Start with Windows** on the Host page (off by default). After you sign in to Windows, the window opens and starts the server again, public if it was public. It adds one entry to your account's startup apps; the switch and the uninstaller remove it.

**Who can find it:** a public server is shown in BOIII's server list, where everybody in the game can see it. The switch **Show in BOIII's server list** on the Friends page (or `--listed off`) keeps it out, so that only people with your invite join. A server that was only started, or that uses a tunnel, is never announced there.

> **Before you open a server to strangers,** set a password or leave the mod menu off: with the menu on and no names listed, every player can use it, and names can be copied.

The server's remote console gets a new random password at every start, known only to this PC. To use your own admin tool, put `set rcon_password "..."` into `servermaker_custom.cfg`; the app then uses the same one.

### More players, game rules and mods

All of this happens on the server, so nobody who joins has to install anything:

- **Room for 5 to 8 players** (Host page). Players 5 to 8 look like one of the map's four characters, and their points are shown in a line of their own, because the game's own display has four places. Parts of the original maps are made for exactly four, so they are adapted while there is room for more: the teleporter of Kino der Toten, the way to Pack-a-Punch on Shangri-La (four players on the stones are enough), the lander of Ascension, and the teleporters and fights of the newer maps. On The Giant, a teleporter takes four players at a time. Workshop maps can have limits of their own.
- **Game rules.** Weapon sets use the weapons of the map that is played. New weapon models are files that every player needs, so they only come with a Workshop mod.
- **Script mods** (Mods page). Drop `.gsc` files, folders or `.zip` archives on the window. Mods with their own folders (`custom_scripts\zm\...`, `scripts\...`) keep them. All that are switched on run together; when two of them change the same function, or a script needs a file that is not there, the page says so. If a mistake in a script ends the map, the window names the mod and offers **Switch it off and restart**. A public server does not wait for you: it leaves out the broken part, starts again, and offers **Use it again**. A script can do everything the server can, so only add scripts from people you trust.

A Workshop mod is different: the game loads one at a time, and two cannot be merged. Players who join are offered the download by BOIII, which then switches it on.

### Discord

On the **Automation** page, paste the address of a webhook (Discord: Edit Channel > Integrations > Webhooks). The app writes one message into that channel and keeps it up to date: online or offline, map, players. How to join is only shown if you switch it on, since it includes the password. The address stays in your settings on this PC and is left out of problem reports.

### Command line

Run these commands from the installed application folder in PowerShell:

```powershell
.\bsm.exe status                                    # what was found, and whether the server runs
.\bsm.exe maps                                      # maps this PC can host
.\bsm.exe setup --map zm_zod --port 27017           # prepare the server
.\bsm.exe start --wait 180                          # start it, for home
.\bsm.exe public                                    # start it, open to the internet or to friends
.\bsm.exe join                                      # the invite, and help if a friend cannot get in
.\bsm.exe watch --background                        # start it again after a crash, without a window
.\bsm.exe players                                   # who is in the game
.\bsm.exe rules weapon_set=gungame counter=on       # game rules
.\bsm.exe scripts add C:\Downloads\mymod.zip        # add a script mod
.\bsm.exe start --continue 1                        # go on from saved game 1
.\bsm.exe log --follow                              # what the server says
.\bsm.exe report                                    # what a bug report needs
.\bsm.exe stop
.\bsm.exe start --hud-zombies on --live on            # on-screen info and live actions
.\bsm.exe say "Restarting after this round"         # a message to every player
.\bsm.exe save 1                                    # save the game now
.\bsm.exe help                                      # everything else
```

The exit code says how it went: 0 done, 1 an error, 2 nothing was done because something is missing or you said no, 3 the server runs but cannot be reached. [What stays the same in 1.x](docs/COMPATIBILITY.md) lists the commands, codes and files that scripts can rely on.

### Data and portable mode

Settings, logs, scores, and the default server folder live in `%LOCALAPPDATA%\BoiiiServerMaker`. What the server itself says is on the Log page under **Server**, in `bsm log --follow`, and in the newest `logs\server-*.log`; `server-output.exe` starts the server and writes it there.

For portable mode, create an empty `portable.txt` beside the executables. The app then uses a `data` folder beside them. Set `BSM_DATA_DIR` to override either location, including for isolated testing.

The installer never moves a portable copy: its data is inside the program folder, so stop the server, close the app and move the whole folder.

SteamCMD sign-in takes place in its own window. The app requests the account name; passwords and Steam Guard approval are handled by SteamCMD.

### What this program contacts, and when

There is no account, no advertising and no usage statistics. Every address in the code is here. Whoever is contacted sees your internet address, as every website does.

| Address | When | What is sent |
| --- | --- | --- |
| `api.github.com` | Once a day while the window is open, to look for a new version of this app (switch: Setup page), and with `bsm update`. Also when `boiii.exe` is missing and has to be downloaded. | Nothing about you or your server. |
| `github.com` | To download `boiii.exe` from BOIII's release page, when it is missing. | Nothing about you or your server. |
| `r2.ezz.lol` | To download BOIII's data files, when BOIII has never run on this PC. | Nothing about you or your server. |
| `steamcdn-a.akamaihd.net` | To download Valve's SteamCMD, only if you choose that way to get the server files. SteamCMD then talks to Steam itself. | Nothing about you or your server. |
| `api.ipify.org` | To learn your public address: with **Go public** and **Check network**; about every 10 minutes while the server is public through a port that you opened yourself; and while the app looks for your server in BOIII's list, if BOIII's master server has not told the address. | Nothing about you or your server. |
| `master.ezz.lol`, `m.ezz.lol` (UDP 20810) | **Server list.** While a listed server is public and the window is open, the app looks for it in BOIII's list: every 45 seconds until it is there, then every 5 minutes. Also with **Check network**. | A request for the list. |
| the same | **Friend code.** While the server has one, every 5 seconds, also with the window closed. **Invite my BOIII friends** sends one more message per friend. | The server's friend code, a random token, and this PC's address in your home network, so that friends at home get in too. For invitations: the friend's code and the server's name. |
| `stun.cloudflare.com`, `stun.l.google.com` | Once each time the friend code is switched on, to see whether your network suits it. | A random number. |
| `discord.com` | Only if you set up a webhook on the Automation page: when something changes, and about every 10 minutes. | What the message shows: state, map, players, and how to join if you switched that on. |

In your home network, **Go public** asks the router to open the port (UPnP, NAT-PMP or PCP), and asks again while the server is public. To test the port, the app also sends a query to your own public address.

**BOIII and Steam are programs of their own.** BOIII updates itself, and announces a public server that is listed to its master server, which shows the address, name, map and players to everybody. On mobile data, this app asks it to repeat that every minute. Turn off **Show in BOIII's server list** to stop the announcements. The app opens Steam, Workshop, tunnel or release pages in your browser or in Steam only when you press the button for it.

## Limitations and troubleshooting

- **A friend cannot get in:** the Friends page has a card for that, and so has `bsm join`. Look for the words that BOIII shows your friend ("No response", "Missing DLC map", "Invalid sub-protocol" and others); it says what to do about them on your server. Every map except Shadows of Evil needs an add-on (DLC) of the game or a Workshop download, and BOIII lets nobody in without it. **Copy a message for friends** lists what they need.
- **New versions of Workshop maps:** a player with a newer version than the server cannot join. The app says when a map or mod is out of date. Once Steam has updated it on this PC, the server restarts with it when nobody is playing, or press **Restart now**.
- **Workshop rotation:** a known BOIII 3.0.0 issue can crash the dedicated server when leaving a Workshop map. For rotations containing Workshop maps, the app restarts the server on the next map, also when you closed the window and let it go on. Players rejoin with the same invite. Official-only rotations use the game's rotation system.
- **Save coverage:** saves restore the round, power, and supported player state, including points, weapons, ammo, attachments, and perks. Doors, buildables, Easter egg progress, GobbleGums, shields, and other equipment are not saved. Players are matched by name.
- **Network access:** the default server port is UDP `27017`; the local game uses another free port. If the game or another program has the server's port already, the server takes the next free one, and the invite shows it. Only with a tunnel or a port that you opened in the router yourself does it keep its port and tell you which program to close. Friends need a reachable LAN, VPN, or public/tunnel address. **Go public** opens the way in where the router allows it, and gives you a friend code for your friends where it does not (carrier-grade NAT, common on 4G/5G).
- **Menu controls:** action buttons, controller D-pad, and keys 1–4 are supported. Arrow keys require a one-time bind, available from the Mod menu page.
- **More than 4 players, game rules, script mods:** the scripts were checked with the parser from BOIII's script compiler, but have not run in the game yet. Workshop maps with scripts of their own may behave differently.
- **"No map" or "Crashed" at the top of the window:** the server runs, but nobody can join. The notice below says why, as far as BOIII says it: a mistake in a script, a crash, too much for the game (a big map with many mods), or a damaged file. Its buttons are the way out.
- **It stays at "Starting", or "The server closed by itself":** the notice shows what BOIII warns about, for example a map or a file that is missing. "Repair files" stops the server and replaces what is damaged or missing. A large Workshop map can take some minutes on a slow PC.
- **"Your internet address has changed":** many providers give out a new one every day or when the router restarts. The invite you sent leads nowhere then, and neither does the server in your friends' Favorites. Press **Copy new invite** and send it again. A tunnel (Friends page) keeps its address, and with **Also show how to join** on the Automation page, Discord always shows the current one.
- **New versions of this app:** the window asks GitHub once a day for the number of the newest release and shows a button when yours is older. GitHub sees your internet address, as every website does. Switch it off on the Setup page under **New versions of this app**; **Look now** there, or `bsm update`, asks at once.
- **Antivirus programs:** some take `boiii.exe` for something bad, because it changes the game while that runs, and block or remove it. The app says so and opens Windows Security for you. Whether you trust the file is your decision; the app downloads it only from [BOIII's release page](https://github.com/Ezz-lol/boiii-free/releases/latest). It does not change your antivirus program, and that can stay on.
- **Folder names in any language:** BOIII itself cannot read letters that are not in the PC's language for older programs. If your Windows account or the server folder has some, the server, "Play" and steamcmd are started through a link with a plain name in `C:\ProgramData\BoiiiServerMaker`. If BOIII ends at once when you open it yourself, try "Play".
- **Repair:** the quick startup check detects some zero-filled files. Use **Repair files** for a full comparison against the source installation.
- **Keyboard and screen readers:** the Tab key reaches everything in the window, and every control has a name for Narrator and other screen readers.
- **Graphics compatibility:** `BoiiiServerMakerClassic.exe` provides a fallback interface for systems that cannot run the main window.
- **Graphics and in-game info:** fog off and no aiming blur need BOIII 3.1 or newer on the server and on each player's PC; players with an older BOIII see no change. Map looks work only on maps that have them (Shadows of Evil, Kino der Toten). Anti-aliasing and ReShade-style filters are player-side settings and cannot be set by a server. In-game texts stay English: players' game fonts are not known to include Arabic. The on-screen info, chat commands, and countdown were checked with a test bot only; see [testing notes](docs/TESTING.md).

Opening the port of a real router, a friend joining from outside (with an address or a friend code), more than 4 real players, the menu in the hands of real players, SteamCMD downloads, and broader map/mod compatibility still need validation. See [testing notes](docs/TESTING.md) for recorded coverage and outstanding checks.

## Build from source

Build on Windows with [rustup](https://rustup.rs), which fetches the Rust version named in `rust-toolchain.toml` by itself, and Visual Studio Build Tools with **Desktop development with C++**, including a Windows SDK.

From the repository root:

```powershell
cargo build --release --locked
cargo test --workspace --locked
cargo xtask package
```

Application binaries are written to `target\release`. Packaging builds the shipping binaries separately and creates in `dist`:

- `BoiiiServerMakerSetup.exe`, the installer.
- `BoiiiServerMaker-portable.zip`, the same programs to unpack anywhere, with `portable.txt`.

Both contain the licences of all packages inside the programs. Packaging stops when one is missing; `cargo xtask licenses` writes only that file.

`installer\check.ps1` installs, updates and removes the result, as CI does. It uses the real list of apps of your Windows account, so it refuses to run where the app is in use: take a virtual machine or Windows Sandbox.

The installer is a Rust executable with an appended ZIP payload; WiX, Inno Setup, and NSIS are not required. Shipping binaries use the static C runtime and have local source paths remapped during packaging.

Installer automation:

```text
BoiiiServerMakerSetup.exe --silent [--dir DIR] [--no-start-menu] [--desktop] [--launch]
uninstall.exe --uninstall --silent
```

The exit code is 0 when it worked and 1 when nothing was changed or removed; `BoiiiServerMakerSetup.log` in the temporary folder (`%TEMP%`) says why.

The installer also updates the copy that is there, in its own folder and with the shortcuts it has. To move the program, choose another folder in the installer's window; with `--silent --dir DIR` you get a second copy instead. It replaces all files or none, and closes and reopens a window of the old version. A running server is not touched. It refuses a folder where it would replace a file that is not its own, such as your `README.txt`. Uninstalling stops the server, and leaves your data and the Windows Firewall rule "Boiii Server Maker".

### Repository layout

| Path | Purpose |
| --- | --- |
| `crates/bsm-core` | Steam discovery, server lifecycle, content, networking, saves, scores, and unit tests. |
| `crates/bsm-core/assets` | Scripts for the server: in-game menu, game rules, and more players. |
| `assets/icons` | Google's Material Icons font and its license. |
| `assets/branding` | App icon and banner sources (SVG/HTML) with the rendered PNG/ICO files; see `render.py`. |
| `crates/bsm-app` | Main desktop interface (`src/main_window`), classic fallback (`src/classic.rs`), and CLI (`src/cli.rs`). |
| `crates/bsm-setup` | Per-user installer and uninstaller. |
| `xtask` | Release build, installer packaging and licence notices. |
| `installer` | User guide bundled with the installer, and the trial of the finished packages. |
| `docs` | Testing notes, compatibility, publishing checklist, and the pictures of this page. |
| `docs/menu-selftest` | Integration helpers for a bot in an actual game server. |

## Contributing

Bug reports, compatibility reports, and focused pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for development checks and useful report details. Report security problems [in private](SECURITY.md). For publishing this project, follow the [GitHub publishing checklist](docs/PUBLISHING.md).

## License and acknowledgments

Project code is provided under the [MIT License](LICENSE). The icons are [Material Icons](https://github.com/google/material-design-icons) by Google (Apache License 2.0, `assets/icons/LICENSE.txt`). Router support uses [igd-next](https://github.com/dariusc93/rust-igd) (MIT) and, through it, [attohttpc](https://github.com/sbstp/attohttpc) (MPL-2.0), both unmodified. The downloads contain the licences of all packages, and where the source of the MPL one is, in `THIRD-PARTY-LICENSES.txt`. Game content and third-party software remain the property of their respective owners.
