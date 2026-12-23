use std::error::Error;
use std::path::PathBuf;

fn var(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    Ok(std::env::var_os(name)
        .ok_or(format!("{name} is not set"))?
        .into())
}

fn os_app_data_folder() -> Result<PathBuf, Box<dyn Error>> {
    if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        Ok(var("HOME")?.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|_| Ok(var("HOME")?.join(".local/share")))
    }
}

#[test]
fn r2_34_a_debug_build_keeps_its_data_apart_from_the_candidates() -> Result<(), Box<dyn Error>> {
    let candidates = os_app_data_folder()?.join("findsyoujobs");
    let expected = if cfg!(debug_assertions) {
        candidates.join("dev")
    } else {
        candidates
    };
    assert_eq!(findsyoujobs::data_folder()?, expected);
    Ok(())
}
