BSM gateway (preview)
=====================

A small relay for Boiii Server Maker. It lets a host on a 4G/5G or other
carrier-NAT connection appear in BOIII's Internet server list, so players
need no extra software. Only the machine that runs this program needs a
public address. The game host and the players do not.

This is for whoever offers a gateway. Players and hosts do not need it.

What you need
-------------
- A machine with its own public IPv4 address that you are allowed to use for
  this. A small VPS is enough. Home connections behind carrier NAT do not
  qualify.
- Two UDP ports reachable from the internet, in and out. In the examples
  these are 41000 (the encrypted link to the game host) and 27017 (the BOIII
  game port that players and BOIII's master server see).
- The machine's firewall and the provider's firewall must both allow them.

What is in this folder
----------------------
  windows-x64\bsm-gateway.exe    for Windows 10/11 or Server, 64-bit
  linux-x86_64/bsm-gateway       for 64-bit Linux, one static file with no
                                 libraries to install. Run: chmod +x bsm-gateway

Set it up
---------
Use a new, private folder. Replace the example address with the real public
IPv4 address of the machine.

For a gateway that any Boiii Server Maker can use (a "community" gateway):
    bsm-gateway init-community 203.0.113.10:41000 27017
    bsm-gateway serve

For a private gateway for one host:
    bsm-gateway init 203.0.113.10:41000 27017
    bsm-gateway serve

"serve" keeps running; start it from a service manager if it must survive a
restart. One gateway serves one game host at a time.

Files that init writes
----------------------
  gateway-server.json   SECRET. Stays on this machine. It holds the key.
  gateway.json          SECRET (private gateways only). Send it, privately, to
                        the one host it is for: Friends > Import gateway.
  community-node.json   Public (community gateways only). No key, no token.
                        It is what goes into a Boiii Server Maker build.

Never post the SECRET files or include them in a support report. To revoke
access, stop the program, run init again in a fresh folder, and hand out the
new file.

What the operator can see
-------------------------
All game traffic of the host that uses the gateway, and the addresses of the
players. Say so to anyone who uses yours. It does not read or change the game
beyond blocking the remote-console command. It contacts BOIII's master server
(master.ezz.lol and m.ezz.lol, UDP port 20810) once a minute for a host that
chose to be listed.

Check that it works
-------------------
From a game host: Friends > 4G/5G gateway > Test gateway ping. That only tests
the link. A real test is a join from the Internet list by a second player on
another network, with a loaded map and both directions of play.

More
----
https://github.com/kops-1/boiii-server-maker/blob/main/docs/GATEWAY.md

Licences: LICENSE.txt, THIRD-PARTY-LICENSES.txt and
LICENSES-rust-library.html are in this folder.
