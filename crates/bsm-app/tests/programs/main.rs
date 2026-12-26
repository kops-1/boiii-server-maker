//! Tries the real `bsm.exe` with real processes: a stand-in for BOIII (see
//! `examples/boiii_stand_in.rs`), for the router, for BOIII's master server and
//! for GitHub. What this covers and what it cannot is in docs/TESTING.md.

mod commands;
mod public;
#[allow(dead_code)]
#[path = "../../../bsm-core/src/router/fake.rs"]
mod router;
mod server;
mod world;
