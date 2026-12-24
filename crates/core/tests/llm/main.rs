//! The 2 HTTP formats against a real server on this computer (`crates/fake-llm`). No test waits on
//! real time: every wait is on an event, bounded so that a broken client fails its test and does not
//! hang it.

mod broken;
mod cancel;
mod errors;
mod replies;
mod requests;
mod rig;
