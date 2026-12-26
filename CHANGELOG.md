# Changelog

## Unreleased

- **4G/5G gateway preview** adds game-only UDP forwarding, a ping check and automatic selection among community or private gateways. The built-in directory is empty pending approval of a public host. See [setup and limitations](docs/GATEWAY.md). For whoever runs a gateway, releases carry `bsm-gateway.zip` (Windows and Linux) and a static `bsm-gateway-linux-x86_64`, built and checked by CI. They are not in the installer.

**The short version**

- **Friends can join when no port can be opened**, as on many 4G/5G connections: the server gets a friend code of its own, for BOIII's launcher. It costs nothing and needs no other program. Two very strict networks may still not reach each other.
- **5 to 8 players, game rules, script mods, graphics and on-screen info**, all from the server: players install nothing.
- **The server looks after itself**: back after a crash, a reboot, a broken script or a full disk, and it says in plain words when it cannot.
- **Your settings, saves, bans and scores are kept**, also when another program holds their files.
- **English and Arabic**, small screens, the keyboard and screen readers.

**If you come from 0.51.0**: run the new Setup over the old version. Settings, saved games and the server folder stay. That version does not look for updates, so tell others who use it. BOIII now brings its own lobby script, and ours is removed from the server folder unless you changed it.

**New**

- **Simple view** opens with Host, Game rules, Friends, Scores and Setup. **Show all tools** restores the other pages and advanced controls. Whoever comes from an older version sees all of them. BSM remembers the view on this PC. Active rotations, saved presets and enabled mods remain accessible.
- **Team updates** shows joins, downs and power-ups. **Bonus loot** doubles points and upgrades mystery box weapons. Each shortcut has a separate Undo for the current session.
- **Survival HUD** adds health, timers and a round banner. **Perk Party** lets players buy every perk and keep their perks when downed. Both shortcuts are on Host under Game night and have independent Undo buttons.
- **Undo map pick** reverses the last Surprise me choice, including the order of a rotation. Changing the map or editing the rotation manually clears that undo.
- On **Host → Game night extras** in Simple view or **Host → Game night** with all tools visible, **Three-map tour** keeps the selected official map first and adds two other installed official maps. It leaves existing rotations alone. **Drop-in co-op** enables immediate late joins and catch-up points. Each button has its own Undo while its settings are unchanged.
- **Easy start** on Host gives two random upgraded weapons and a 10-point mystery box. **Wall to box** adds wall weapons to a fixed 10-point box. **Shuffle mode** chooses from eight modes and skips Round 10 Rush when continuing a save. Host and Game rules share one Undo.
- In Simple view, Play, Copy invite and Favorites appear when the server starts. Choose **Show all tools** to use them before starting.
- **Continue last game** on Host shows the newest playable save, its map, round and players. **Resume locally** backs up the slot and starts the server. The first player triggers loading. The same action is available as `bsm resume`.
- **Surprise me** picks a different installed map. With a rotation it moves the starting point and keeps the cycle intact. Without one it uses official maps only.
- **Team challenge** on Scores shows the last game's combined headshots toward 100 and the best round on that map.
- Start restores a missing or empty `machinecfg/playlists.info` from the local Steam dedicated server when available.
- **Quick play** in Game rules offers Box Party, Round 10 Rush and Roulette. Switch between them or undo the pick before starting. Selecting a save disables Round 10 Rush because the save supplies the round.
- **Server alerts** flash the Windows taskbar when a managed server starts answering locally or BSM detects a map failure. Return to BSM to see the server name and status.
- **Welcome messages** in Game rules and the HUD now have independent settings. An empty message in Game rules no longer clears the HUD greeting.
- **Go public** in the main header asks Steam for missing files and continues when they arrive. On compatible gateways the app can request a direct UDP port using PCP, including on mobile data. The header checks BOIII's list. Without a port mapping, listed hosts try native heartbeats alongside a backup friend code. The Friends page reports public player connections separately from listing status. Public play on carrier networks still needs testing.
- **5 to 8 players**, without a mod for anybody: a script on the server takes away the game's limit of four, finds a place to start for everybody, and shows the points of players 5 to 8. Host page, "Room for". The original maps are adapted where they count on four: the teleporter of Kino der Toten, Pack-a-Punch on Shangri-La, the lander of Ascension, and the fights and teleporters of the newer maps.
- **Game rules** page, on the server only: weapon sets (assault rifles, snipers, lucky dip, roulette, gun game and others, all with the weapons of the map), what comes out of the mystery box and what it costs, no perk limit, the start round, a zombie counter, joining a running game at once, points for late players, chat commands (`!help`), a new game when everybody has left, removing players who are away, and a welcome text. Also `bsm rules`.
- **Script mods**: take in `.gsc` files, folders or `.zip` archives, switch on as many as you like, and they run together. Players download nothing. The page names mods that change the same thing (also when this program's own scripts do), says when a file is missing that a script needs, and shows a mistake in a script with its line. Also `bsm scripts`.
- **A script that ends the map is named.** BOIII goes on running without a map when a script has a serious mistake, and nobody can join. The window now says "No map", names the script mod, the line and the reason, and offers "Switch it off and restart". Before, it said "Loading the map" or even "Running". `bsm status`, `bsm start` and the classic window say it too.
- **The server goes on without the broken part.** When a script mod, the mod menu, the game rules or the room for more than 4 players ends the map, the window, `bsm watch` and Start with Windows leave out only that part, start again, and say so. "Use it again" brings it back. Also `bsm start --wait N --mend` and `bsm scripts again`.
- **A crash is told from a map that loads.** After most crashes, BOIII goes on running without a map. The window now says "Crashed" and which script was running, if BOIII's crash report names one, and offers "Leave it out and restart" or "Restart without extras". The server is back within seconds instead of after five minutes. If it keeps crashing, it is tried once without the mod menu, the rules, the room for more than 4 players and the script mods, before it is given up.
- **The game's own errors are told too.** A map and mods that are too much for the game together, or a damaged file, end the map as well, and the window went on saying "Starting". It now says "No map", what BOIII says about the reason, and what helps: "Repair files" is one click away, and a server that somebody looks after is tried without the extras (mod menu, game rules, script mods).
- **A map that never comes up is explained.** When it starts, BOIII writes into its log what is wrong with the server's set-up, such as a map or a file that is missing, but the window only said "Loading the map". It now shows that warning at once, with "Restart" and "Repair files" beside it, and says so when a map is not loaded after three minutes. A server that closed by itself is no longer just "Stopped". Also in `bsm status`, `bsm start --wait` and "Go public".
- **Closing the window no longer leaves the server alone.** It closed without a word: the server ran on, but nobody started it again after a crash, kept the router's port open or kept banned players out, and the PC could go to sleep. Now it asks. "Keep it running" goes on looking after the server in the background, until it is stopped or a window opens again, and the Log page then shows what happened meanwhile. "Stop the server" stops it first. The classic window does the same, `bsm watch --background` starts it from a terminal, and `bsm status` says who looks after the server.
- **You hear about a crash that happened while the window was closed.** The server was started again, but only the Log page said so. Now the notice waits for you at the top of the window, with the time and how often it happened, until you press **OK**. `bsm status` says it too.
- **`bsm watch --background` in a script** comes back at once. When something read its output, that waited until the server was stopped. And `bsm status | findstr` no longer ends with an error message when the reader has seen enough.
- **The installer updates the copy that is there.** It always offered the standard folder, so whoever had chosen another one got a second copy, while "Start with Windows" went on opening the old one. Now it goes to where the program is, says from which version to which, and keeps the shortcuts as they are. Another folder in its window moves the program: the old folder is cleared (except for files of your own) and "Start with Windows" follows.
- **Uninstalling an old second copy** no longer stops the server and takes the shortcut and the entry in Windows Settings away from the newer one.
- **`bsm.exe` opened by a double-click** says what it is and opens the window app with Enter. Before, a black window only flashed up.
- **Every server is looked after, not only a public one.** A server for your home, a VPN or a tunnel stayed down after a crash until somebody saw it, and the PC could go to sleep in the middle of the game when nobody touched it. Now it is started again like a public one, the PC stays awake while somebody is playing (with a tunnel: as long as the server runs), and the window says when that has happened, so that you can tell your friends to join again.
- **`quit` typed into the server's console on the Log page** stops the server as "Stop server" does, instead of looking like a crash.
- **It tells you when Steam has finished the server files.** That download takes a while, and nothing said when it was over or that you had to come back. The window notices it now, lights up in the taskbar and offers to go on with **Start server** or **Go public**, whichever you had pressed. The same after a download with steamcmd. The Host page and Setup say while Steam is not done yet.
- **"Go public" looks for the server files first.** On a new PC it asked whether it may open the server to the internet, and only then said that the server files are missing.
- **"Install through Steam" without Steam** says that Steam is not on this PC, and what to do instead.
- **The taskbar button lights up** when the window has a question, a result or an error for you while you are doing something else.
- **An invite that only works at home says so.** Until the server is public, the invite has the address of your home network, and friends on the internet cannot use it. "Copy invite", the Friends page, the classic window and `bsm join` say that now, with **Go public** right beside it.
- **It says when the invite you sent has stopped working.** Many providers give out a new internet address every day. That was only on the Log page; now a notice with **Copy new invite** stays at the top of the window until you have copied it, also after the program was closed. `bsm status` says so too.
- **A public server is back sooner after the router has restarted.** When this PC loses its network or gets another address at home, the router is asked for the port as soon as the network is back, and once more after a minute if it does not answer yet. Before, that could take 10 minutes.
- **A server that runs for weeks keeps its port.** The log is shortened when it reaches 50 MB, and with its first lines went the port that BOIII had taken. If that was not the one from the settings, the app looked for the server at the wrong port, took it for hanging and could restart it with players in it. The first lines stay now.
- **The classic window says why nobody can join.** When the server closed by itself or a map does not come up, the reason is in its log, as in the main window.
- **It says when there is a newer version of this app.** Once a day the window asks GitHub for the number of the newest release. If yours is older, a button below the menu opens its page, and `bsm status` says so too. Nothing is downloaded or installed by itself. The switch is on the Setup page; `bsm update` looks at once.
- **It says when an antivirus program took `boiii.exe`.** Scanners can take BOIII for something bad. The download then ended with "not a Windows program", and a server that had worked asked for Setup again and again. Now the window, `bsm` and the Setup page say what has probably happened, where to look, and that it is your decision whether you trust the file. One button opens Windows Security. Nothing about the antivirus program is changed.
- **What the server says is kept.** BOIII writes to a console and not to the output it was started with, so the server logs were empty. A small helper (`server-output.exe` in the data folder, about 12 MB of memory) now starts the server and puts what it says into the log for as long as it runs, also with this program closed. Mistakes in scripts, crashes and the problem report depend on it. The Log page shows it under "Server" while it is written, mistakes in red, and so does `bsm log --follow`.
- **Mod menu**: weapon sets, camos, GobbleGums, places to go to, mystery box, a round picker, only headshots, game speed, no perk limit, a line that explains each entry, "Again" for what you did last, and letting single players into the menu.
- **Automation** page: restart every day while nobody plays (tried again if the server does not come back), stop when empty, messages in the game that take turns, and a Discord message that shows whether the server is online, the map and the players.
- **Go public**: one click starts the server, lets it through the Windows Firewall, opens the router's port (UPnP or NAT-PMP) and copies the invite. It asks before the first change, and says why when players on the internet cannot get in. Also `bsm public`, and in the classic window.
- A server is started again when it crashes or stops answering, from the last autosave when there is one. While it is public, the router is asked again after it restarted, and the PC stays awake.
- **A Workshop map with a newer version no longer locks players out unnoticed.** Whoever has the newer one cannot join. The window, `bsm status` and `bsm watch` now say so. As soon as Steam has the new files on this PC, the server restarts with them when nobody is playing, or at once with "Restart now".
- **Start with Windows** (off by default): the server comes back after a reboot.
- **English and Arabic**: the switch at the bottom of the sidebar changes the language of the window at once.
- **Graphics** page: a colour grade that the map has (black and white, negative, flare, Turned), and fog and aiming blur off in the players' games (BOIII 3.1 or newer). Players install nothing.
- **In-game** page: zombies left, health, timers and a round banner on the players' screens in one of six styles, lines for joins, downs and power-ups, a welcome text and messages that take turns.
- **Live actions** on the In-game page, and `bsm say` and `bsm save`: a message to everybody and a save while the server runs, and a countdown and a save before it is stopped or restarted.
- Autosave every few rounds, and `!save 1` and `!load 1` in the game's chat.
- The server follows the port that Proton VPN forwards, and the window says so when that changes.
- The top of the window says what a running job is doing, and how much of a long copy is done.
- The Host page lists the players: kick, ban, allow again, and a message to everybody. Also `bsm players`, `kick`, `ban`, `unban` and `say`.
- A new window: Google's Material icons, a header with the map, the players, the running time and the memory, a gallery with map pictures and search, first steps for new hosts, and a notice with "Restart now" when changes wait for a restart.
- "Copy a message for friends": what a new player needs, where to get the map and the mod, and the command to join.
- **It says when a map needs a DLC.** BOIII lets nobody in who does not have the add-on that the map belongs to (Awakening for Der Eisendrache, for example). The message for friends, the Host page and the Friends page now name it.
- **"A friend cannot get in?"** on the Friends page, and in `bsm join`: pick what BOIII says to your friend, and read what to do about it. The advice fits your server: whether it is open to the internet, has a password, and which maps it plays.
- A console line on the Log page for commands to the server, a search in the log, and a ranking of players on the Scores page.
- Shortcuts: Ctrl+1 to Ctrl+9 for the pages, F5 looks for new maps and mods, Esc closes a question.
- **Screen readers and the keyboard.** Every button, switch and input of the window has a name that Windows' Narrator and other screen readers can say, and a change of the server's state is announced. The Tab key reaches everything, shows where it is and scrolls along; Page Up and Page Down scroll the page.
- **Copy problem report** on the Log page, and `bsm report`: what a bug report needs, without passwords, account names and internet addresses.
- **The last game is kept when a new one starts.** The autosave of a new game soon wrote over the one of a long game. Now that one stays as "Before the last start" on the Host page, or `bsm start --continue before`.
- **It asks before something is lost:** stopping or restarting while somebody plays, and deleting a saved game, a script mod or a preset.
- **The licences of all software inside** come with the installer and the portable zip. The guides say what this program contacts on the internet, and when. Downloads can be checked with `SHA256SUMS.txt` and GitHub's proof of where they were built.

- **The whole window is in Arabic**: questions, notices, hints and what a screen reader says too, with one word for each thing. Commands, paths and addresses read correctly: `!save 1` was shown the wrong way round.

**Changed**

- Presets also remember the game rules and the script mods.
- "Mods" and "Game rules" have pages of their own; "Cheats" is called "Mod menu".
- The window needs half the memory (about 180 MB instead of 360 on a laptop with two graphics cards), and leaves the faster card to the game.

**Safer**

- **A password typed while the server runs counts before it goes public.** "Go public" opened the running server as it was, without that password, and put the password into the invite. Now it asks, and restarts the server first. The same goes for who may use the mod menu.
- **`bsm` no longer saves over damaged settings.** The next command after a damaged file made a lost password permanent. Now only `bsm setup` saves then, and every other command says what is lost.
- **Go public asks once more after the update**, also `bsm public` in a script without `--yes`: the approval now belongs to one server with its port, its list entry and its password.
- **Your settings are not reset when their file cannot be read.** When an antivirus or backup program held the file, the defaults could be saved over it. Now the program says so, saves and starts nothing, and tries again. Bans, scores and the note about the router's port are safe in the same way.
- **One wrong value no longer resets everything.** Only that value goes back to its default, and the program names it. A copy of the damaged file is kept. The server is not opened to the internet by itself after that, because its password may be among what was lost.
- **An older version keeps the settings of a newer one** when it saves.
- **Setup leaves your own files alone.** In a folder that had your own `README.txt`, for example, it replaced that file for good. Now it stops and says which file is in the way. It no longer moves a portable copy without its data.
- **A player's name or message can no longer pass for a crash, a game error or a finished game.**
- **A server that was closed stays closed**, also when the router was being asked for the port at that moment. A new address from the router is only used when it is confirmed.
- "Copy problem report" also hides earlier passwords, what was typed into the console, and your Windows user name in the settings.
- Script mods have a size limit, and BOIII is not started through a link folder of another Windows account.
- **Only a public server is in BOIII's server list.** Before, every server was announced there from its start on, also one for your home network or behind a tunnel, together with your internet address. Now "Go public" announces it, right after the port is open, and "Close to the internet" ends that. The switch "Show in BOIII's server list" on the Friends page (`--listed off`) keeps a public server out of it. If you opened the port in your router by hand, see the next point.
- **"I opened the port myself"** (Friends page, `--forwarded on`) is for a router without UPnP or NAT-PMP. Many routers do not let a PC try its own public address, so "Go public" could not see a port that you had forwarded, and said that the server was not public. With the switch on it asks the router nothing, gives you the invite, and follows your public address when the provider changes it.
- **"Close to the internet" says what is still open:** a port that you opened in the router yourself, a tunnel, or a port that the router did not close. Before, it said that the server was closed.
- The server's remote console gets a random password at every start. Before, it had none.
- Settings, scores and bans survive a crash or a full disk while they are written; a damaged file is kept aside. A file that a virus scanner holds, or that is being replaced at that moment, no longer counts as empty: the next save could have put the defaults in its place.
- "Add to favourites" leaves the game's list alone when it cannot be read. Before, the list could be replaced by this one server.
- A setup that was cut off (window closed, crash, power cut) is finished by the next one. Before, a half-copied game file could pass as complete, and "Setup complete" was shown with a damaged map.
- An update replaces all files or none, also while the program is open: its window is closed and opened again as the new version, and a running server keeps running. Before, an update could stop halfway and leave old and new files side by side.
- Uninstalling stops the server and closes its port on the router. Before, the server ran on unseen.
- A mistake in this program no longer ends the care for a public server: it is shown on the Log page, written to `crash.log` in the data folder, and a window that fails opens again.
- A server can run for weeks: its logs are shortened or put aside at 50 MB, and only what is new in them is read. Before, the whole game log was read every two seconds.
- Closing the window in the middle of a setup, start or "Go public" asks first.
- Setup checks the free space before it copies, and waits for Steam to finish an install.
- A start and a stop from two programs at once no longer leave a server running.

**Fixed**

- **A saved game that another program holds is not taken for missing.** "Continue last game" could have gone on from an older one.
- **A server that cannot be started again can be given up, and is not forgotten.** While it is tried again every few minutes, there is a Stop button, and closing the window asks whether to go on trying.
- **Start with Windows waits for the settings** when an antivirus or backup program holds the file at that moment.
- **"Continue from save" loads once.** Every later game on that server jumped back to the saved round, also after "Restart map" and "New game when everybody has left". It also keeps your map rotation now.
- **The welcome message of the In-game page appears.** The welcome text of the game rules replaced it, usually with nothing.
- **Players who come back late keep their saved points, weapons and perks**, also when the server saves or crashes before they are in. Leaving and joining again no longer gives the saved points a second time.
- Weapon sets and the gun game go on after a saved game. `!give` no longer creates points. "May use this menu: OFF" holds when the player joins again. Two zombie counters no longer lie on top of each other. Low gravity ends with the map.
- **A map that never comes up is given up.** The server was started again every 15 minutes for ever. Now it is tried a few times, and the log says what to do.
- **A start that fails for a passing reason is tried again.** When the port was taken or the disk was full, the server was given up after a minute. Now it is tried every 10 minutes until it runs or you stop it.
- **A server that crashes right after another window restarted it is started again.** If it was gone within two seconds, nobody took care of it.
- **Pressing Start on a running server leaves it public.** It was closed to the internet, and then the start failed.
- **A slow restart no longer ends the care for the server.** `bsm watch` and the background helper gave up while another window was still starting it.
- **A new official map no longer needs a new setup.** Its files are copied from the game when the server starts.
- **The server uses the current Workshop files after a move to a new drive.** Links to an old copy in another Steam library are made again. Your own folders and links stay.
- **"Repair files" compares sound files too**, and sounds of your maps that come from another version of the game are replaced at the next start.
- **Your own `servermaker_custom.cfg` is kept when it was saved as UTF-16.** It was replaced by an empty one. The checklist says how to save it so that BOIII can read it.
- **`bsm rules` and `bsm scripts` work while the window is open.** The window wrote its own settings over theirs.
- **The window fits on small screens.** On a laptop with large letters, its lower part was behind the taskbar.
- **The Tab key reaches everything.** It got stuck on greyed-out fields. Fields have a border, and red and blue labels are brighter.
- **"No response" at home names the Windows Firewall**, and the first start says what to choose when Windows asks.
- Errors about files say what to do. Typing and sliders no longer wait for the disk, and the window says when your settings could not be saved.
- A script mod whose installation was cut off can be switched off again. A very large Workshop picture no longer closes the window. Setup says first if Black Ops III is missing.
- Uninstalling says when the server could not be stopped, and that the firewall rule stays.
- The newest log is the newest, also after the PC's clock was set back.
- **A Windows account with letters like Ш or ع.** BOIII cannot read a folder name with letters that are not in the PC's language for older programs, for example `C:\Users\Максим` on an English Windows, and the server folder is below that folder. The server ended at once, with nothing but an error number. BOIII is now started through a link with a plain name (in `C:\ProgramData\BoiiiServerMaker`), the game from "Play" and steamcmd too. Script mods with such file names no longer end the server either, and a script that you put there by hand is named.
- **The game may be open before the server.** The game takes UDP port 27017 when it is free, and "Start server" then only said that the port is in use. So did every restart after a crash. Now each start uses the next free port, as "Go public" already did, says which program has the other one, and the invite, the router and the port box follow. With a tunnel, or a port that you opened in the router by hand, the server has to keep its port: there it says which program to close.
- **The server is found when BOIII moves it.** If the game took the port while the server was still loading, BOIII quietly used the next one. This program went on asking the old port, where the game answered: it showed the state of your own game as that of the server, the invite led to it, and commands got no answer.
- **The first start on a new PC.** If nobody had played with BOIII on a PC yet, the server ended at once with "Missing required data": BOIII downloads its data files only when it starts as the game, not as a server. Setup, "Start server" and "Go public" now fetch them (8 MB) from the place where BOIII gets them, and check every file.
- **No black window beside the server any more.** BOIII opened a console window of its own, and closing it ended the server. A server started with `bsm start` ended when that terminal was closed. Both are over: the server has a console that nobody sees.
- **An update of BOIII no longer looks like a crash.** BOIII replaces itself when there is a new version, and has another name and then another process number meanwhile. The start waits for it and says so, and a later update is followed too. Before, the server could show as stopped, and a stop in the middle of the update left the server folder without its program.
- **Several players can join through a tunnel at the same time.** Behind playit.gg everybody comes from one address, and BOIII only takes five attempts to join in ten seconds from an address. With a tunnel address switched on, that limit is off.
- **Workshop maps that throw players out while they load**, such as Kowloon and Daybreak: with a workshop map in the rotation, BOIII's own remedy (`-mitigatepacketspam`) is switched on.
- Esc on the question "Close now?", while something is still being done, closed the window and stopped the job halfway. It keeps the window open now.
- Enter in the map gallery always took the first map, also when another one was selected with the Tab key.
- Workshop links that point to a folder that is gone are replaced.
- **"Sound bank ... failed to load" after changing to another copy of the game.** The server's sound folder can be a link to the game. When it led to a copy that was used before and is still there, but without the sounds of the map, the map ended at every start and "Go public" could not finish. The link now leads to the game that is in use.
- The server no longer says `Unknown command "it"` when it reads its configuration.
- A map chosen by hand wins over a rotation that starts with another map.
- A rotation moves on with the scoreboard switched off, skips a map that does not start or is not on this PC any more, and tries again when no map starts. A map that crashes the server twice gives way to the next one.
- Invites no longer name the address of a virtual adapter (WSL, Hyper-V, VMware, VirtualBox, Docker).
- The status line and the map picture stay inside a narrow window.
- Only the newest 30 server logs are kept.
- A website that stops answering no longer holds up setup or "Go public" for ever.
- A port that another program holds on 127.0.0.1 only counts as taken; before, the server could stay at "loading the map".
- The window no longer needs a graphics driver with Vulkan or OpenGL: it is drawn with DirectX 12, which is part of Windows and was missing by mistake.
- "Check network" no longer tells you to go public when the server is public already.
- Loading a saved game gives back all three weapons of a player with Mule Kick; before, one was lost. A save with weapons of a mod that is switched off no longer leaves the player without a weapon.
- "Drop current weapon" in the mod menu keeps the player's only weapon. Some mods end the game for a player without one.

## 0.51.0

- First public release.
