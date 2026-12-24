use std::time::Duration;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::Usage;
use findsyoujobs_fake_llm::Reply;
use serde_json::json;
use tokio::net::TcpListener;

use crate::rig::{
    Ask, KEY, MODEL, Outcome, PROMPT, Preset, REPLY, Rig, Wire, chat_end, chat_piece, events,
    failed, message_end, message_piece, message_start, replied, soon, used,
};

const BOTH: [Wire; 2] = [Wire::Chat, Wire::Messages];
const CAP: usize = 20 * 1024 * 1024;
const DETAIL_LIMIT: usize = 200;

/// `total` bytes that end in `end`. The rest is 1 comment line, which a stream may hold anywhere.
fn padded(total: usize, end: &str) -> Vec<u8> {
    let mut bytes = b": ".to_vec();
    bytes.resize(total - end.len() - 2, b'x');
    bytes.extend_from_slice(b"\n\n");
    bytes.extend_from_slice(end.as_bytes());
    bytes
}

#[tokio::test]
async fn r3_21_a_stream_cut_after_any_event_is_never_an_answer() -> Outcome {
    let rig = Rig::start().await?;
    for wire in BOTH {
        let events = events(wire, &["One ", "two ", "three"]);
        for whole in 0..events.len() {
            for closes_cleanly in [true, false] {
                let kept = events[..whole].concat();
                let half = &events[whole][..events[whole].len() - 1];
                for sent in [kept.clone(), kept + half] {
                    let reply = Reply::stream().chunk(&sent);
                    rig.fake
                        .script(if closes_cleanly { reply } else { reply.cut() });
                    let ask = rig.ask(Preset::Openrouter, wire)?;
                    let failure = failed(rig.run(&ask).await)
                        .map_err(|error| format!("{error} after {sent:?}"))?;
                    assert_eq!(failure.error.code(), ErrorCode::Network, "{sent:?}");
                    assert!(!failure.error.detail().contains("two"), "{failure:?}");
                }
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_failed_call_keeps_the_last_usage_the_stream_reported() -> Outcome {
    let rig = Rig::start().await?;
    rig.fake
        .script(Reply::stream().chunk(message_start()).cut());
    let ask = rig.ask(Preset::Anthropic, Wire::Messages)?;
    assert_eq!(failed(rig.run(&ask).await)?.usage, used(24, 1));

    rig.fake.script(
        Reply::stream()
            .chunk(chat_piece("OK"))
            .chunk(chat_end("stop")),
    );
    let ask = rig.ask(Preset::Openai, Wire::Chat)?;
    assert_eq!(failed(rig.run(&ask).await)?.usage, used(24, 4));

    let with_the_error = json!({
        "error": { "message": "Rate limit exceeded" },
        "usage": { "prompt_tokens": 24, "completion_tokens": 2 },
    });
    rig.fake
        .script(Reply::stream().chunk(format!("data: {with_the_error}\n\n")));
    assert_eq!(failed(rig.run(&ask).await)?.usage, used(24, 2));

    rig.fake.script(Reply::stream().chunk(chat_piece("OK")));
    assert_eq!(failed(rig.run(&ask).await)?.usage, Usage::default());
    Ok(())
}

#[tokio::test]
async fn r3_21_a_server_that_never_answers_is_a_network_error() -> Outcome {
    let rig = Rig::start().await?;
    rig.fake.script(Reply::nothing());
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::Network, "{failure:?}");

    let closed = TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}", closed.local_addr()?);
    drop(closed);
    let ask = rig.ask_at(Preset::Local, Wire::Chat, &base)?;
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::Network);
    assert!(
        failure.error.detail().contains("onnection refused")
            || failure.error.detail().contains("actively refused"),
        "the detail names no cause: {failure:?}"
    );
    Ok(())
}

#[tokio::test]
async fn r3_21_an_error_reply_cut_in_the_middle_is_a_network_error() -> Outcome {
    let rig = Rig::start().await?;
    rig.fake
        .script(Reply::new(401, &[]).chunk("{\"error\":{\"code\":401").cut());
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    assert_eq!(
        failed(rig.run(&ask).await)?.error.code(),
        ErrorCode::Network
    );
    Ok(())
}

#[tokio::test]
async fn r3_21_a_malformed_event_fails_the_call_and_its_words_stay_out_of_the_detail() -> Outcome {
    let rig = Rig::start().await?;
    let choice = |choice: serde_json::Value| json!({ "model": MODEL, "choices": [choice] });
    let used = |usage: serde_json::Value| json!({ "model": MODEL, "choices": [], "usage": usage });
    let chat = [
        json!(REPLY),
        json!({ "model": MODEL, "text": REPLY }),
        json!({ "model": MODEL, "choices": { "text": REPLY } }),
        json!({ "model": [REPLY], "choices": [] }),
        choice(json!({ "index": 0, "text": REPLY })),
        choice(json!({ "delta": REPLY })),
        choice(json!({ "delta": { "content": [REPLY] } })),
        choice(json!({ "delta": {}, "finish_reason": [REPLY] })),
        used(json!({ "prompt_tokens": REPLY })),
        used(json!({ "completion_tokens": -1 })),
        used(json!({ "cost": REPLY })),
        used(json!(REPLY)),
        json!({ "type": "message_stop" }),
    ];
    let messages = [
        json!(REPLY),
        json!({ "delta": { "type": "text_delta", "text": REPLY } }),
        json!({ "type": "message_start" }),
        json!({ "type": "message_start", "message": { "usage": {} } }),
        json!({ "type": "message_start", "message": { "model": MODEL, "usage": { "input_tokens": REPLY } } }),
        json!({ "type": "content_block_start", "content_block": { "type": "text" } }),
        json!({ "type": "content_block_delta", "delta": { "type": "text_delta" } }),
        json!({ "type": "content_block_delta", "delta": { "type": "text_delta", "text": [REPLY] } }),
        json!({ "type": "content_block_delta", "delta": { "text": REPLY } }),
        json!({ "type": "message_delta", "delta": { "stop_reason": 5 } }),
        json!({ "type": "message_delta", "usage": { "output_tokens": 4 } }),
    ];
    let whole = |wire| events(wire, &["OK"]).concat();
    let mut streams = vec![
        (Wire::Chat, format!("data: {REPLY}\n\n").into_bytes()),
        (Wire::Messages, b"data: {\"type\":\n\n".to_vec()),
        (Wire::Messages, b"data: [DONE]\n\n".to_vec()),
        (
            Wire::Chat,
            b"data: {\"model\":\"m\xff\",\"choices\":[]}\n\n".to_vec(),
        ),
    ];
    for (wire, rows) in [(Wire::Chat, chat.as_slice()), (Wire::Messages, &messages)] {
        streams.extend(
            rows.iter()
                .map(|row| (wire, format!("data: {row}\n\n").into_bytes())),
        );
    }
    for (wire, mut stream) in streams {
        let row = String::from_utf8_lossy(&stream).into_owned();
        stream.extend_from_slice(whole(wire).as_bytes());
        rig.fake.script(Reply::stream().chunk(stream));
        let ask = rig.ask(Preset::Openrouter, wire)?;
        let failure = failed(rig.run(&ask).await).map_err(|error| format!("{error} for {row}"))?;
        assert_eq!(failure.error.code(), ErrorCode::UnknownReply, "{row}");
        assert!(!failure.error.detail().contains(REPLY), "{failure:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_an_end_with_no_text_no_reason_or_no_model_is_never_an_answer() -> Outcome {
    let rig = Rig::start().await?;
    let done = "data: [DONE]\n\n";
    let stop = "data: {\"type\":\"message_stop\"}\n\n";
    let no_model =
        "data: {\"choices\":[{\"delta\":{\"content\":\"OK\"},\"finish_reason\":\"stop\"}]}\n\n";
    for (wire, stream, code, says) in [
        (
            Wire::Chat,
            done.to_owned(),
            ErrorCode::EmptyReply,
            "no text",
        ),
        (
            Wire::Messages,
            stop.to_owned(),
            ErrorCode::EmptyReply,
            "no text",
        ),
        (
            Wire::Chat,
            events(Wire::Chat, &[]).concat(),
            ErrorCode::EmptyReply,
            "stop",
        ),
        (
            Wire::Chat,
            events(Wire::Chat, &[" \n"]).concat(),
            ErrorCode::EmptyReply,
            "stop",
        ),
        (
            Wire::Messages,
            events(Wire::Messages, &[""]).concat(),
            ErrorCode::EmptyReply,
            "end_turn",
        ),
        (
            Wire::Chat,
            chat_piece("OK") + done,
            ErrorCode::UnknownReply,
            "finish reason",
        ),
        (
            Wire::Messages,
            message_start() + &message_piece("OK") + stop,
            ErrorCode::UnknownReply,
            "finish reason",
        ),
        (
            Wire::Chat,
            chat_piece("OK") + &chat_end("a_new_reason") + done,
            ErrorCode::UnknownReply,
            "a_new_reason",
        ),
        (
            Wire::Chat,
            no_model.to_owned() + done,
            ErrorCode::UnknownReply,
            "model",
        ),
        (
            Wire::Messages,
            message_piece("OK") + &message_end("end_turn") + stop,
            ErrorCode::UnknownReply,
            "model",
        ),
    ] {
        rig.fake.script(Reply::stream().chunk(&stream));
        let ask = rig.ask(Preset::Openrouter, wire)?;
        let failure = failed(rig.run(&ask).await).map_err(|error| format!("{error}: {stream}"))?;
        assert_eq!(failure.error.code(), code, "{stream}");
        assert!(
            failure.error.detail().contains(says),
            "{failure:?} for {stream}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_200_that_is_no_stream_is_never_an_answer() -> Outcome {
    let rig = Rig::start().await?;
    let page = "<!doctype html><title>Sign in to the company network</title>";
    let html: &[(&str, &str)] = &[("content-type", "text/html")];
    let plain: &[(&str, &str)] = &[("content-type", "text/plain")];
    let json_type: &[(&str, &str)] = &[("content-type", "application/json; charset=utf-8")];
    let answer = json!({ "choices": [{ "message": { "content": REPLY } }], "error": null });
    let error = json!({ "error": { "message": "Rate limit exceeded", "metadata": { "error_type": "rate_limit_exceeded" } } });
    let stream = events(Wire::Chat, &[REPLY]).concat();
    for (headers, body, code, says) in [
        (
            html,
            page.to_owned(),
            ErrorCode::UnknownReply,
            "Sign in to the company network",
        ),
        (html, stream.clone(), ErrorCode::UnknownReply, "text/html"),
        (plain, stream, ErrorCode::UnknownReply, "text/plain"),
        (
            &[],
            page.to_owned(),
            ErrorCode::UnknownReply,
            "no content type",
        ),
        (
            json_type,
            answer.to_string(),
            ErrorCode::UnknownReply,
            "application/json",
        ),
        (json_type, String::new(), ErrorCode::UnknownReply, "0 bytes"),
        (
            json_type,
            error.to_string(),
            ErrorCode::RateLimited,
            "Rate limit exceeded",
        ),
    ] {
        rig.fake.script(Reply::new(200, headers).chunk(&body));
        let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), code, "{failure:?}");
        assert!(failure.error.detail().contains(says), "{failure:?}");
        assert!(!failure.error.detail().contains(REPLY), "{failure:?}");
    }

    let spelled_otherwise =
        Reply::new(200, &[("content-type", "Text/Event-Stream; charset=utf-8")]);
    rig.fake
        .script(spelled_otherwise.chunk(events(Wire::Chat, &["OK"]).concat()));
    let ask = rig.ask(Preset::Local, Wire::Chat)?;
    assert_eq!(replied(rig.run(&ask).await)?.text, "OK");
    Ok(())
}

#[tokio::test]
async fn r3_15_a_reply_of_20_mb_passes_and_1_more_byte_fails() -> Outcome {
    let rig = Rig::start().await?;
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let answer = events(Wire::Chat, &["OK"]).concat();
    rig.fake.script(Reply::stream().chunk(padded(CAP, &answer)));
    assert_eq!(replied(rig.run(&ask).await)?.text, "OK");

    rig.fake
        .script(Reply::stream().chunk(padded(CAP + 1, &answer)));
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::ReplyTooLarge);

    rig.fake.script(Reply::new(500, &[]).chunk(vec![b'x'; CAP]));
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::ProviderError);

    rig.fake
        .script(Reply::new(500, &[]).chunk(vec![b'x'; CAP + 1]));
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::ReplyTooLarge);
    Ok(())
}

#[tokio::test]
async fn r3_15_the_client_leaves_a_reply_that_passed_the_cap() -> Outcome {
    let rig = Rig::start().await?;
    let endless = Reply::stream().chunk(chat_piece("OK"));
    let endless = endless.chunk(vec![b'x'; CAP]).chunk(vec![b'x'; CAP]);
    let (endless, _reached, _open) = endless.hold();
    rig.fake.script(endless);
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let failure = failed(soon(rig.run(&ask)).await?)?;
    assert_eq!(failure.error.code(), ErrorCode::ReplyTooLarge);
    soon(rig.fake.until_a_client_left()).await??;
    Ok(())
}

#[tokio::test]
async fn r3_21_a_stream_in_an_encoding_the_client_did_not_ask_for_is_an_unknown_reply() -> Outcome {
    let rig = Rig::start().await?;
    for wire in BOTH {
        let stream = events(wire, &[REPLY]).concat();
        for encoding in ["gzip", "br", "GZIP, identity"] {
            let headers = [
                ("content-type", "text/event-stream"),
                ("content-encoding", encoding),
            ];
            rig.fake.script(Reply::new(200, &headers).chunk(&stream));
            let ask = rig.ask(Preset::Openrouter, wire)?;
            let failure = failed(rig.run(&ask).await)?;
            let detail = failure.error.detail();
            assert_eq!(failure.error.code(), ErrorCode::UnknownReply, "{failure:?}");
            assert!(detail.contains(encoding), "{failure:?}");
            assert!(!detail.contains(REPLY), "{failure:?}");
        }
        let headers = [
            ("content-type", "text/event-stream"),
            ("content-encoding", "Identity"),
        ];
        rig.fake.script(Reply::new(200, &headers).chunk(&stream));
        let ask = rig.ask(Preset::Openrouter, wire)?;
        assert_eq!(replied(rig.run(&ask).await)?.text, REPLY);
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_long_error_message_is_cut_and_an_echoed_key_is_hidden() -> Outcome {
    let rig = Rig::start().await?;
    let long =
        json!({ "error": { "type": "invalid_request_error", "message": "é".repeat(100_000) } });
    rig.fake
        .script(Reply::new(400, &[]).chunk(long.to_string()));
    let ask = rig.ask(Preset::Openai, Wire::Chat)?;
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::BadRequest);
    assert!(failure.error.detail().chars().count() < DETAIL_LIMIT + 40);

    let at_the_cut = "x".repeat(DETAIL_LIMIT - 15);
    let in_the_message =
        json!({ "error": { "message": format!("{at_the_cut} {KEY}") } }).to_string();
    for (status, body) in [
        (401, format!("the key {KEY} is not known")),
        (401, format!("{at_the_cut} {KEY}")),
        (401, in_the_message),
    ] {
        rig.fake.script(Reply::new(status, &[]).chunk(body));
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::UnknownReply);
        assert!(!failure.error.detail().contains("key-of"), "{failure:?}");
    }
    let echo = json!({ "error": { "message": format!("{KEY} is not known") } });
    rig.fake
        .script(Reply::stream().chunk(format!("data: {echo}\n\n")));
    let failure = failed(rig.run(&ask).await)?;
    assert!(!failure.error.detail().contains("key-of"), "{failure:?}");
    assert!(
        failure.error.detail().contains("is not known"),
        "{failure:?}"
    );

    let ask = Ask {
        key: Some(String::new()),
        ..ask
    };
    rig.fake.script(Reply::new(401, &[]).chunk("no key"));
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.detail(), "401 no key");
    Ok(())
}

#[tokio::test]
async fn r3_21_a_moderators_reasons_are_in_the_detail_and_what_it_flagged_is_not() -> Outcome {
    let rig = Rig::start().await?;
    for (metadata, says) in [
        (
            json!({ "reasons": ["violence"], "flagged_input": PROMPT }),
            "violence",
        ),
        (json!({ "patterns": [PROMPT] }), "a pattern"),
    ] {
        let body = json!({ "error": { "code": 403, "message": "Request blocked: a pattern", "metadata": metadata } });
        rig.fake
            .script(Reply::new(403, &[]).chunk(body.to_string()));
        let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::RefusedContent);
        assert!(failure.error.detail().ends_with(says), "{failure:?}");
        assert!(!failure.error.detail().contains(PROMPT), "{failure:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_named_error_with_no_message_keeps_the_prompt_out_of_the_detail() -> Outcome {
    let rig = Rig::start().await?;
    let body = json!({ "error": { "code": 403, "metadata": { "error_type": "refusal", "flagged_input": PROMPT } } });
    rig.fake
        .script(Reply::new(403, &[]).chunk(body.to_string()));
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::RefusedContent);
    assert_eq!(failure.error.detail(), "403 refusal with no message");
    Ok(())
}

#[tokio::test]
async fn r3_21_retry_after_is_read_as_seconds_or_as_a_date() -> Outcome {
    let rig = Rig::start().await?;
    for (header, expected) in [
        (Some("60"), Some(Duration::from_mins(1))),
        (Some("0"), Some(Duration::ZERO)),
        (Some("999999"), Some(Duration::from_secs(999_999))),
        (
            Some("Tue, 23 Dec 2025 00:01:30 GMT"),
            Some(Duration::from_secs(90)),
        ),
        (Some("Mon, 22 Dec 2025 23:59:59 GMT"), Some(Duration::ZERO)),
        (Some("soon"), None),
        (Some("-5"), None),
        (None, None),
    ] {
        for status in [429, 503] {
            let headers: Vec<_> = header.iter().map(|value| ("retry-after", *value)).collect();
            rig.fake.script(Reply::new(status, &headers));
            let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
            let failure = failed(rig.run(&ask).await)?;
            assert_eq!(failure.retry_after, expected, "{header:?} with {status}");
        }
    }
    Ok(())
}
