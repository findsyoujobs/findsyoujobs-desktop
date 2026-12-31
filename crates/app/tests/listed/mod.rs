use std::env;

/// Whether `cargo nextest` asked this program for [the names of its tests][list] instead of a run. It
/// asks a second time for the ignored tests, and there are none.
///
/// [list]: https://nexte.st/docs/design/custom-test-harnesses/
pub fn has_listed(test: &str) -> bool {
    let is_list = env::args().any(|arg| arg == "--list");
    if is_list && !env::args().any(|arg| arg == "--ignored") {
        println!("{test}: test");
    }
    is_list
}
