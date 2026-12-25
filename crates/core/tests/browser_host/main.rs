#![cfg(unix)]

mod chrome;
#[path = "../../../cdp/tests/crash_handler/mod.rs"]
mod crash_handler;
mod fields;
mod form;
mod hangs;
mod rig;
#[path = "../../../cdp/tests/site/mod.rs"]
mod site;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../../../cdp/tests/waits/mod.rs"]
mod waits;
