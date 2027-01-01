#![cfg(unix)]

mod chrome;
#[path = "../common/chrome_clock.rs"]
mod chrome_clock;
#[path = "../../../cdp/tests/chrome_log/mod.rs"]
mod chrome_log;
#[path = "../common/closing.rs"]
mod closing;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../common/mod.rs"]
mod common;
mod fields;
mod hangs;
mod held_back;
mod identity;
mod pictures;
#[path = "../common/processes.rs"]
mod processes;
#[path = "../../../cdp/tests/program/mod.rs"]
mod program;
mod rig;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../../../sources/tests/sources/server.rs"]
mod server;
#[path = "../../../cdp/tests/site/mod.rs"]
mod site;
mod status;
mod stuck_tab;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../../../cdp/tests/waits/mod.rs"]
mod waits;
