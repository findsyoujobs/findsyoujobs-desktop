use std::error::Error;
use std::process::Command;

#[test]
fn r1_6_the_app_as_shipped_links_no_schemars_since_only_crates_schema_writes_schemas()
-> Result<(), Box<dyn Error>> {
    let tree = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--locked",
            "-p",
            "findsyoujobs",
            "-e",
            "normal,no-proc-macro",
            "--prefix",
            "none",
            "-f",
            "{p}",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()?;
    assert!(
        tree.status.success(),
        "{}",
        String::from_utf8_lossy(&tree.stderr)
    );
    let packages = String::from_utf8(tree.stdout)?;
    assert!(
        packages
            .lines()
            .any(|package| package.starts_with("tauri v")),
        "cargo tree listed no tauri, so it read the wrong tree:\n{packages}"
    );
    let linked: Vec<&str> = packages
        .lines()
        .filter(|package| package.starts_with("schemars"))
        .collect();
    assert_eq!(
        linked,
        Vec::<&str>::new(),
        "the app links schemars. Only crates/schema turns on findsyoujobs-core's schema feature"
    );
    Ok(())
}
