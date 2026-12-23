use std::error::Error;
use std::path::Path;
use std::process::Command;

type Outcome = Result<(), Box<dyn Error>>;

const COMMITTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/api/schema.json");

#[test]
fn r1_6_the_program_writes_the_committed_schema_json_to_the_path_it_is_given() -> Outcome {
    let written = Path::new(env!("CARGO_TARGET_TMPDIR")).join("written-schema.json");
    std::fs::write(&written, "stale")?;
    let status = Command::new(env!("CARGO_BIN_EXE_findsyoujobs-schema"))
        .arg(&written)
        .status()?;
    assert!(status.success(), "the program failed");
    assert_eq!(
        std::fs::read_to_string(&written)?,
        std::fs::read_to_string(COMMITTED)?
    );
    Ok(())
}
