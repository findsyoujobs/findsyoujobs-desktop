use std::error::Error;
use std::path::Path;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline};
use tokio::process::Command;

/// Ends once no Chrome runs on `folder`. On Linux, Chrome's zygote ends a moment after its pipe does.
pub async fn chrome_is_gone(folder: &Path) -> Result<(), Box<dyn Error>> {
    let flag = format!("--user-data-dir={}", folder.display());
    let gone = async {
        loop {
            let listed = Command::new("ps")
                .args(["-axww", "-o", "command="])
                .output()
                .await?;
            if !String::from_utf8(listed.stdout)?.contains(&flag) {
                return Ok(());
            }
        }
    };
    let limit = Deadline::lasting(Duration::from_mins(1));
    Clock::start(0)
        .within(limit, gone)
        .await
        .map_err(|_| format!("a Chrome still runs with {flag}"))?
}
