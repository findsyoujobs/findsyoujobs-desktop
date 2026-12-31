use std::process::Command;

/// Each process of the Chromes that this test started, with its state.
pub fn what_the_chromes_do() -> String {
    let look = include_str!("look.sh");
    match Command::new("sh").args(["-c", look]).output() {
        Ok(seen) => String::from_utf8_lossy(&[seen.stdout, seen.stderr].concat()).into_owned(),
        Err(error) => format!("the look at the Chromes failed: {error}"),
    }
}
