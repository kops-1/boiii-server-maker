# Joining from the BOIII Internet list behind carrier NAT

**Current implementation.** With listing enabled, Go public tries [BOIII’s game heartbeat](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/dedicated/command.cpp) even without a router mapping. The app refreshes it once a minute. An independent friend registration supplies an observed UDP address. The app checks up to four distinct ports returned by the master at that address and compares [BOIII’s server ID](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/getinfo.cpp), name and capacity with the running map. A carrier may use a different address per destination or block loopback. Either can leave the listing unverified. No outside playtest has confirmed this path.

**Local prototype only.** The introduction experiment below covers the remaining case where the carrier drops unsolicited queries.

## Live comparison of Friends and Internet

With the same host running and no PCP or tunnel, a diagnostic client on the host PC looked up the server's own friend code through BOIII's live master. The returned friend endpoint matched the registration. Its port differed from the Internet-list candidate at the same public IP.

One attempt completed the lobby exchange through the public friend address and returned the expected server ID, name, map and fresh query challenge. The result did not repeat consistently. In a controlled series of three fresh sockets, each socket completed the local friend exchange, timed out on the public friend route, then queried the Internet-list candidate. None received a matching Internet reply. These were same-PC UDP exchanges. No game client entered a match.

The [Friends browser](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/steam/interfaces/matchmaking_servers.cpp) builds routes from saved friends. The [route lookup](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/friends.cpp) uses the full address including port. The [join handler](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/party.cpp) checks that local route. The host cannot populate it for an unknown player's browser. Even if the two ports coincide, that player still needs an introduction.

### Timing experiment on hunters

An immediate first punch after the real master's introduction returned the expected game query in four of four attempts. A 500 ms delay failed in four of four attempts, with and without a prior STUN check. In a separate control using two sockets on the same PC and their public mappings, packets sent simultaneously arrived in both directions. A 50 ms offset failed in both trials. These observations implicate the relative timing of the first packets on this network. They do not identify the filtering device.

The host helper now schedules its first punch 12 ms after the introduction only for a candidate sharing its observed public IPv4 address. LAN and other public addresses remain immediate. Repeated introductions no longer force extra early packets to every pending peer.

| Diagnostic client's first send after introduction | Original helper | Updated helper |
| --- | --- | --- |
| 0 and 15 ms | Both matched | Both matched |
| 30 and 45 ms | Both timed out | Both matched |
| 60 and 75 ms | Both timed out | Both timed out |

Each cell represents one attempt per delay on fresh sockets. In a second series the 45 ms attempts failed twice, so the first success at that delay was intermittent. Four other attempts succeeded. From each of those four sockets the Internet-list port timed out, then the friend port returned a fresh matching server ID. An authenticated friend exchange did not make the separate Internet port reachable.

These tests exercise UDP hairpinning on one connection. The timing samples are not a player success rate. Verification still requires a stock client on a different network to find the server in Internet and enter a match.

### Losing the lobby reply

After a valid friend introduction and punch, the test client sent one `lobbyJoin` from the same UDP socket. Discarding the first `lobbyGame` reply caused a timeout with the original helper. The updated helper stops punching that endpoint and schedules two more lobby replies at 250 and 750 ms. It cancels retries on the first game query from that endpoint.

The updated helper ran on the live server with PCP disabled. Three fresh sockets on the host PC used the real master and the public friend address. Discarding zero, one and two replies yielded a usable reply after approximately 50, 320 and 810 ms respectively. Each subsequent query matched the challenge, server ID, name and map. This test covers loss of the host's reply after a successful introduction. It leaves loss of the client's initial request and cross-network gameplay unverified.

### Can a match lobby trigger the introduction?

The live server reported BOIII 3.1.0, protocol 8, `dedicated=1` and `lobby=game`. In this version [receive_lobby_game](https://github.com/Ezz-lol/boiii-free/blob/v3.1.0/src/client/component/nat.cpp) can call `begin_join` with a token from a lobby reply. It first needs an active matching lobby request. The [Internet connect path](https://github.com/Ezz-lol/boiii-free/blob/v3.1.0/src/client/component/party.cpp) returns on a failed server query before requesting that lobby.

Two fresh diagnostic sockets on the host PC each fetched the live Internet list and queried the candidate before doing any friend lookup. Neither received a game reply or introduction. On each same socket an explicit lookup of the host's own friend code and a join request then produced a valid punch, lobby response and matching game query. Rechecking both ports after the introduction succeeded only on the friend endpoint. A reachable lobby can hand off to Friends, but the Internet browser has no initial route to that lobby on this connection.

## Why the public list needs a change

In [BOIII 3.1.0’s Internet browser](https://github.com/Ezz-lol/boiii-free/blob/v3.1.0/src/client/steam/interfaces/matchmaking_servers.cpp), `RequestInternetServerList` requests server addresses and calls `ping_server` for each one. [The query code](https://github.com/Ezz-lol/boiii-free/blob/v3.1.0/src/client/component/party.cpp) sends `getInfo` to that address. A carrier can allow replies from the master while dropping a new player's query. Server Maker never receives the query or learns whom to contact.

The [BOIII lobby code](https://github.com/Ezz-lol/boiii-free/blob/v3.1.0/src/client/component/nat.cpp) already has a different flow. In an active join, `receive_punch` checks the session token and replies to the packet sender. If the host gets port A when talking to the master and port B when talking to the player, the player can answer port B directly. This works only if the initial exchange can get through.

## What Server Maker can do on its own

Consider a carrier that accepts inbound UDP only from an address and port the host has already contacted. A heartbeat lets the master reply. When a stranger opens the Internet list, the carrier drops their first query. From Server Maker's perspective, that looks exactly like nobody browsing. Retrying the heartbeat or discovering the external port cannot tell the app which player to contact.

A public IPv6 address on the phone still leaves an IPv4 requirement. BOIII's [Internet list parser](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/server_list.cpp) reads four address bytes and two port bytes per endpoint. Its [UDP sender](https://github.com/Ezz-lol/boiii-free/blob/main/src/client/component/network.cpp) uses IPv4. A local IPv6 listener alone cannot receive the browser's IPv4 query.

For a host-only release, test with a fresh player who has no saved friend route. Count success only when the player sees the server in Internet and joins a running match from a different network. A master reply, a local query and a friend connection each test different paths.

## Proposed changes for BOIII outside the host-only scope

1. **Host.** Add an explicit public registration for hosts with listing enabled. Include the current map, server name, capacity, player count, password requirement and compatible protocol. Keep private friend codes out of public records. Refresh while running and withdraw on Stop, unlisting or expiry.
2. **Master.** Return a public session ID and live metadata alongside ordinary servers. Require a fresh host registration. Give browsers enough information to render this entry even when a direct ping times out. Show ping as unknown.
3. **Browser.** On Join, request an introduction for that session from the game socket. The master should verify the requester's return address, limit requests and issue a short-lived join token to the two endpoints. Only a selected server should contact a player. Browsing alone must never trigger introductions.
4. **Host and player.** Send directly from the sockets used for the game exchange. Accept the observed sender after matching the active introduction. Follow the normal lobby, password and map checks. Expire pending requests on timeout. Neither the list nor the master carries gameplay packets.
5. **Compatibility.** Keep ordinary IP listings working for existing clients. Require a browser that understands public sessions for the new rows. Never turn a private registration into a public one implicitly.

## Reproduce the experiment

```powershell
cargo test --locked -p bsm-core direct::tests::public_selection_with_an_introduction_and_a_reachable_player
```

The [test](../../crates/bsm-core/src/direct.rs) uses loopback UDP sockets to model different master-facing and player-facing ports. It discards the first unsolicited query, supplies a session selection in place of a public browser, and introduces the player. After dropping the simulated master socket, it exercises the host's lobby handling and a two-way server query. No live service, router change, PCP or external relay is involved.

The test supplies the selected session's token directly. It does not implement a production directory, per-join credential exchange or UI. It cannot establish real game compatibility. Repeat the [outside join checks](../TESTING.md#one-click-public-listing-on-mobile-data) with a released client before claiming support.

## Limit of direct connections

If both sides require an outbound packet to the exact peer address and port, and neither side knows the mapping the other will receive for that destination, the first packets can both be dropped. [RFC 4787, section 5](https://www.rfc-editor.org/rfc/rfc4787.html#section-5) describes cases that require a relay. No host-only change can guarantee a join for every network pair under the direct-only requirement.
