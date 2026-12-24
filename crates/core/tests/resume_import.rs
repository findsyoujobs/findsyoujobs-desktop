//! `resume.import` in the real core, on the resume files of `crates/docs`.

mod common;

use std::error::Error;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::start;
use findsyoujobs_core::dispatch::ACTIONS;
use serde_json::{Value, json};

type Outcome = Result<(), Box<dyn Error>>;

fn file(name: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/tests/fixtures/resumes");
    std::fs::read(folder.join(name)).map_err(|error| format!("{name}: {error}").into())
}

async fn import(filename: &str, bytes: &[u8]) -> Result<Value, Box<dyn Error>> {
    let input = json!({ "filename": filename, "bytes": STANDARD.encode(bytes) });
    let answer = start(ACTIONS)?.dispatch("resume.import", input).await;
    Ok(answer.unwrap_or_else(|error| json!(error)["code"].clone()))
}

#[tokio::test]
async fn r4_1_a_resume_file_comes_back_as_markdown_with_its_format_and_no_warning() -> Outcome {
    let gold = String::from_utf8(file("libreoffice/marguerite-oyelaran.md")?)?;
    assert_eq!(
        import("resume.md", gold.as_bytes()).await?,
        json!({ "markdown": gold, "format": "md", "warnings": [] })
    );
    let text = file("formats/marguerite-oyelaran.txt")?;
    assert_eq!(
        import("Marguerite's résumé.TXT", &text).await?,
        json!({ "markdown": gold.replace("**", ""), "format": "txt", "warnings": [] })
    );
    Ok(())
}

#[tokio::test]
async fn r4_5_what_a_recruiter_would_miss_comes_back_with_the_line_it_is_on() -> Outcome {
    let resume = String::from_utf8(file("libreoffice/marguerite-oyelaran.md")?)?
        .replace("+44 7700 900733 | ", "")
        .replace("Thornbury Mills, June 2018 – Present", "Thornbury Mills");
    let answer = import("resume.md", resume.as_bytes()).await?;
    assert_eq!(
        answer["warnings"],
        json!([
            { "code": "no_phone", "line": null },
            { "code": "job_no_dates", "line": 11 },
        ])
    );
    Ok(())
}

#[tokio::test]
async fn r4_1_a_file_the_app_cannot_read_comes_back_as_the_importers_own_code() -> Outcome {
    for (filename, bytes, code) in [
        (
            "resume.doc",
            file("formats/marguerite-oyelaran.doc")?,
            "doc_format_unsupported",
        ),
        (
            "resume.docx",
            file("edge/password.docx")?,
            "doc_password_protected",
        ),
        ("resume.pdf", Vec::new(), "doc_empty"),
        ("resume.txt", b" \n\n".to_vec(), "doc_no_text"),
        ("resume.txt", b"Zo\xeb Example".to_vec(), "text_not_utf8"),
        (
            "resume.txt",
            vec![b'a'; 20 * 1024 * 1024 + 1],
            "doc_too_large",
        ),
    ] {
        assert_eq!(import(filename, &bytes).await?, code, "{filename}");
    }
    Ok(())
}

#[tokio::test]
async fn r4_1_bytes_that_are_not_base64_are_invalid_input() -> Outcome {
    let input = json!({ "filename": "resume.txt", "bytes": "Ada Example!" });
    let answer = start(ACTIONS)?.dispatch("resume.import", input).await;
    assert_eq!(
        answer.map_err(|error| json!(error)["code"].clone()),
        Err(json!("invalid_input"))
    );
    Ok(())
}
