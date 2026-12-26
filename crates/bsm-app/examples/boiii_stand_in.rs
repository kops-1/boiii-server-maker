//! A stand-in for `boiii.exe`, for the tests in `tests/programs`: a server
//! without a game. It takes the same arguments, writes to its console what
//! BOIII writes there, and answers the same questions (`status.cpp`,
//! `rcon.cpp`, `network.cpp` and `exception.cpp` of BOIII). It talks to nobody
//! by itself.
//!
//! `BSM_STAND_IN` says what goes wrong, as words with commas between them:
//!
//! * `refuse`: ends at once, as without BOIII's data files
//! * `no_map`: answers, and never loads a map
//! * `script_error`: a script ends the map while it loads
//! * `crash`: crashes a second after the map is there
//! * `brief`: crashes as soon as it has answered for the first time
//! * `slow`: says nothing for the first seconds
//! * `deaf`: the in-game script takes no commands
//!
//! The remote console takes the same as `stand_in crash`, `stand_in freeze`,
//! `stand_in script_error`, `stand_in quit`, and `stand_in join ID NAME`.

use std::fs::File;
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const HEADER: &[u8] = &[0xFF; 4];
const LOADING: Duration = Duration::from_millis(300);
const UNTIL_THE_CRASH: Duration = Duration::from_secs(1);
/// Longer than somebody who takes the silence for the end would wait, at the
/// speed of the tests.
const SLOW: Duration = Duration::from_secs(5);
/// BOIII ignores commands that come faster.
const BETWEEN_COMMANDS: Duration = Duration::from_secs(1);
const ACCESS_VIOLATION: u32 = 0xC000_0005;

/// To the console, whatever output it was started with, as BOIII does.
fn say(line: &str) {
    match File::options().write(true).open("CONOUT$") {
        Ok(mut console) => drop(console.write_all(format!("{line}\r\n").as_bytes())),
        Err(_) => println!("(no console) {line}"),
    }
}

/// The value of `+set name "value"`, or what follows `+name`.
fn argument(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|a| a == name)?;
    args.get(at + 1).cloned()
}

fn port_argument() -> u16 {
    let args: Vec<String> = std::env::args().collect();
    let port = args.windows(3).find(|w| w[0] == "+set" && w[1] == "net_port").map(|w| w[2].parse());
    port.and_then(Result::ok).unwrap_or(27017)
}

/// The next one if it is taken. Only on this PC: Windows asks the user about
/// each new program that listens on a network.
fn bind(wanted: u16) -> (UdpSocket, u16) {
    let bound = (wanted..=u16::MAX)
        .find_map(|port| UdpSocket::bind((Ipv4Addr::LOCALHOST, port)).ok().map(|socket| (socket, port)));
    let (socket, port) = bound.expect("a free port");
    say(&format!("[NET] Socket bound on port {port}"));
    if port != wanted {
        say(&format!("[WARNING] Port {wanted} is already in use, so the server uses {port}"));
    }
    socket.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
    (socket, port)
}

/// The settings in the config, by their names.
struct Config(Vec<(String, String)>);

impl Config {
    fn read() -> Config {
        let name = argument("+exec").expect("a config");
        let text = std::fs::read_to_string(PathBuf::from("zone").join(name)).expect("the config is there");
        let set = |line: &str| {
            let (name, value) = line.strip_prefix("set ")?.split_once(' ')?;
            Some((name.to_lowercase(), value.trim().trim_matches('"').to_string()))
        };
        Config(text.lines().filter_map(set).collect())
    }

    fn get(&self, name: &str) -> &str {
        self.0.iter().rev().find(|(n, _)| n == name).map_or("", |(_, value)| value)
    }

    fn set(&mut self, name: &str, value: &str) {
        self.0.push((name.to_lowercase(), value.trim_matches('"').to_string()));
    }

    /// `gametype zclassic map zm_zod`
    fn first_map(&self) -> String {
        let mut words = self.get("sv_maprotation").split(' ').skip_while(|word| *word != "map");
        words.nth(1).unwrap_or("zm_zod").to_string()
    }
}

struct Server {
    socket: UdpSocket,
    config: Config,
    map: String,
    /// None: no map is there.
    up_since: Option<Instant>,
    /// (number, id, name)
    players: Vec<(u8, String, String)>,
    frozen: bool,
    last_command: Option<Instant>,
}

impl Server {
    fn send(&self, to: SocketAddr, text: &str) {
        let _ = self.socket.send_to(&[HEADER, text.as_bytes()].concat(), to);
    }

    fn info(&self) -> String {
        let up = self.up_since.is_some();
        let map = if up { &self.map } else { "core_frontend" };
        format!(
            "\\hostname\\{}\\mapname\\{map}\\sv_running\\{}\\clients\\{}\\bots\\0\\sv_maxclients\\{}\\protocol\\8\
             \\gametype\\zclassic\\dedicated\\1\\xuid\\{:x}",
            self.config.get("live_steam_server_name"),
            u8::from(up),
            self.players.len(),
            self.config.get("com_maxclients"),
            std::process::id(),
        )
    }

    fn player_list(&self) -> String {
        let mut text = format!(
            "map: {}\nnum score ping xuid             name             address                  qport\n\
             --- ----- ---- ---------------- ---------------- ------------------------ ------\n",
            self.map
        );
        for (number, id, name) in &self.players {
            text += &format!("{number:>3}   500   45 {id:>16} {name:<16} {:<24} 12345\n", "192.0.2.1:3074");
        }
        text
    }

    fn take(&mut self, from: SocketAddr, packet: &[u8]) {
        let Some(text) = packet.strip_prefix(HEADER) else { return };
        let text = String::from_utf8_lossy(text).trim_end_matches('\0').to_string();
        let (command, rest) = text.split_once(' ').unwrap_or((&text, ""));
        match command.to_lowercase().as_str() {
            "getinfo" => self.send(from, &format!("infoResponse\n\\challenge\\{rest}{}", self.info())),
            "getstatus" => {
                let players = self.players.iter().map(|(_, _, name)| format!("500 45 \"{name}\"\n"));
                let players: String = players.collect();
                self.send(from, &format!("statusResponse\n\\challenge\\{rest}{}\n{players}", self.info()));
            }
            "rcon" => {
                let password = format!("\"{}\" ", self.config.get("rcon_password"));
                // Silence for a wrong password, and for who is too fast.
                let Some(command) = rest.strip_prefix(&password) else { return };
                if self.last_command.is_some_and(|last| last.elapsed() < BETWEEN_COMMANDS) {
                    return;
                }
                self.last_command = Some(Instant::now());
                say(&format!("rcon: {command}"));
                let (command, rest) = command.split_once(' ').unwrap_or((command, ""));
                let answer = if command == "status" { self.player_list() } else { String::new() };
                self.send(from, &format!("print\n{answer}"));
                self.run(command, rest);
            }
            _ => {}
        }
    }

    fn run(&mut self, command: &str, rest: &str) {
        let (first, more) = rest.split_once(' ').unwrap_or((rest, ""));
        match (command, first) {
            ("set", name) => self.config.set(name, more),
            ("clientkick", number) => self.players.retain(|player| player.0.to_string() != number),
            ("stand_in", "join") => {
                let (id, name) = more.split_once(' ').unwrap_or((more, "Player"));
                let number = self.players.iter().map(|player| player.0 + 1).max().unwrap_or(0);
                self.players.push((number, id.into(), name.into()));
            }
            ("stand_in", "crash") => crash(),
            ("stand_in", "freeze") => self.frozen = true,
            ("stand_in", "script_error") => self.script_error(),
            ("stand_in", "quit") => std::process::exit(0),
            _ => {}
        }
    }

    /// The server stays, and has no map any more.
    fn script_error(&mut self) {
        self.up_since = None;
        for line in [
            "^1****GSC LINK ERROR****",
            "File: scripts/zm/_zm.gsc",
            "Line: 7",
            "Error: Unresolved external",
            "************************",
        ] {
            say(line);
        }
    }
}

/// As BOIII writes it when the whole process ends.
fn crash() -> ! {
    for line in [
        "========== CRASH DETECTED ==========",
        "  Exception:  EXCEPTION_ACCESS_VIOLATION (0xC0000005)",
        "  Module:     BlackOps3.exe + 0x12AB",
        "  Address:    0x00000001400012AB",
        "  Thread:     4242 (Main)",
    ] {
        say(line);
    }
    std::process::exit(ACCESS_VIOLATION as i32)
}

/// What the script `servermaker_menu.gsc` does with the files of `live.rs`.
struct Script {
    folder: PathBuf,
    deaf: bool,
    done: u32,
    wrote: Option<Instant>,
}

impl Script {
    fn look(&mut self, server: &Server) {
        if self.wrote.is_some_and(|wrote| wrote.elapsed() < Duration::from_millis(500)) {
            return;
        }
        self.wrote = Some(Instant::now());
        let _ = std::fs::create_dir_all(&self.folder);
        let status = format!("BSMSTATUS;1\nmap;{}\nround;1\nplayers;{}\n", server.map, server.players.len());
        let _ = std::fs::write(self.folder.join("status.txt"), status);
        let commands = std::fs::read_to_string(self.folder.join("commands.txt")).unwrap_or_default();
        for line in commands.lines().filter(|_| !self.deaf) {
            let number = line.split(';').next().and_then(|number| number.parse().ok());
            if let Some(number) = number.filter(|number| *number > self.done) {
                self.done = number;
                say(&format!("in-game script: {line}"));
                let _ = std::fs::write(self.folder.join("ack.txt"), format!("{number};ok"));
            }
        }
    }
}

fn main() {
    let faults = std::env::var("BSM_STAND_IN").unwrap_or_default();
    let has = |fault: &str| faults.split(',').any(|word| word == fault);
    if !std::env::args().any(|a| a == "-dedicated") {
        // The game: it only has its port.
        let (_socket, _) = bind(port_argument());
        loop {
            std::thread::sleep(Duration::from_secs(60));
        }
    }
    let data = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA")).join("boiii/data");
    if has("refuse") || !data.join("launcher/main.html").is_file() {
        say("Missing required data");
        std::process::exit(1);
    }
    let config = Config::read();
    if has("slow") {
        std::thread::sleep(SLOW);
    }
    let (socket, _) = bind(port_argument());
    let began = Instant::now();
    let folder = PathBuf::from("boiii/scriptdata/servermaker");
    let mut script = Script { folder, deaf: has("deaf"), done: 0, wrote: None };
    let map = config.first_map();
    let mut server = Server {
        socket,
        config,
        map,
        up_since: None,
        players: Vec::new(),
        frozen: false,
        last_command: None,
    };
    let mut loading = true;
    let mut packet = [0u8; 4096];
    loop {
        if server.frozen {
            std::thread::sleep(Duration::from_secs(60));
            continue;
        }
        if loading && began.elapsed() >= LOADING {
            loading = false;
            if has("script_error") {
                server.script_error();
            } else if !has("no_map") {
                say(&format!("Loading {} done", server.map));
                server.up_since = Some(Instant::now());
            }
        }
        if has("crash") && server.up_since.is_some_and(|since| since.elapsed() >= UNTIL_THE_CRASH) {
            crash();
        }
        if server.up_since.is_some() && server.config.get("bsm_live") == "1" {
            script.look(&server);
        }
        // An error is only news of an asker that is gone, or that nobody asks.
        if let Ok((n, from)) = server.socket.recv_from(&mut packet) {
            server.take(from, &packet[..n]);
            if has("brief") {
                crash();
            }
        }
    }
}
