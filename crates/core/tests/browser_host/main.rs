#![cfg(unix)]

mod chrome;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../common/mod.rs"]
mod common;
#[path = "../../../cdp/tests/crash_handler/mod.rs"]
mod crash_handler;
mod fields;
mod hangs;
mod held_back;
mod identity;
mod pictures;
#[path = "../../../cdp/tests/program/mod.rs"]
mod program;
mod rig;
#[path = "../../../cdp/tests/site/mod.rs"]
mod site;
mod status;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../../../cdp/tests/waits/mod.rs"]
mod waits;
