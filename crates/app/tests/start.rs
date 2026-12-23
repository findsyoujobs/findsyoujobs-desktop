#![cfg(target_os = "linux")]

use std::error::Error;
use std::path::Path;
use std::process::Command;

#[test]
fn with_no_display_the_app_fails_loud_at_its_window() -> Result<(), Box<dyn Error>> {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-display-home");
    let output = Command::new(env!("CARGO_BIN_EXE_findsyoujobs"))
        .env_clear()
        .env("HOME", &home)
        .output()?;
    let stderr = String::from_utf8(output.stderr)?;
    assert!(!output.status.success(), "the app exited 0 with no display");
    assert!(
        stderr.contains("Failed to initialize gtk backend"),
        "the app failed before its window: {stderr}"
    );
    Ok(())
}
