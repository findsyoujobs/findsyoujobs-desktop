use std::error::Error;
use std::fs;
use std::iter;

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

/// Every string in `value`, names included, and every string in the JSON that a string carries. A
/// string is read after its JSON escapes, so `\u0073k-` reads `sk-`.
fn words_in(value: &Value, words: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                words.push(name.clone());
                words_in(value, words);
            }
        }
        Value::Array(values) => values.iter().for_each(|value| words_in(value, words)),
        Value::String(text) => {
            words.push(text.clone());
            for line in iter::once(text.as_str()).chain(text.lines()) {
                let json = line.strip_prefix("data: ").unwrap_or(line);
                if let Ok(json @ (Value::Object(_) | Value::Array(_))) = serde_json::from_str(json)
                {
                    words_in(&json, words);
                }
            }
        }
        Value::Number(number) => words.push(number.to_string()),
        Value::Bool(_) | Value::Null => {}
    }
}

/// The start of each provider's keys and ids, and how many letters, digits, `-` or `_` follow it at
/// least. A word such as `user_id`, or a key that an error message masks, has fewer.
const FORMS: [(&str, usize); 7] = [
    ("sk-", 16),
    ("org-", 16),
    ("req_", 16),
    ("msg_", 8),
    ("gen-", 8),
    ("user_", 8),
    ("chatcmpl-", 8),
];

/// A run of this many letters, digits, `-` or `_` with a digit in it reads as a key or an id,
/// whatever starts it. Z.ai's keys start with no fixed letters.
const LONG: usize = 20;

/// The 4 long runs that the fixtures hold and anyone may read: a folder of the evidence that a
/// `source` links, the signature in Anthropic's example of a thinking block, and 2 names of fields.
const PUBLIC: [&str; 4] = [
    "2026-12-23-step-03-prototypes",
    "EqQBCgIYAhIM1gbcDa9GJwZA2b3hGgxBdjrkzLoky3dl1pkiMOYds",
    "ephemeral_1h_input_tokens",
    "ephemeral_5m_input_tokens",
];

fn of_an_id(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_')
}

/// The first thing in `text` that names a key, an account, a call or a session.
fn private_in(text: &str) -> Option<&str> {
    let long = text
        .split(|letter| !of_an_id(letter))
        .find(|run| run.len() >= LONG && run.contains(|letter: char| letter.is_ascii_digit()));
    if let Some(run) = long.filter(|run| !PUBLIC.contains(run)) {
        return Some(run);
    }
    for (start, least) in FORMS {
        for (at, _) in text.match_indices(start) {
            let rest = &text[at + start.len()..];
            let length = rest.chars().take_while(|letter| of_an_id(*letter)).count();
            if length >= least {
                return Some(&text[at..at + start.len() + length]);
            }
        }
    }
    ["Bearer", "set-cookie"]
        .into_iter()
        .find(|word| text.contains(word))
}

#[test]
fn r3_16_the_search_for_keys_and_ids_knows_each_providers_form() {
    for private in [
        "sk-proj-AbCdEfGhIjKlMnOpQrStUvWxYzAbCdEfGhIjKlMnOpQrStUvWx",
        "sk-ant-api03-AbCdEfGhIjKlMnOpQrSt",
        "sk-or-v1-0123456789abcdef",
        "org-AbCdEfGhIjKlMnOpQrStUvWx",
        "req_0123456789abcdef0123456789abcdef",
        "msg_01XFDUDYJgAACzvnptvVoYEL",
        "gen-1798041756-AbCdEfGhIjKlMnOpQrSt",
        "user_2xAbCdEfGh",
        "chatcmpl-AbCdEfGh",
        "toolu_01T1x1fJ34qAmk2tNTrN7Up6",
        "0123456789abcdef0123456789abcdef",
        "AIzaSyA1bC2dE3fG4hI5jK6lM7nO8pQ9rS0tUvW",
        "12345678901234567890",
    ] {
        let header = format!("{{\"headers\":{{\"x-any\":\"{private}\"}}}}");
        assert_eq!(private_in(&header), Some(private));
    }
    assert_eq!(
        private_in("0123456789abcdef0123456789abcdef.AbCdEfGhIjKlMnOp"),
        Some("0123456789abcdef0123456789abcdef"),
    );
    assert_eq!(private_in("authorization: Bearer x"), Some("Bearer"));
    assert_eq!(private_in("set-cookie: a=b"), Some("set-cookie"));
    for public in [
        "{\"user_id\":\"redacted-1\"}",
        "Incorrect API key provided: sk-proj-********************",
        "{\"code\":\"api_key_spend_limit_exceeded\"}",
        "invalid x-api-key",
        "model_context_window_exceeded",
        "a1b2c3d4e5f6g7h8i9j",
        "1234567890 1234567890",
    ] {
        assert_eq!(private_in(public), None);
    }
    for public in PUBLIC {
        assert_eq!(private_in(public), None);
        assert_eq!(
            private_in(&format!("{public}0")).map(str::len),
            Some(public.len() + 1)
        );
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
fn r3_16_the_search_for_keys_reads_names_numbers_escapes_and_the_json_inside_a_string() -> Outcome {
    let fixture = r#"{
        "headers": { "x-a": "\u0062" },
        "body": "{\"c\":{\"d\":\"\\u0065\"}}",
        "pretty": "{\n  \"f\": \"g\"\n}",
        "events": ["event: x\ndata: {\"h\":[\"i\"]}\n\n"],
        "count": 7,
        "kept": true
    }"#;
    let mut words = Vec::new();
    words_in(&serde_json::from_str(fixture)?, &mut words);
    for word in ["x-a", "b", "c", "d", "e", "f", "g", "h", "i", "7"] {
        assert!(words.iter().any(|read| read == word), "{word} in {words:?}");
    }
    Ok(())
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
        let fixture = serde_json::from_str(&fs::read_to_string(&file)?)?;
        let mut words = Vec::new();
        words_in(&fixture, &mut words);
        for word in &words {
            assert_eq!(private_in(word), None, "in {}", file.display());
        }
        let mut ids = Vec::new();
        ids_in(&fixture, &mut ids);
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
