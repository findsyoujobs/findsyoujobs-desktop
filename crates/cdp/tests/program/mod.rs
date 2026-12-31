use std::io;
use std::path::Path;
use std::process::Command;

/// Writes `script` to `path` as a program that starts at once. A shell writes it, because Linux
/// starts no file that a process has open to write ([`ETXTBSY`][man]). A file this process has open
/// goes to every child another test starts in that moment, and stays open there until the child
/// starts its own program.
///
/// [man]: https://man7.org/linux/man-pages/man2/execve.2.html
pub fn write_program(path: &Path, script: &str) -> io::Result<()> {
    let write = r#"printf %s "$1" > "$0" && chmod 755 "$0""#;
    let written = Command::new("/bin/sh")
        .args(["-c", write])
        .arg(path)
        .arg(script)
        .status()?;
    if written.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "the shell did not write {}: {written}",
            path.display()
        )))
    }
}
