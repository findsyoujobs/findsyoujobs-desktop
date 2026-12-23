//! Prints a resume file as markdown, and its warnings on the error stream: `cargo run --example
//! import -- resume.txt`

use std::error::Error;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("give the path of 1 resume file")?;
    let imported = findsyoujobs_docs::import(std::fs::read(&path)?, &path).await?;
    print!("{}", imported.markdown);
    for warning in imported.warnings {
        eprintln!("{}", serde_json::to_string(&warning)?);
    }
    Ok(())
}
