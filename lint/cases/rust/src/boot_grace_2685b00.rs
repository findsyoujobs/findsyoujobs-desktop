use std::thread;
use std::time::{Duration, Instant};

const STARTUP_GRACE: Duration = Duration::from_secs(60);

fn health_ok(_port: u16) -> bool {
    false
}

pub fn wait_until_healthy(port: u16) -> bool {
    let deadline = Instant::now() + STARTUP_GRACE;
    while Instant::now() < deadline {
        if health_ok(port) {
            return true;
        }
        thread::sleep(Duration::from_millis(500));
    }
    false
}
