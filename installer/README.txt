Boiii Server Maker
==================

Hosts a Call of Duty: Black Ops III Zombies server for the BOIII client on
your own Windows PC.

What you need
-------------
- Windows 10 or 11, 64-bit.
- Call of Duty: Black Ops III installed through Steam, with Zombies.
- An internet connection for the first setup.

This program contains no game files. It uses the files of your own Black
Ops III install, the free Steam tool "Call of Duty: Black Ops III - Unranked
Dedicated Server" (Steam app 545990) and the BOIII client (boiii.exe), an
unofficial community program that it copies from your game folder or
downloads from the BOIII project's release page.

How to use it
-------------
1. Start "Boiii Server Maker" (Start Menu) or BoiiiServerMaker.exe.
2. On the Host page choose a map (and a mod if you want one).
3. Press "Start server". The first time this also sets everything up; the
   header then shows Starting and, after up to a minute, Running.
   If it says the server files are missing, the Setup page opens: press
   "Install through Steam" (easiest), wait for Steam to finish, and press
   Start server again. Without the Steam client use "Download with
   steamcmd": type your Steam login name in the box first; the password is
   typed in steamcmd's own window, never in this program. With the Steam
   mobile app, approve the sign-in on your phone straight away; if it times
   out, choose "Try again".
4. Press "Play" to open the game on this PC. It starts BOIII on a port of
   its own, so it runs next to the server. When the game shows its main
   menu, press the ~ key, paste with Ctrl+V and press Enter: the command
   that joins your server is already on the clipboard. (The game cannot be
   told to join by itself; the paste is needed.)
5. Press "Copy invite" and send it to your friends. They paste it into the
   game console (the ~ key).
6. Press the star to put your server into the game's Favorites list on this
   PC (server browser > Favorites). Close the game first: it reads the list
   when it starts. Press the star again if you change the port.
7. "Stop server" stops it. Closing the window does not stop the server.

The pages
---------
Host      Map, mod, server name, password, players, port, the map rotation
          and presets. A preset remembers the map, the mod, the rotation
          and the cheat switches. The server name is shown at the top.
Cheats    The in-game mod menu and the switches that apply to every player.
Graphics  Map looks (colour grades the map has) and display settings for
          every player. Shows the BOIII version found in the server folder
          and which maps have the chosen look.
In-game   On-screen info, feed lines, announcements, saved-game options and
          live actions (messages and saves while the server runs).
Friends   The invite, the other addresses of this PC, a tunnel address
          (Playit) for invites, and "Check network", which looks at the
          firewall, your public address and the BOIII server list. It
          changes nothing.
Setup     The checklist, Run setup, Repair files, getting the server files,
          and the folders.
Scores    Best games: the round reached and each player's kills, headshots,
          points and downs, recorded when a game ends.
Log       What the program did.

Language: the switch at the bottom of the sidebar shows the window in
English or Arabic (العربية). It changes at once. The log, error messages from
the server tools, the classic window and the command line stay English, and so
does everything players see in the game.

If the window does not open or looks broken (very old graphics driver),
start BoiiiServerMakerClassic.exe in the program folder: the same functions
with plain Windows controls.

Shortcut: "BoiiiServerMaker.exe --do start" opens the window and starts the
server straight away.
Maps and mods
-------------
"Map" lists every Zombies map this PC can host: the official maps you own
and the Steam Workshop maps you are subscribed to (marked "workshop").
The base game has Shadows of Evil; the other official maps come with the
DLC packs. Install a DLC in Steam (Black Ops III > Properties > DLC), then
press "Check again": the next Setup or Start copies its map into the server
folder by itself.
"Mod" lists your Workshop mods; "No mod" is the normal game. To get more,
subscribe in the Steam Workshop, let Steam finish downloading, and press
"Check again". Workshop content is linked into the server folder, never
copied. Friends need the same Workshop map or mod; BOIII offers to download
it when they join.

Saving a game
-------------
In the game, open the mod menu > Save / Load and save to slot 1, 2 or 3.
Or switch on "Autosave every round" on the Host page (slot "auto").
A save keeps the round, the power, and each player's points, weapons
(with ammo, Pack-a-Punch and attachments) and perks. Doors, buildables,
gobblegums and easter-egg progress are not saved.

To continue later, even after closing the server: on the Host page, under
"Saved games", press Continue next to the save, then start the server.
It loads as soon as the first player is in. Players get their things back
by name, so everyone should use the same name as when the game was saved.
You can also load a slot at any time from the mod menu (same map only).

Map rotation
------------
On the Host page, add maps to the rotation to play them one after another.
When a game ends the next map loads; after the last it starts at the top.

Official maps only: the game changes the map itself.
With a workshop map in the rotation: this program changes the map, by
restarting the server on the next one a few seconds after the game ends
(the game itself crashes when it leaves a workshop map). Keep the window
open. Players are dropped at the change and rejoin with the same invite.
From a terminal, "bsm next" does the same change by hand.

Mod menu
--------
Switch on "Mod menu" on the Cheats page and start (or restart) the server.
In the game:

    open / close   hold AIM and press MELEE
    down           FIRE
    up             AIM
    select         USE
    back           MELEE

It also works with the D-pad of a controller, or keys 1 and 2 (up, down),
4 (select) and 3 (back). To use the arrow keys, press "Copy arrow-key
command" on the Cheats page and paste it once into the game console (~).
Every player who wants the arrow keys does this once; the game remembers.

The menu has:
  Player     god mode, infinite ammo, zombies ignore me, auto revive,
             invisible, run speed, unlimited sprint, no weapon spread, fly,
             third person, teleport, save and return to a position, revive
  Points     add, take, set to 0, double points for all
  Weapons    max ammo, Pack-a-Punch one or all, give any weapon of the map,
             drop, reset to the starting weapon
  Perks      all, none, one, keep perks when down
  Power-ups  drop any power-up of the map
  Zombies    kill all, insta-kill, freeze, speed, bring to crosshair,
             stop spawning
  Round      next, skip, go to a round
  Map        power on, open all doors, low gravity, end game, restart
  Everyone   god mode, ammo, points, perks, Pack-a-Punch, revive, teleport,
             freeze the other players
  Save/Load  save to slot 1-3, load a slot or the autosave, autosave on/off
  Players    for one player: points, perks, ammo, revive, god mode, freeze,
             Pack-a-Punch, bring, go to, kick
Fly: switch it on, then hold SPRINT to move where you look. Fly and
"Teleport to crosshair" can take you outside the map; the game normally
kills players there, so both switch that off for you until you respawn.

"Only for" limits the menu to the names you list (comma separated).
Leave it empty and every player on the server can open it.

The switches under "For every player, from the start" work without the
menu: god mode, infinite ammo, all perks, insta-kill, double points, keep
perks, and starting points.

With everything switched off the server runs a normal game and no extra script
is placed in the server folder.

Graphics
--------
On the Graphics page. Nothing is installed on the players' PCs.

Map look: a colour grade the map itself has, for every player. Black and
white works on Shadows of Evil and Kino der Toten; Negative, Flare and Turned
work on Kino der Toten. Other official maps stay as they are. Workshop maps
are checked when they load and skipped if they have none. The page lists the
selected map, or the maps of the rotation, with yes or no.

Player display: "Fog off" turns the map's fog off and "No aiming blur" turns
off the blur when aiming down sights, in each player's game. Both need BOIII
3.1 or newer in the server folder and on each player's PC; players with an
older BOIII see no change. Their own settings come back when they leave. If
the server folder has an older BOIII, these are left out; BOIII usually
updates itself when the server starts, and the version is checked again then.

Not possible from a server: anti-aliasing, sharpening, brightness, sun, sky
and ReShade-style filters. They are settings or programs on each player's own
PC. Players set anti-aliasing and brightness in the game's Options menu.

In-game info
------------
On the In-game page. Each item is its own switch, off by default. Options on
this page apply at the next server start; while the server runs, a banner
offers Restart.

On screen (top left or top right of each player's screen): Zombies left,
Health, Timers (round time and game time). Round banner: "ROUND 12" in the
middle when a round starts.

Style: the look of everything this program shows in the game, so your server
looks like your own. Choose a style (Classic, Blood, Neon, Gold, Toxic or
Ghost); it colours the on-screen info, the round banner, the countdown, the
feed lines and the announcements, and some styles add a dark panel behind the
info. Choose the side (top left or top right), the text size (small, normal
or large) and an optional title line above the info, such as your server's
name (up to 32 characters; colour codes like ^1 work). The page shows a
preview of a player's screen.

Feed messages: joins and leaves; downs, revives and bleed-outs; power-ups
dropped.

Announcements: a welcome message, shown to each player on first spawn; and
rotating messages, one per line, up to 6 lines of up to 100 characters,
shown every 1 to 120 minutes. Use plain letters, digits and punctuation: no
quotes, backslashes, semicolons, |, or accented letters.

Saved games: autosave every N rounds (slot "auto"). Announce saves tells
everyone when the game is saved; loads are always announced. Players can type
!save 1 or !load 1 (slots 1 to 3) in the game chat. Choose whether everyone
may do this, or only the players in the mod menu's list.

Live actions: the in-game script reads commands from this program through a
file in the server folder. No remote console and no extra network port are
used. Switch it on and restart the server once. While the server runs and the
game reports in, the page shows "Send to all players" and "Save now" (slot 1,
2 or 3). The countdown ("restarting in N seconds": off, 10, 30 or 60 s) is
shown to players before the program stops or restarts the server, and before
it changes to the next Workshop map of a rotation. "Save before stopping"
saves to slot "auto" first.

If the server stays at "loading the map"
----------------------------------------
A power cut or a full disk during setup can leave game files in the server
folder with the right size but damaged content. Stop the server and press
"Repair files" (command line: bsm setup --repair). It compares every game
file with the Steam install and the game and replaces the damaged ones.
Your own settings, logs and player data are left alone.

Playing on the same PC: the server uses UDP port 27017 by default and the
game uses another one, so both can run together. Change "UDP port" if 27017
is taken.

Command line
------------
bsm.exe does the same from a terminal:

    bsm status
    bsm maps
    bsm mods
    bsm setup --map zm_zod --port 27017
    bsm setup --map zm_town --mod none --menu on --start-points 5000
    bsm start --wait 180
    bsm play
    bsm stop
    bsm stop --now
    bsm say "Restarting after this round"
    bsm save 1
    bsm join
    bsm help

The options for the new features are saved like the others: --fog-off,
--black-white, --hud-zombies, --hud-health, --hud-timers, --hud-round,
--map-look, --dof-off, --feed-joins, --feed-downs, --feed-powerups,
--hud-style, --hud-position,
--hud-size, --hud-title, --welcome, --messages,
--messages-every, --autosave-every, --save-announce, --save-who, --chat-saves,
--live, --countdown and --save-on-stop. "bsm help" describes each one.
"bsm say" and "bsm save" need --live on at the last start.

Where things are kept
---------------------
Settings, logs and the server folder:  %LOCALAPPDATA%\BoiiiServerMaker
Your own extra server settings:        <server folder>\zone\servermaker_custom.cfg

Portable use: create an empty file named portable.txt next to
BoiiiServerMaker.exe. Everything is then kept in a "data" folder beside the
program and the whole folder can be moved to another drive or PC.

The program folder itself can be moved or copied anywhere at any time.
Nothing in it depends on where it is.

Removing it
-----------
Windows Settings > Apps > Boiii Server Maker, or run uninstall.exe.
The server folder and settings are kept; delete
%LOCALAPPDATA%\BoiiiServerMaker yourself if you do not want them.

Not affiliated with Activision, Treyarch, Valve or the BOIII project.
