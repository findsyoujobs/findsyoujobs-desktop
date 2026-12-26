//! Sends a resume file through the core's `resume.import` and prints the answer: `cargo run
//! --example resume_import -- resume.txt`

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::Store;
use serde_json::json;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("give the path of 1 resume file")?;
    let bytes = STANDARD.encode(std::fs::read(&path)?);
    let filename = Path::new(&path).file_name().and_then(|name| name.to_str());
    let folder = tempfile::tempdir()?;
    let store = Arc::new(Store::open(folder.path())?);
    let ctx = Ctx::new(folder.path().into(), store, Arc::new(Clock::start(0)))?;
    let core = Dispatcher::start(ACTIONS, || ctx)?;
    let input = json!({ "filename": filename, "bytes": bytes });
    match core.dispatch("resume.import", input).await {
        Ok(resume) => println!("{resume:#}"),
        Err(error) => println!("{:#}", json!({ "error": error })),
    }
    Ok(())
}
