# Community gateway guide for maintainers and agents

**Current outcome** — No verified hosted endpoint. This preview cannot yet promise one-click public play on strict CGNAT. The accountless client and server worked together on loopback. No BOIII process ran for these checks. The [raw test log](gateway-evidence.txt) includes the code hashes, dependency tree, test names and empty directory count.

## What an alternative must do

BOIII sends a [game heartbeat](https://github.com/Ezz-lol/boiii-free/blob/v3.1.0/src/client/component/dedicated/command.cpp#L17-L24). BSM needs a gateway that can originate that UDP message from the same public IPv4 and port where independent players send queries and receive replies. Forwarding incoming packets alone does not demonstrate this. A relay that requires a second special client cannot carry an ordinary BOIII Internet-list join on its own. See [prior friend and list experiments](public-join.md).

## Source review

The following choices were evaluated from upstream documentation. Only Quinn was verified as a linked dependency of this Windows build. Check the exact version's license and distribution terms before adding another dependency.

| Repository | License | Decision |
| --- | --- | --- |
| [Quinn](https://github.com/quinn-rs/quinn) | MIT or Apache-2.0 | Already embedded through bsm-gateway. Rust, Windows, encrypted datagrams and independent streams. Keep it for the mobile-to-gateway connection. |
| [Iroh](https://github.com/n0-computer/iroh) | MIT or Apache-2.0 | Public relays connect Iroh endpoints. An unmodified BOIII player still needs a public bridge that understands raw game UDP. |
| [Playit agent](https://github.com/playit-cloud/playit-agent) | BSD-2-Clause | Has a Windows agent and an agent secret. No verified accountless provisioning plus outbound BOIII heartbeat from the assigned port. |
| [BoringTun](https://github.com/cloudflare/boringtun) | BSD-3-Clause | Rust WireGuard implementation. A provider still has to supply a peer, routing and a public game port. |
| [OneTun](https://github.com/aramperes/onetun) | MIT | User-space WireGuard forwarding with experimental UDP support. Requires a configured peer. |
| [rathole](https://github.com/rathole-org/rathole) | Apache-2.0 | Rust reverse proxy. Its quick start requires an Internet-facing server. |
| [GameRelay](https://github.com/NexRelay/GameRelay) | MIT | Self-hosted Go relay with a Windows client. No hosted capacity supplied by the source repository. |

### Hosted service checks

| Service | Documented behavior | Missing evidence |
| --- | --- | --- |
| [OpenPort](https://openport.pw/) | Reverse TCP/UDP forwarding to localhost | An API for outbound master heartbeats from the public port and permission to embed the client |
| [Pinggy](https://pinggy.io/docs/udp_tunnels/) | Incoming UDP through its CLI | Accountless embedded operation with same-port outbound heartbeats |
| [VPNBook](https://www.vpnbook.com/freevpn/wireguard-vpn) | Free temporary WireGuard configurations without signup | A stable, publicly forwarded inbound UDP port with matching egress |
| [Portmap](https://portmap.io/) and [PortPlay](https://portplay.net/) | Registration or sign-in in the documented setup | A supported accountless path |

These are documentation findings. No third-party agent was installed, no credentials were obtained and no external relay was tested. If a provider documents the missing features, first verify operator permission, usage limits and whether the free tier permits game hosting.

## Reproduce local evidence without the game

From the repository root on Windows with the locked Rust dependencies available, run

```powershell
./docs/research/verify-gateway.ps1
cargo clippy --workspace --all-targets --locked --quiet -- -D warnings
cargo test --workspace --locked --quiet --no-fail-fast
```

The focused script uses frozen Cargo dependencies. A clean development checkout may need `cargo fetch --locked` first. The broader gateway filter also runs a simulated PCP regression. Community routing uses no PCP mapping. The full workspace run passed 441 tests in this working tree. The local latency sample is only a loopback measurement.

The transport tests cover a public descriptor with no secret, an exclusive game socket, busy-port fallback, rejected private credentials, a fake master, two simulated player sockets, different reply sizes, reply limits, unlisted operation and socket release. The planning tests check the separate approval identity and absence of a firewall request. These are separate tests. No real game, external listing or 4G/5G route is covered.

## Adding a community operator

1. Use only an operator-authorized public IPv4 host with UDP ingress and matching game-port egress. A nearby host is a candidate until measured. Each instance offers one simultaneous host slot. Anyone with the public descriptor can claim an idle slot. Review capacity, abuse handling, privacy, rate limits and operator contact before distribution.
2. Build the companion with `cargo build --release --locked -p bsm-gateway`. On the operator machine in a new private directory, run `bsm-gateway init-community 203.0.113.10:41000 27017` with the real address substituted. The example IP is reserved for documentation. Start `bsm-gateway serve` only on the authorized machine. Never distribute `gateway-server.json` or a private `gateway.json`.
3. Independently verify the operator's certificate and public address. The only publishable descriptor is `community-node.json` with endpoint, game_port and certificate. Put its object inside the array in [community-gateways.json](../../crates/bsm-core/src/community-gateways.json) in a test build. The parser allows up to eight nodes. Rebuild the app. No secrets, unreviewed URLs or configuration files are required on a player's PC.
4. Inspect [selection](../../crates/bsm-core/src/gateway.rs), [desktop planning](../../crates/bsm-core/src/public.rs), [the Host action](../../crates/bsm-app/src/main_window/actions.rs) and [the transport](../../crates/bsm-gateway/src/lib.rs). Private configuration, manual forwarding, another tunnel, opting out and unlisted mode suppress automatic selection. An empty directory preserves direct hosting. Remove a retired descriptor and rebuild to revoke it in future builds. Stop its service to end access for old builds.
5. With a clean test profile use **Friends → Test gateway ping**. This only probes the service. Record three-sample medians, region, network type and failures. Collect more than one run. Never treat a local or gateway RTT as player ping.

## Release evidence still required

Keep game launch and live publication deferred until explicitly requested. Then test **Go public** on a confirmed carrier NAT connection with no pairing file or PCP. Use a separate network with an unmodified BOIII client. Record the gateway's outbound heartbeat address, the returned Internet-list endpoint and a fresh query response. Join from the list, verify the map and player slot, play a round, record median and high-percentile in-game ping, reconnect after a mobile handover and verify **Make private** prevents new joins. Redact addresses, player identifiers and credentials in published evidence. Keep separate results for each carrier and region.
