use std::error::Error;
use std::process::Command;

fn linked_by_the_app_as_shipped(name: &str) -> Result<Vec<String>, Box<dyn Error>> {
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
    Ok(packages
        .lines()
        .filter(|package| package.starts_with(name))
        .map(str::to_owned)
        .collect())
}

#[test]
fn r1_6_the_app_as_shipped_links_no_schemars_since_only_crates_schema_writes_schemas()
-> Result<(), Box<dyn Error>> {
    assert_eq!(
        linked_by_the_app_as_shipped("schemars")?,
        Vec::<String>::new(),
        "the app links schemars. Only crates/schema turns on findsyoujobs-core's schema feature"
    );
    Ok(())
}

#[test]
fn r3_2_the_app_as_shipped_links_no_fake_llm_server() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        linked_by_the_app_as_shipped("findsyoujobs-fake-llm")?,
        Vec::<String>::new(),
        "the app links the fake LLM server. Only tests may depend on it"
    );
    Ok(())
}
