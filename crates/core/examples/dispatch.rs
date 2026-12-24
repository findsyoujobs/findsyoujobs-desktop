//! Runs actions in the real core, on a data folder, and prints what each one returns.
//!
//! `cargo run -p findsyoujobs-core --example dispatch -- <data folder> <action> <input> [<action> <input>...]`

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::Store;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (folder, calls) = arguments.split_first().ok_or("name a data folder")?;
    let folder = Path::new(folder);
    let ctx = Ctx::new(
        folder.to_owned(),
        Arc::new(Store::open(folder)?),
        Arc::new(Clock::start(0)),
    )?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
    for call in calls.chunks(2) {
        let [action, input] = call else {
            return Err("give each action its input, such as {}".into());
        };
        let output = dispatcher
            .dispatch(action, serde_json::from_str(input)?)
            .await?;
        println!("{action}: {output:#}");
    }
    Ok(())
}
