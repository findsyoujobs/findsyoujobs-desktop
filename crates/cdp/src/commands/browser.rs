use serde::{Deserialize, Serialize};

use crate::client::Command;

/// Asks Chrome for its version and its user agent.
#[derive(Serialize)]
pub struct GetVersion {}

/// What Chrome says it is.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// `Chrome/` and the full version.
    pub product: String,
    pub user_agent: String,
}

impl Command for GetVersion {
    const METHOD: &'static str = "Browser.getVersion";
    type Reply = Version;
}

/// Asks Chrome to exit. Chrome answers first, and the pipe closes later.
#[derive(Serialize)]
pub struct Close {}

/// The answer of a method that returns nothing the app reads.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Done {}

impl Command for Close {
    const METHOD: &'static str = "Browser.close";
    type Reply = Done;
}
