//! Reads fixtures, and imports bytes with `import`, as an action does.

use std::error::Error;
use std::path::PathBuf;

use findsyoujobs_docs::{ImportError, Imported, import};

pub type Outcome = Result<(), Box<dyn Error>>;

pub fn fixture(path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/resumes");
    std::fs::read(root.join(path)).map_err(|error| format!("{path}: {error}").into())
}

pub fn gold(path: &str) -> Result<String, Box<dyn Error>> {
    Ok(String::from_utf8(fixture(path)?)?)
}

#[expect(
    clippy::expect_used,
    reason = "a test that can't start a runtime has nothing to check"
)]
pub fn read(bytes: Vec<u8>, filename: &str) -> Result<Imported, ImportError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime for the import");
    runtime.block_on(import(bytes, filename))
}

pub fn markdown(bytes: Vec<u8>, filename: &str) -> Result<String, ImportError> {
    read(bytes, filename).map(|imported| imported.markdown)
}
