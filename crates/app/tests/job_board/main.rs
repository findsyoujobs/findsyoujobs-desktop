//! A job board that refuses a headless Chrome, read by the app on its real event loop. The loop takes the
//! main thread, so the app runs in a child process, and its window stays hidden. Its Chrome is the
//! computer's own, behind a shell script that puts every site on this machine, so the test needs Unix.

#[cfg(unix)]
mod reed;

#[cfg(unix)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    reed::main()
}

#[cfg(not(unix))]
fn main() {
    eprintln!("0 tests: a shell script starts the Chrome of this test, and Windows runs none");
}
