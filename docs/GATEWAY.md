# 4G/5G gateway preview

BSM sends BOIII game traffic over an outbound encrypted QUIC connection. The gateway sends the list heartbeat and game replies from one public UDP socket. Players need no gateway software. Other applications keep their normal connection.

**No hosted gateway is bundled.** A trusted operator must provide a reachable IPv4 machine. The operator can see game traffic and player addresses. The software has no account or subscription, but hosting and data use may cost money. Mobile networks must allow outbound QUIC. A real public BOIII join has not yet been verified.

## Community mode

In a build that includes a verified community gateway, leave **Show in BOIII's server list** enabled and press **Go public** on the Host page. No pairing file or extra player software is needed. BSM probes the available routes, tries the lowest median latency first and skips busy ports. The operator can see game traffic and player addresses. The Friends page includes an opt-out when community mode is available.

The current [directory](../crates/bsm-core/src/community-gateways.json) is empty. This build keeps the normal direct hosting path unless a private gateway is enabled. Read the [operator and agent guide](research/community-gateways.md) for deployment criteria, repository comparisons and test results.

## Optional private mode on the gaming PC

1. In **Friends → 4G/5G gateway**, choose **Import gateway** and select the operator's private `gateway.json`. This enables gateway mode. Turn off Playit and manual port forwarding first.
2. Optionally choose **Test gateway ping**. This measures three round trips per paired gateway without opening the public game port or launching BOIII.
3. For a public listing, enable **Show in BOIII's server list** and press **Go public**. Keep BSM open. Use **Make private** or **Stop server** to end access. To return to direct hosting, switch off **Use gateway for Go public** while private.

BSM ranks up to eight paired gateways by median round-trip time and tries the next one if activation fails. A pairing file is a JSON array. An operator can combine entries from several trusted gateways into one array. Prefer a location near both host and players. The displayed time covers only the host-to-gateway leg. Compare actual in-game ping before settling on a region.

## On the public gateway machine

Use a dedicated public IPv4 host with two reachable UDP ports. Outgoing game traffic must preserve the advertised public address and game port. One gateway instance serves one paired host at a time. A release that lists them has `bsm-gateway.zip` with the Windows and Linux programs, a short guide and the licences. It also has `bsm-gateway-linux-x86_64`, the same static Linux program alone for a server without `unzip` (`chmod +x` it). Neither is in the installer, and a server needs no Rust. The checksums are in `SHA256SUMS.txt`. Or build with `cargo build --release --locked -p bsm-gateway`, or `cargo xtask gateway` for the zip. In a private writable directory, replace the example address with the actual public IPv4 address and run

```text
bsm-gateway init 203.0.113.10:41000 27017
bsm-gateway serve
```

The example uses UDP 41000 for QUIC and UDP 27017 for BOIII. Only the gateway machine needs public ports. Keep `gateway-server.json` on that machine. Transfer only `gateway.json` privately to the game host. Both files contain secrets. Never post them or include them in support reports. To revoke access, stop the service, initialize a fresh directory and distribute the replacement pairing file.

## Verification before release

The local test suite uses a simulated master, game server and two players. For a live test, use a mobile host behind CGNAT, a paired public gateway and a second BOIII client on an independent network. Look for the gateway address in the Internet list and join from that list. Verify a loaded map, active player slot and two-way gameplay. Record in-game ping and disconnects. Repeat after a mobile reconnect and confirm that making the server private stops new joins. A listing alone cannot prove gameplay works.
