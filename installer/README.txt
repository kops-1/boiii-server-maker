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
2. On the Host page press "Choose another map" and click a picture.
3. Press "Start server". The first time this also sets everything up; the
   header then shows Starting and, after up to a minute, Running.
   If it says the server files are missing, the Setup page opens: press
   "Install through Steam" (easiest) and leave the window open. It lights up
   in the taskbar when Steam has finished, and offers to go on from there.
   Without the Steam client use "Download with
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

Playing with people outside your home
-------------------------------------
Press "Go public" instead of "Start server". It starts the server, lets it
through the Windows Firewall, asks your router to open the port, and copies
the invite. The first time it tells you what it will change and asks; after
that it is one click. Windows also asks for permission for the firewall.

"Stop server" closes the router's port again. While the server is public, this
program keeps the PC awake, asks the router again after the router restarts,
and starts the server again when it crashes or stops answering (with
"Autosave every round" on, from the last round). If it keeps crashing, it
runs without the mod menu, the game rules, the room for more than 4 players
and the script mods, until you press "Use it again".

A server that is not public is started again as well, and the PC stays awake
while somebody is playing on it.

You can close the window: it asks whether the server shall go on. If so, a
small program without a window (bsm.exe) looks after it until the server is
stopped or you open the window again. The Log page then shows what happened
meanwhile.

"Start with Windows" (Host page, off until you switch it on): after a reboot
the window opens and starts the server again, as soon as you have signed in
to Windows. If it was public, it is public again. Uninstalling this program
takes the entry out of the startup apps.

If it says the server is not open to the internet yet:
- "Your router did not answer": switch on UPnP (or NAT-PMP) in the router's
  settings and press "Go public" again. Or forward the UDP port to this PC
  there by hand, switch on "I opened the port myself" (Friends page) and
  press "Go public" again.
- "Your provider shares one address" (common on 4G/5G): no program can open
  a port then. Use a free UDP tunnel such as playit.gg (Friends page), or
  Radmin VPN with friends you know.

A public server is in BOIII's server list, where everybody in the game can
find it. "Show in BOIII's server list" (Friends page) keeps it out. A server
that is not public, or that uses a tunnel, is never in the list.

Strangers can join a public server without a password. Set a password, or
leave the mod menu off: with the menu on and "Only for" empty, everyone can
use every cheat, and a name on the list can be copied by a stranger.

Somebody misbehaves? While the server runs, the Host page lists the players:
"Kick" removes one, "Ban" also removes them whenever they come back ("Allow
again" undoes it). Below the list you can send a message to everybody in the
game. Someone determined can return as a new player, so a password is the way
to keep strangers out for good.

The firewall rule stays after "Stop server". To remove it: Windows Security >
Firewall > Advanced settings > Inbound Rules > "Boiii Server Maker".

The pages
---------
Host        Who is in the game (while the server runs), the map, server name,
            password, room for players, port, the map rotation, saved games
            and presets. A preset remembers the map, the rotation, the mods,
            the game rules and the cheats.
Game rules  Weapon sets, the mystery box, the start round, chat commands and
            more. Everything here works without a mod for the players.
Mods        Script mods for the server, and one Workshop mod.
Mod menu    The menu in the game, and cheats that apply to every player.
Graphics    Map looks (colour grades the map has) and display settings for
            every player. Shows the BOIII version found in the server folder
            and which maps have the chosen look.
In-game     On-screen info, feed lines, announcements, saved-game options and
            live actions (messages and saves while the server runs).
Friends     The invite, a message for friends who have never joined, "Go
            public", "Check network" (which changes nothing), the addresses
            of this PC, and a tunnel address (Playit) for invites.
Automation  Daily restart, stop when empty, messages in the game, Discord.
Scores      The best games and the best players, recorded when a game ends.
Setup       The checklist, Run setup, Repair files, getting the server files,
            and the folders.
Log         What the program did, and a line for commands to the server.
            "Copy problem report" puts what a helper needs to know on the
            clipboard, without passwords, account names and internet
            addresses.

Keys: Ctrl+1 to Ctrl+9 open the first nine pages, F5 looks for new maps and mods. The
Tab key reaches every button. Screen readers such as Narrator work too.
When a change needs a restart of the server, the window says so and has a
button for it.

Language: the switch at the bottom of the sidebar shows the window in
English or Arabic (العربية). It changes at once. The log, error messages from
the server tools, the classic window and the command line stay English, and so
does everything players see in the game.

If the window does not open or looks broken (very old graphics driver),
start BoiiiServerMakerClassic.exe in the program folder: the main functions
with plain Windows controls. Game rules and script mods you have chosen stay
on there; "bsm rules" and "bsm scripts" change them.

Shortcut: "BoiiiServerMaker.exe --do start" opens the window and starts the
server straight away. "--do public" goes public.

Maps and mods
-------------
The gallery shows every Zombies map this PC can host: the official maps you
own and the Steam Workshop maps you are subscribed to (marked "Workshop").
The base game has Shadows of Evil; the other official maps come with the
DLC packs. Install a DLC in Steam (Black Ops III > Properties > DLC), then
press F5: the next Setup or Start copies its map into the server folder by
itself.
To get more, subscribe in the Steam Workshop, let Steam finish downloading,
and press F5. Workshop content is linked into the server folder, never
copied.

When a map gets a new version, players who have it cannot join a server with
the old one. The window says so. Once Steam has updated the map on this PC,
the server restarts with it when nobody is playing, or press "Restart now".

There are two kinds of mods (Mods page):

Script mods   .gsc files that run on the server. Switch on as many as you
              like; they run together. They work for every player, and nobody
              has to download anything. Add them with "Add files", "Add
              folder", or drop files, folders or .zip archives on the window.
              If two of them change the same thing, the page says so: only
              one of the two then works. It also says when a script needs a
              file that is not there. If one has a mistake, the page shows
              the file and the line. A bad mistake ends the map, and nobody
              can join: the window then says "No map", names the mod, and
              offers "Switch it off and restart". A public server does not
              wait for you: it leaves out the broken part and starts again.
              "Use it again" brings the part back. A script can do everything
              the server can, so only add scripts from people you trust.
Workshop mod  One at a time; the game cannot load two, and they cannot be
              merged. Players need it too: BOIII offers them the download
              when they join and switches it on. The same goes for Workshop
              maps.

More than 4 players
-------------------
The game is made for four. Choose 5 to 8 under "Room for" (Host page), and a
script on the server makes room; players need no mod. Players 5 to 8 look
like one of the map's four characters, and see their points in a line of
their own. The original maps are adapted where they count on four players,
such as the teleporter of Kino der Toten and Pack-a-Punch on Shangri-La.
Workshop maps can have limits of their own.

Game rules
----------
Weapon set    What everybody starts with: two weapons of one kind, two by
              chance ("Lucky dip"), another one every round ("Roulette"), or
              the next one after every 15 kills ("Gun game"). The weapons
              are those of the map. New weapon models are files that every
              player needs, so they only come with a Workshop mod.
Mystery box   Every gun, only the weapon set, or only wonder weapons; for 10
              points; never moving; with Pack-a-Punched weapons.
Game          Start in a later round, a counter of the zombies left, no limit
              for perks, joining a running game at once, and points for
              players who come late.
Players       A welcome text; chat commands (!help, !round, !stats, !players,
              !give NAME POINTS, !stuck); a new game when everybody has left;
              removing players who do nothing for some minutes.

Automation
----------
These work while the window is open, and in the background when you close it
and keep the server running.

Restart every day   At the hour you choose, as soon as nobody is playing.
Stop when empty     After the minutes you choose. Closes the router's port.
Messages            One per line; they take turns while somebody plays.
Discord             One message in a channel that always shows whether the
                    server is online, the map and the players. In Discord:
                    Edit Channel > Integrations > Webhooks > New Webhook >
                    Copy Webhook URL, and paste it on the page. How to join
                    is only shown if you switch it on: everybody in the
                    channel then sees the address and the password.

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
(the game itself crashes when it leaves a workshop map). Players are
dropped at the change and rejoin with the same invite.
From a terminal, "bsm next" does the same change by hand.

Mod menu
--------
Switch on "Mod menu" on the Mod menu page and start (or restart) the
server.
In the game:

    open / close   hold AIM and press MELEE
    down           FIRE
    up             AIM
    select         USE
    back           MELEE

It also works with the D-pad of a controller, or keys 1 and 2 (up, down),
4 (select) and 3 (back). To use the arrow keys, press "Copy arrow-key
command" on that page and paste it once into the game console (~).
Every player who wants the arrow keys does this once; the game remembers.

The menu has:
  Player       god mode, infinite ammo, zombies ignore me, auto revive,
               invisible, run speed, unlimited sprint, no weapon spread, fly,
               third person, teleport, save and return to a position, revive
  Points       add, take, set to 0, double points for all
  Weapons      any weapon of the map, max ammo, Pack-a-Punch one or all,
               camos, drop, reset to the starting weapon
  Weapon sets  two weapons of one kind, for you or for everybody
  Perks        all, none, one, keep perks when down
  GobbleGums   any gum of the map
  Power-ups    drop any power-up of the map
  Zombies      kill all, insta-kill, freeze, speed, bring to crosshair,
               stop spawning, only headshots count
  Round        go to any round, next, skip
  Map          power, doors, mystery box, no perk limit, game speed, low
               gravity, end game, restart
  Places       go to a perk machine, the box, the power and others
  Everyone     god mode, ammo, points, perks, Pack-a-Punch, revive, teleport,
               freeze the other players
  Players      for one player: points, perks, ammo, revive, god mode, freeze,
               Pack-a-Punch, bring, go to, let into the menu, kick
  Save / Load  save to slot 1-3, load a slot or the autosave, autosave on/off
  Again        does once more what you did last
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
this page apply at the next server start; while the server runs, a notice
offers a restart.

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

If it says "No map" or "Crashed", or stays at "loading the map"
---------------------------------------------------------------
Nobody can join then. The notice in the window says why, as far as BOIII says
it: a mistake in a script, a crash, too much for the game (a big map with many
mods), or a damaged file. Its buttons are the way out.

If the server stays at "Starting", or closed by itself, the notice shows what
BOIII warns about, for example a map or a file that is missing. A large
Workshop map can take some minutes on a slow PC.

A power cut or a full disk during setup can leave game files in the server
folder with the right size but damaged content. Stop the server and press
"Repair files" (command line: bsm setup --repair). It compares every game
file with the Steam install and the game and replaces the damaged ones.
Your own settings, logs and player data are left alone.

New versions of this program
----------------------------
Once a day the window asks GitHub for the number of the newest version. If
yours is older, a button below the menu opens the page with it. Nothing is
installed by itself: run the new installer. It finds the folder that the old
version is in; choose another one to move the program. Your settings stay, and
a server that is running goes on. For the portable version, stop the server,
close the window and unpack the new zip over the old files.
Setup > New versions of this app has the switch, and "Look now".

If your antivirus program blocks boiii.exe
------------------------------------------
BOIII changes the game while it runs, and some scanners take that for
something bad. They block boiii.exe or remove it, and the server cannot start.
Whether you trust it is your decision. This program downloads it only from
BOIII's own page: https://github.com/Ezz-lol/boiii-free/releases/latest
If you do: Windows Security > Virus & threat protection > Protection history,
choose the entry, then Actions > Allow or Restore. Start the server again
afterwards. The antivirus program can stay on.

If a friend cannot get in
-------------------------
Ask what BOIII says to them, and look for it on the Friends page under "A
friend cannot get in?" (or: bsm join). The usual reasons:
- "No response": the server is not running, or not open to the internet.
- "No response" to somebody who could join before: your internet address has
  changed. Many providers give out a new one every day. The window says so;
  send the new invite ("Copy new invite").
- "Missing DLC map": every map except Shadows of Evil needs an add-on (DLC)
  of the game or a Workshop download. "Copy a message for friends" lists
  what your map needs.
- "Invalid sub-protocol": BOIII is older on one side. It updates itself when
  it starts, so both of you start again.

Playing on the same PC: the server uses UDP port 27017 by default and the
game uses another one, so both can run together. If the game was open first
and has that port, the server takes the next free one. The invite shows it.

Command line
------------
bsm.exe does the same from a terminal:

    bsm status
    bsm maps
    bsm mods
    bsm setup --map zm_zod --port 27017
    bsm setup --map zm_town --mod none --menu on --start-points 5000
    bsm start --wait 180
    bsm public
    bsm watch
    bsm log --follow
    bsm update
    bsm report
    bsm players
    bsm kick 2
    bsm say Restart in five minutes
    bsm rules weapon_set=gungame counter=on
    bsm scripts add mymod.zip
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
Script mods you added:                 script-mods in that folder
Errors of this program, if any:        crash.log in that folder
What the server itself says:           logs\server-*.log in that folder
  (written by server-output.exe, which starts the server; the Log page
  shows it under "Server")
Your own extra server settings:        <server folder>\zone\servermaker_custom.cfg
  (for your own admin tool, put  set rcon_password "..."  in there;
  otherwise the server gets a new random one at every start)
Links for BOIII, only if it cannot read
the name of your Windows account:       C:\ProgramData\BoiiiServerMaker

Portable use: create an empty file named portable.txt next to
BoiiiServerMaker.exe. Everything is then kept in a "data" folder beside the
program and the whole folder can be moved to another drive or PC.

The program folder itself can be moved or copied anywhere at any time.
Nothing in it depends on where it is.

Updating
--------
Run the new BoiiiServerMakerSetup.exe. The program may stay open: setup closes
it and opens the new version. A server that is running keeps running, and your
settings, server folder and scores are kept. If a file cannot be replaced, the
old version stays complete.

Removing it
-----------
Windows Settings > Apps > Boiii Server Maker, or run uninstall.exe. A server
that is running is stopped, and its port on the router is closed.
The server folder and settings are kept; delete
%LOCALAPPDATA%\BoiiiServerMaker yourself if you do not want them.

The icons are Google's Material Icons (Apache License 2.0, see
LICENSE-icons.txt).

Not affiliated with Activision, Treyarch, Valve or the BOIII project.
