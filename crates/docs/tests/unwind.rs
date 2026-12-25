//! The crate refuses a build with panic set to abort, except under Kani, which always sets it.

use std::error::Error;
use std::process::Command;

const REFUSAL: &str = "error: the importer contains a parser's panic, so the app has to unwind";

fn refuses(flags: &[&str]) -> Result<bool, Box<dyn Error>> {
    let output = Command::new("rustc")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["--edition=2024", "--crate-type=lib", "--emit=metadata"])
        .args(["--out-dir", env!("CARGO_TARGET_TMPDIR"), "src/lib.rs"])
        .args(flags)
        .output()?;
    let errors = String::from_utf8(output.stderr)?;
    assert!(
        errors.contains("quick_xml"),
        "rustc read the crate's modules: {errors}"
    );
    Ok(errors.lines().any(|line| line == REFUSAL))
}

#[test]
fn only_an_app_build_with_panic_set_to_abort_is_refused() -> Result<(), Box<dyn Error>> {
    assert!(refuses(&["-Cpanic=abort"])?);
    assert!(!refuses(&["-Cpanic=unwind"])?);
    assert!(!refuses(&["-Cpanic=abort", "--cfg=kani"])?);
    Ok(())
}
