//! Going public, with stand-ins for the router and for BOIII's master server.

use crate::router::{Behaviour, FakeRouter};
use crate::world::{is_there, socket, wait_for, World};
use std::sync::{Arc, Mutex};

/// Reserved for trials of networks, so it is nobody's on the internet, and
/// this program takes it for a public address.
const OUTSIDE: &str = "198.18.7.7";
/// The router's address where the provider shares one between customers.
const SHARED: &str = "100.72.1.9";

fn router(world: &mut World, outside: &str, keeps_ports: bool) -> FakeRouter {
    let how = Behaviour { outside: outside.into(), keeps_ports, ..Default::default() };
    let router = FakeRouter::start(how);
    world.set("BSM_UPNP_ADDRESS", router.search.to_string());
    world.set("BSM_PUBLIC_IP", OUTSIDE);
    router
}

/// BOIII's master server. Returns the messages it has got.
fn master(world: &mut World, answers: bool) -> Arc<Mutex<Vec<String>>> {
    let socket = socket();
    world.set("BSM_MASTER_ADDRESS", socket.local_addr().unwrap().to_string());
    let heard: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = Arc::clone(&heard);
    std::thread::spawn(move || {
        let mut packet = [0u8; 2048];
        loop {
            let Ok((n, from)) = socket.recv_from(&mut packet) else { continue };
            let text = String::from_utf8_lossy(&packet[4..n]).to_string();
            if answers && text.starts_with("privRegister ") {
                let answer = [&[0xFF; 4][..], b"privRegisterAck 192.0.2.1:31000"].concat();
                let _ = socket.send_to(&answer, from);
            }
            log.lock().unwrap().push(text);
        }
    });
    heard
}

/// The server's friend code, whether it works or not.
fn code(world: &World) -> String {
    let order = std::fs::read(world.data().join("direct.json")).unwrap();
    let order = String::from_utf8(order).unwrap();
    let digits = order.split("\"code\":").nth(1).unwrap().trim_start();
    digits.chars().take_while(char::is_ascii_digit).collect()
}

#[test]
fn the_port_is_open_while_the_server_is_public_and_closed_by_a_stop() {
    let mut world = World::ready();
    let router = router(&mut world, OUTSIDE, false);
    let address = format!("{OUTSIDE}:{}", world.port);
    let said = world.bsm(&["public", "--yes"]).code(0).says(&format!("Invite:  connect {address}"));
    assert!(!said.out.contains("firewall rules"), "the firewall is left alone:\n{}", said.out);
    let leads_to = |port: u16| router.mappings.lock().unwrap().get(&port).map(|to| to.1);
    assert_eq!(leads_to(world.port), Some(world.port));
    world.bsm(&["status"]).code(0).says(&format!("Open to the internet at {address}"));
    world.bsm(&["join"]).code(0).says(&address);
    // Only now is BOIII's list told.
    wait_for("the news for the list", || world.log().contains("rcon: heartbeat").then_some(()));

    // Once more, and a start: the same server, and still public.
    let pid = world.server();
    world.bsm(&["start"]).code(1).says("already running");
    world.bsm(&["public"]).code(0).says(&address);
    assert_eq!((world.server(), leads_to(world.port)), (pid, Some(world.port)));
    world.bsm(&["status"]).code(0).says(&format!("Open to the internet at {address}"));

    // The server is gone, but its port is still open.
    world.console("stand_in crash");
    wait_for("the end of the server", || (!is_there(pid)).then_some(()));
    world.bsm(&["resume"]).code(1).says("Stop the server before resuming");
    assert_eq!(leads_to(world.port), Some(world.port));

    world.bsm(&["stop"]).code(0).says("Closed UDP port");
    assert!(router.mappings.lock().unwrap().is_empty() && !is_there(pid));
}

#[test]
fn behind_a_shared_address_friends_get_a_code() {
    let mut world = World::ready();
    let router = router(&mut world, SHARED, false);
    let heard = master(&mut world, true);
    let said = world.bsm(&["public", "--yes"]).code(0);
    let code = code(&world);
    let said = said.says(&format!("Invite:  Friend code {code}"));
    assert!(said.out.contains(SHARED), "it says why:\n{}", said.out);
    assert!(router.mappings.lock().unwrap().is_empty(), "a port that leads nowhere is not left open");
    let signed_in = |text: &String| text.starts_with(&format!("friendPublish 1 {code} "));
    assert!(heard.lock().unwrap().iter().any(signed_in), "{heard:?}");
    world.bsm(&["status"]).code(0).says(&format!("Friend code: {code}"));
    world.bsm(&["join"]).code(0).says(&code);
    world.bsm(&["stop"]).code(0);
    let after = world.bsm(&["status"]).code(0);
    assert!(!after.out.contains(&code), "{}", after.out);
}

#[test]
fn a_code_that_the_master_server_does_not_know_is_not_handed_out() {
    let mut world = World::ready();
    let _router = router(&mut world, SHARED, false);
    let heard = master(&mut world, false);
    world.set("BSM_HURRY", "3"); // it waits fifteen seconds otherwise
    let said = world.bsm(&["public", "--yes"]).code(3).says("did not answer");
    assert!(!heard.lock().unwrap().is_empty(), "it was asked");
    let code = code(&world);
    for said in [said, world.bsm(&["status"]).code(0), world.bsm(&["join"]).code(0)] {
        assert!(!said.out.contains("Invite:") && !said.out.contains(&code), "{}", said.out);
    }
    assert!(is_there(world.server()), "at home the server can be used");
}

/// Two routers: the inner one opens the port, which leads nowhere, and does
/// not close it again.
#[test]
fn a_port_that_cannot_be_closed_is_not_joined_by_a_second_one() {
    let mut world = World::ready();
    let router = router(&mut world, "192.168.0.2", true);
    let _heard = master(&mut world, true);
    let pcp = socket();
    pcp.set_nonblocking(true).unwrap();
    world.set("BSM_PCP_ADDRESS", pcp.local_addr().unwrap().to_string());
    let said = world.bsm(&["public", "--yes"]).code(0);
    let said = said.says(&format!("Invite:  Friend code {}", code(&world)));
    let said = said.says(&format!("UDP port {} could not be closed on the router", world.port));
    assert!(!said.out.contains("via PCP..."), "{}", said.out);
    assert!(pcp.recv_from(&mut [0; 64]).is_err(), "nobody asked with PCP");
    assert_eq!(router.mappings.lock().unwrap().len(), 1);
}

/// The password is only read when the server starts. An invite with it, to a
/// server without one, would let everybody in.
#[test]
fn a_server_without_the_password_is_started_again_before_it_is_public() {
    let mut world = World::running();
    let router = router(&mut world, OUTSIDE, false);
    let config = || {
        let file = world.data().join("server/UnrankedServer/zone/servermaker_zm.cfg");
        std::fs::read_to_string(file).unwrap()
    };
    let (first, wanted) = (world.server(), "\"brains\"");
    assert!(!config().contains(wanted));
    let said = world.bsm(&["public", "--password", "brains", "--yes", "--no-firewall"]).code(0);
    let at = |text: &str| said.out.find(text).unwrap_or_else(|| panic!("no {text}:\n{}", said.out));
    assert!(
        at("Starting: ") < at("Looking for your router") && at("Starting: ") < at("Invite:"),
        "{}",
        said.out
    );
    assert!(said.out.contains("password brains"), "{}", said.out);
    assert_ne!(world.server(), first, "{}", said.out);
    assert!(!is_there(first), "{}", said.out);
    assert!(config().contains(wanted), "{}", config());
    assert_eq!(router.mappings.lock().unwrap().len(), 1);

    // Nothing has changed since then.
    let second = world.server();
    world.bsm(&["public", "--yes", "--no-firewall"]).code(0);
    assert_eq!(world.server(), second);
}

#[test]
fn nothing_happens_without_a_yes_or_without_the_server_files() {
    let mut world = World::ready();
    let router = router(&mut world, OUTSIDE, false);
    world.bsm(&["public"]).code(2).says("Go public? [y/N]").says("Nothing was changed.");
    assert!(world.run().is_none() && router.mappings.lock().unwrap().is_empty());
}
