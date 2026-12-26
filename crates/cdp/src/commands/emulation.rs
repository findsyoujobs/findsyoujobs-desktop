use serde::Serialize;

use crate::client::Command;
use crate::commands::browser::Done;

/// Makes a background tab act as the one in front, so its timers and its drawing keep their pace.
#[derive(Serialize)]
pub struct SetFocusEmulationEnabled {
    pub enabled: bool,
}

impl Command for SetFocusEmulationEnabled {
    const METHOD: &'static str = "Emulation.setFocusEmulationEnabled";
    type Reply = Done;
}
