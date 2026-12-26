//! Dedicated gateway for one paired BSM host. Run on a public IPv4 machine.
use bsm_gateway::{runtime, serve, Gateway};
use std::{
    fs,
    io::{self, Write},
    net::SocketAddrV4,
};

fn private_file(path: &str, data: &impl serde::Serialize) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(&serde_json::to_vec(data)?)
}

fn main() {
    if let Err(e) = run() {
        // The message itself, not Rust's debug form of the error.
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [cmd, address, game] if cmd == "init" || cmd == "init-community" => {
            let addr: SocketAddrV4 = address.parse().map_err(io::Error::other)?;
            let port = game.parse().map_err(io::Error::other)?;
            if port < 1024 || addr.port() == port || addr.port() < 1024 {
                return Err(io::Error::other("Choose two different UDP ports above 1023"));
            }
            if cmd == "init-community" {
                let (gateway, node) = Gateway::community(addr, port)?;
                private_file("gateway-server.json", &gateway)?;
                private_file("community-node.json", &node)?;
                println!("Public mode. Anyone with community-node.json can claim this port. Keep gateway-server.json private.");
                return Ok(());
            }
            let gateway = Gateway::generate(addr, port)?;
            private_file("gateway-server.json", &gateway)?;
            private_file("gateway.json", &[gateway.route])?;
            println!("Transfer only gateway.json privately to the BSM host. Keep gateway-server.json here.");
            Ok(())
        }
        [cmd] if cmd == "serve" => {
            let gateway = serde_json::from_slice(&fs::read("gateway-server.json")?)?;
            runtime()?.block_on(serve(gateway))
        }
        _ => Err(io::Error::other(
            "Usage: bsm-gateway init|init-community PUBLIC_IPV4:QUIC_PORT GAME_PORT | serve",
        )),
    }
}
