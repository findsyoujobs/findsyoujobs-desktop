use std::error::Error;
use std::fs;

use findsyoujobs_fake_llm::{Recording, recorded_folder};
use serde_json::{Value, json};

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

/// The string under each name that holds an id, in `value` and in the JSON that its strings carry.
fn ids_in(value: &Value, ids: &mut Vec<String>) {
    const NAMES: [&str; 6] = [
        "id",
        "user_id",
        "request_id",
        "x-generation-id",
        "request-id",
        "x-request-id",
    ];
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                match value {
                    Value::String(id) if NAMES.contains(&name.as_str()) => ids.push(id.clone()),
                    value => ids_in(value, ids),
                }
            }
        }
        Value::Array(values) => values.iter().for_each(|value| ids_in(value, ids)),
        Value::String(text) => {
            for line in text.lines() {
                let json = line.strip_prefix("data: ").unwrap_or(line);
                if let Ok(json @ (Value::Object(_) | Value::Array(_))) = serde_json::from_str(json)
                {
                    ids_in(&json, ids);
                }
            }
        }
        _ => {}
    }
}

#[test]
fn r3_16_the_search_for_ids_reads_headers_fields_and_the_json_inside_a_string() {
    let fixture = json!({
        "headers": { "x-generation-id": "a", "request-id": "b", "x-request-id": "c" },
        "body": "{\"id\":\"d\",\"error\":{\"request_id\":\"e\"}}",
        "events": ["event: x\ndata: {\"message\":{\"id\":\"f\",\"user_id\":\"g\"}}\n\n", "data: [{\"id\":\"h\"}]\n\n"],
        "id": 7,
        "says": "id",
    });
    let mut ids = Vec::new();
    ids_in(&fixture, &mut ids);
    ids.sort_unstable();
    assert_eq!(ids, ["a", "b", "c", "d", "e", "f", "g", "h"]);
}

#[test]
fn r3_16_no_fixture_in_the_repository_holds_an_account_or_generation_id() -> Outcome {
    let recorded = recorded_folder();
    let tables = recorded.join("..");
    let mut read = 0;
    let mut redacted = 0;
    for entry in fs::read_dir(&recorded)?.chain(fs::read_dir(&tables)?) {
        let file = entry?.path();
        if file.extension().is_none_or(|kind| kind != "json") {
            continue;
        }
        let text = fs::read_to_string(&file)?;
        for private in ["sk-or", "sk-ant", "Bearer", "set-cookie"] {
            assert!(!text.contains(private), "{private} in {}", file.display());
        }
        let mut ids = Vec::new();
        ids_in(&serde_json::from_str(&text)?, &mut ids);
        for id in &ids {
            assert!(id.starts_with("redacted-"), "{id} in {}", file.display());
        }
        redacted += ids.len();
        read += 1;
    }
    assert!(read >= 5, "read {read} files");
    assert!(redacted >= 100, "found {redacted} ids");
    Ok(())
}
