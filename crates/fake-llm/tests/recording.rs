use std::error::Error;
use std::fs;

use findsyoujobs_fake_llm::{Recording, recorded_folder};
use serde_json::json;

type Outcome = Result<(), Box<dyn Error>>;

#[test]
fn r3_2_a_recording_keeps_the_events_and_drops_what_names_the_account_or_the_call() -> Outcome {
    let request = json!({ "model": "m" });
    let headers = [
        ("Content-Type", "text/event-stream"),
        ("X-Generation-Id", "gen-179-abc"),
        ("Set-Cookie", "session=1"),
        ("CF-Ray", "8f-BOM"),
    ];
    let body = "data: {\"id\":\"gen-179-abc\",\"user_id\":\"user_2x\",\"n\":1}\n\n\
                event: a\ndata: {\"message\":{\"id\":\"msg_01\",\"model\":\"m\",\"parts\":[{\"id\":\"part_9\"}]}}\n\n\
                data: [DONE]\n\n";
    let recording = Recording::of(
        "https://provider.example/v1/messages",
        request.clone(),
        200,
        &headers,
        body,
    );
    assert_eq!(
        serde_json::to_value(&recording)?,
        json!({
            "source": "recorded from https://provider.example/v1/messages",
            "url": "https://provider.example/v1/messages",
            "request": request,
            "status": 200,
            "headers": { "content-type": "text/event-stream", "x-generation-id": "redacted-1" },
            "body": [
                "data: {\"id\":\"redacted-1\",\"user_id\":\"redacted-2\",\"n\":1}\n\n",
                "event: a\ndata: {\"message\":{\"id\":\"redacted-3\",\"model\":\"m\",\"parts\":[{\"id\":\"redacted-4\"}]}}\n\n",
                "data: [DONE]\n\n",
            ],
        })
    );
    Ok(())
}

#[test]
fn r3_2_a_recorded_error_with_no_events_stays_1_piece() {
    let recording = Recording::of(
        "https://provider.example",
        json!({}),
        401,
        &[],
        "{\"error\":1}",
    );
    assert_eq!(recording.body, ["{\"error\":1}"]);
    assert_eq!(recording.status, 401);
}

#[test]
fn r3_16_no_fixture_in_the_repository_holds_an_account_or_generation_id() -> Outcome {
    let recorded = recorded_folder();
    let tables = recorded.join("..");
    let mut read = 0;
    for entry in fs::read_dir(&recorded)?.chain(fs::read_dir(&tables)?) {
        let file = entry?.path();
        if file.extension().is_none_or(|kind| kind != "json") {
            continue;
        }
        let text = fs::read_to_string(&file)?;
        for private in [
            "gen-1",
            "user_3",
            "msg_011",
            "req_0",
            "sk-or",
            "sk-ant",
            "Bearer",
            "set-cookie",
        ] {
            assert!(!text.contains(private), "{private} in {}", file.display());
        }
        read += 1;
    }
    assert!(read >= 5, "read {read} files");
    Ok(())
}
