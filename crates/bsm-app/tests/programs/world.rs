//! A PC of its own for each test, in a temporary folder: Steam, the game, the
//! server files with a stand-in for `boiii.exe`, and the data of this program.
//! Nothing of the real PC is used, and every program ends with the test.

use bsm_core::rcon::Rcon;
use bsm_core::server::{Env, RunInfo};
use bsm_core::settings::Settings;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::net::{Ipv4Addr, UdpSocket};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

/// Far longer than anything takes on a busy PC. It only ends a test that
/// would wait for ever.
pub const PATIENCE: Duration = Duration::from_secs(120);
/// Nobody answers there: a port that no program may use.
const NOBODY: &str = "127.0.0.1:9";
pub const MAP: &str = "zm_zod";

#[link(name = "ntdll")]
extern "system" {
    fn NtResumeProcess(process: HANDLE) -> i32;
}

/// Everything that was started for a test, and what that has started. Windows
/// ends all of it with the job, also when the test program itself is ended.
struct Job(HANDLE);

// SAFETY: Windows allows the use of a handle from every thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    fn new() -> Job {
        // SAFETY: plain numbers, for which zero is a value; the size is right.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            assert!(!job.is_null());
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            );
            assert!(set != 0);
            Job(job)
        }
    }

    /// Starts it inside: it does nothing before it belongs to the job.
    fn start(&self, command: &mut Command) -> Child {
        let mut child = command.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW).spawn().unwrap();
        let process = child.as_raw_handle() as HANDLE;
        // SAFETY: both handles are open.
        if unsafe { AssignProcessToJobObject(self.0, process) == 0 || NtResumeProcess(process) != 0 } {
            let _ = child.kill();
            panic!("{}", std::io::Error::last_os_error());
        }
        child
    }

    fn running(&self) -> u32 {
        // SAFETY: as in `new`.
        unsafe {
            let mut now: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            let size = std::mem::size_of_val(&now) as u32;
            let what = JobObjectBasicAccountingInformation;
            let into = std::ptr::from_mut(&mut now).cast();
            QueryInformationJobObject(self.0, what, into, size, std::ptr::null_mut());
            now.ActiveProcesses
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle is open until the last line.
        unsafe { TerminateJobObject(self.0, 1) };
        // Their files can only be removed after that.
        let deadline = Instant::now() + Duration::from_secs(20);
        while self.running() > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        unsafe { CloseHandle(self.0) };
    }
}

/// What a program that has ended said.
pub struct Said {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Said {
    /// Fails with all it said if the exit code is another one.
    #[track_caller]
    pub fn code(self, wanted: i32) -> Said {
        assert_eq!(self.code, wanted, "exit code\n--- output\n{}\n--- errors\n{}", self.out, self.err);
        self
    }

    #[track_caller]
    pub fn says(self, text: &str) -> Said {
        let all = format!("{}\n--- errors\n{}", self.out, self.err);
        assert!(all.contains(text), "\"{text}\" is missing in\n{all}");
        self
    }
}

/// One process. Windows soon gives its number to another one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Process {
    number: u32,
    created: u64,
}

impl Process {
    fn of(run: &RunInfo) -> Process {
        Process { number: run.pid, created: run.created }
    }
}

impl std::fmt::Display for Process {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.number.fmt(f)
    }
}

/// Dropped in this order: the programs end before their folder goes.
pub struct World {
    job: Job,
    folder: tempfile::TempDir,
    env: BTreeMap<&'static str, OsString>,
    pub port: u16,
}

fn write(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Not one that Windows gives to other programs by itself, and none that a
/// real server or game likes.
fn free_port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let first = 30_000 + (std::process::id() % 500) as u16 * 20;
    loop {
        // Room for a server that moves on to the next one.
        let port = first + NEXT.fetch_add(5, Ordering::Relaxed);
        if UdpSocket::bind((Ipv4Addr::LOCALHOST, port)).is_ok() {
            return port;
        }
    }
}

impl World {
    /// Steam is there, and nothing else.
    pub fn empty() -> World {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        for name in ["steam/steamapps/common", "local", "temp", "data", "home"] {
            std::fs::create_dir_all(at(name)).unwrap();
        }
        // Or they would be fetched from the internet.
        for name in ["launcher/main.html", "lobby_scripts/server_lobby_selector/__init__.lua"] {
            write(at("local/boiii/data").join(name), "x");
        }
        let mut env = BTreeMap::new();
        for (name, folder) in [
            ("BSM_DATA_DIR", "data"),
            ("BSM_STEAM_DIR", "steam"),
            ("LOCALAPPDATA", "local"),
            ("APPDATA", "local"),
            ("USERPROFILE", "home"),
            ("TEMP", "temp"),
            ("TMP", "temp"),
        ] {
            env.insert(name, at(folder).into_os_string());
        }
        for (name, value) in [
            ("BSM_UPNP_ADDRESS", NOBODY),
            ("BSM_MASTER_ADDRESS", NOBODY),
            ("BSM_RELEASES_ADDRESS", "http://127.0.0.1:9/latest"),
            ("BSM_PUBLIC_IP", "none"),
            // Or Windows asks the user whether `bsm.exe` may listen.
            ("BSM_LOOPBACK_ONLY", "1"),
        ] {
            env.insert(name, value.into());
        }
        World { job: Job::new(), folder, env, port: free_port() }
    }

    /// With the game, and the server files in Steam.
    pub fn with_steam_files() -> World {
        let world = World::empty();
        let zone = world.game_dir().join("zone");
        for name in ["zm_patch.ff", "zm_common.ff", "zm_levelcommon.ff", "zm_common.fd", "zm_zod.ff"] {
            write(zone.join(name), name);
        }
        let server = world.path("steam/steamapps/common/BO3 Server/UnrankedServer");
        write(server.join("BlackOps3_UnrankedDedicatedServer.exe"), "MZ server");
        write(server.join("zone/core_common.ff"), "core");
        write(server.join("machinecfg/playlists.info"), "playlists");
        std::fs::copy(stand_in(), server.join("boiii.exe")).unwrap();
        world
    }

    /// Set up, and ready to start.
    pub fn ready() -> World {
        let world = World::with_steam_files();
        world.bsm(&["setup", "--no-download", "--port", &world.port.to_string()]).code(0);
        world
    }

    /// The server runs, with a map.
    pub fn running() -> World {
        let world = World::ready();
        world.bsm(&["start", "--wait", "100"]).code(0);
        world
    }

    /// For all programs that are started from now on.
    pub fn set(&mut self, name: &'static str, value: impl Into<OsString>) {
        self.env.insert(name, value.into());
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub fn data(&self) -> PathBuf {
        self.path("data")
    }

    /// Takes away a file that every start needs, there and in Steam.
    /// `false` puts it back.
    pub fn starts_fail(&self, fail: bool) {
        for folder in ["steam/steamapps/common/BO3 Server/UnrankedServer", "data/server/UnrankedServer"] {
            let file = self.path(folder).join("machinecfg/playlists.info");
            if fail {
                std::fs::remove_file(file).unwrap();
            } else {
                std::fs::write(file, "playlists").unwrap();
            }
        }
    }

    pub fn game_dir(&self) -> PathBuf {
        self.path("steam/steamapps/common/Call of Duty Black Ops III")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_bsm"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().to_uppercase().starts_with("BSM_") {
                command.env_remove(name);
            }
        }
        command.args(args).envs(&self.env).current_dir(self.path("home"));
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    }

    /// Runs `bsm` to its end.
    #[track_caller]
    pub fn bsm(&self, args: &[&str]) -> Said {
        Running::new(self.job.start(&mut self.command(args)), args.join(" ")).ends()
    }

    /// Starts `bsm` and lets it run.
    pub fn start_bsm(&self, args: &[&str]) -> Running {
        Running::new(self.job.start(&mut self.command(args)), args.join(" "))
    }

    /// Until `bsm status` says so. On a busy PC a running server can answer
    /// too late for one look, and then counts as starting.
    #[track_caller]
    pub fn wait_for_status(&self, text: &str) {
        wait_for(text, || self.bsm(&["status"]).code(0).out.contains(text).then_some(()));
    }

    /// What the last start noted. None after a stop.
    pub fn run(&self) -> Option<RunInfo> {
        bsm_core::server::load_run(&Env::new(Settings::default(), self.data(), Vec::new()))
    }

    #[track_caller]
    pub fn server(&self) -> Process {
        Process::of(&self.run().expect("a server was started"))
    }

    /// Types something into the console of the server.
    #[track_caller]
    pub fn console(&self, command: &str) {
        let run = self.run().expect("a server was started");
        Rcon::new(run.port, run.console_password).send(command).unwrap();
    }

    /// All that the servers of this test have said.
    pub fn log(&self) -> String {
        let logs = bsm_core::server_log::all(&self.data().join("logs"));
        logs.iter().map(|(_, path)| std::fs::read_to_string(path).unwrap_or_default()).collect()
    }

    /// Waits for a server that is another one than `before`, and has a map.
    #[track_caller]
    pub fn wait_for_another(&self, before: Process) -> Process {
        let new = |run: &RunInfo| Process::of(run) != before && answers(run.port);
        wait_for("another server", || self.run().filter(new).map(|run| Process::of(&run)))
    }
}

/// Whether a server with a map is at this port.
pub fn answers(port: u16) -> bool {
    let info = bsm_core::net::query(Ipv4Addr::LOCALHOST.into(), port, Duration::from_secs(1));
    info.is_some_and(|info| info.get("mapname").is_some_and(|map| map.starts_with("zm_")))
}

pub fn is_there(process: Process) -> bool {
    bsm_core::proc::info(process.number).is_some_and(|found| found.created == process.created)
}

#[track_caller]
pub fn wait_for<T>(what: &str, look: impl Fn() -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < deadline, "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The example `boiii_stand_in`, which `cargo test` builds beside the tests.
fn stand_in() -> PathBuf {
    let programs = Path::new(env!("CARGO_BIN_EXE_bsm")).parent().unwrap();
    let path = programs.join("examples/boiii_stand_in.exe");
    assert!(path.is_file(), "{} is missing: cargo build -p bsm-app --examples", path.display());
    path
}

/// A socket on this PC.
pub fn socket() -> UdpSocket {
    UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap()
}

/// A `bsm` that is still at work.
pub struct Running {
    child: Child,
    what: String,
    out: Arc<Mutex<String>>,
    readers: Vec<std::thread::JoinHandle<()>>,
    err: Arc<Mutex<String>>,
}

impl Running {
    fn new(mut child: Child, what: String) -> Running {
        let (out, err) = (Arc::default(), Arc::default());
        let readers = vec![
            read_along(child.stdout.take().unwrap(), Arc::clone(&out)),
            read_along(child.stderr.take().unwrap(), Arc::clone(&err)),
        ];
        Running { child, what, out, readers, err }
    }

    #[track_caller]
    pub fn wait_until_it_says(&self, text: &str) {
        let deadline = Instant::now() + PATIENCE;
        while !self.out.lock().unwrap().contains(text) {
            let so_far = self.out.lock().unwrap().clone();
            assert!(Instant::now() < deadline, "bsm {} never said \"{text}\":\n{so_far}", self.what);
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn has_ended(&mut self) -> bool {
        self.child.try_wait().unwrap().is_some()
    }

    /// Ends it as a closed terminal does.
    pub fn close(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }

    /// Waits for its end. Also until nobody has its output open any more:
    /// whoever reads that would wait for as long as the server runs.
    #[track_caller]
    pub fn ends(mut self) -> Said {
        let deadline = Instant::now() + PATIENCE;
        while !self.has_ended() || !self.readers.iter().all(|reader| reader.is_finished()) {
            if Instant::now() >= deadline {
                let ended = self.has_ended();
                let _ = self.child.kill();
                let (out, err) = (self.out.lock().unwrap(), self.err.lock().unwrap());
                panic!("bsm {} is not over (process gone: {ended}):\n{out}\n--- errors\n{err}", self.what);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let code = self.child.wait().unwrap().code().unwrap();
        let text = |said: &Mutex<String>| said.lock().unwrap().clone();
        Said { code, out: text(&self.out), err: text(&self.err) }
    }
}

fn read_along(from: impl Read + Send + 'static, into: Arc<Mutex<String>>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            *into.lock().unwrap() += &(line + "\n");
        }
    })
}
