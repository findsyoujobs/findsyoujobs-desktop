#![cfg(unix)]

mod cast;
#[path = "../chrome/mod.rs"]
mod chrome;
#[path = "../chrome_log/mod.rs"]
mod chrome_log;
mod control;
mod fields;
mod frames;
mod loads;
mod print;
mod rig;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../site/mod.rs"]
mod site;
mod verbs;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../waits/mod.rs"]
mod waits;
mod waits_for;
