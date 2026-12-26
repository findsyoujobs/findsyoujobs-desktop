#![cfg(unix)]

#[path = "../chrome/mod.rs"]
mod chrome;
mod fields;
mod frames;
mod loads;
mod print;
mod rig;
#[path = "../site/mod.rs"]
mod site;
mod verbs;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../waits/mod.rs"]
mod waits;
mod waits_for;
