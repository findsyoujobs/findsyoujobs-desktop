use std::collections::BTreeMap;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::Kind;
use findsyoujobs_fake_llm::Reply;
use serde::Deserialize;
use serde_json::json;

use crate::rig::{
    MODEL, Outcome, PROMPT, Preset, REPLY, Rig, Tokens, Wire, chat_end, chat_piece, code_named,
    failed, replied, table,
};

#[derive(Deserialize)]
struct ErrorReply {
    provider: Preset,
    engine: Wire,
    status: u16,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    body: String,
    code: String,
    says: String,
}

#[derive(Deserialize)]
struct ErrorInAStream {
    provider: Preset,
    engine: Wire,
    events: Vec<String>,
    code: String,
    says: String,
    usage: Tokens,
}

#[tokio::test]
async fn r3_21_each_error_reply_gives_the_code_of_its_row() -> Outcome {
    let rig = Rig::start().await?;
    for row in table::<ErrorReply>("errors.json")? {
        let headers: Vec<_> = row
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        rig.fake
            .script(Reply::new(row.status, &headers).chunk(&row.body));
        let ask = rig.ask(row.provider, row.engine)?;
        let failure = failed(rig.run(&ask).await)?;
        let context = format!("{:?} {} {}", row.provider, row.status, row.body);
        assert_eq!(failure.error.code(), code_named(&row.code)?, "{context}");
        let detail = failure.error.detail();
        assert!(detail.contains(&row.status.to_string()), "{detail}");
        assert!(detail.contains(&row.says), "{detail} for {context}");
        assert!(!detail.contains(PROMPT), "{detail}");
        assert_eq!(failure.usage, Tokens::default().into(), "{context}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_each_error_inside_a_stream_gives_the_code_of_its_row_and_keeps_the_usage() -> Outcome
{
    let rig = Rig::start().await?;
    for row in table::<ErrorInAStream>("stream-errors.json")? {
        let stream = row.events.concat();
        rig.fake.script(Reply::stream().chunk(&stream));
        let ask = rig.ask(row.provider, row.engine)?;
        let failure = failed(rig.run(&ask).await).map_err(|error| format!("{error}: {stream}"))?;
        assert_eq!(failure.error.code(), code_named(&row.code)?, "{stream}");
        let detail = failure.error.detail();
        assert!(detail.contains(&row.says), "{detail} for {stream}");
        assert!(!detail.contains(REPLY), "{detail}");
        assert_eq!(failure.usage, row.usage.into(), "{stream}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_401_402_or_403_that_no_row_names_is_an_unknown_reply_with_its_body() -> Outcome {
    let rig = Rig::start().await?;
    let budget = |source: &str| {
        json!({ "error": { "code": 402, "message": "a new limit", "metadata": { "limit_source": source } } })
            .to_string()
    };
    for (preset, status, body) in [
        (Preset::Openrouter, 401, "<html>a proxy</html>".to_owned()),
        (
            Preset::Openrouter,
            401,
            json!({ "error": { "code": 499, "message": "a proxy" } }).to_string(),
        ),
        (Preset::Openrouter, 402, "<html>a proxy</html>".to_owned()),
        (Preset::Openrouter, 402, budget("a_new_source")),
        (
            Preset::Openrouter,
            403,
            json!({ "error": { "code": 403, "message": "Forbidden" } }).to_string(),
        ),
        (
            Preset::Openrouter,
            403,
            budget("openrouter_in_flight_budget"),
        ),
        (Preset::Openrouter, 413, budget("openrouter_key_limit")),
        (
            Preset::Anthropic,
            401,
            json!({ "error": { "type": "a_new_type", "message": "no" } }).to_string(),
        ),
        (Preset::Anthropic, 402, "a proxy".to_owned()),
        (Preset::Anthropic, 403, "a proxy".to_owned()),
        (
            Preset::Openai,
            401,
            json!({ "error": { "code": "a_new_code", "message": "no" } }).to_string(),
        ),
        (
            Preset::Openai,
            403,
            json!({ "error": { "code": "unsupported_country", "message": "no" } }).to_string(),
        ),
        (Preset::Zai, 401, "a proxy".to_owned()),
        (Preset::Opencode, 401, "a proxy".to_owned()),
        (
            Preset::Local,
            401,
            json!({ "error": { "type": "authentication_error", "message": "no" } }).to_string(),
        ),
        (Preset::Openrouter, 405, "a proxy".to_owned()),
        (
            Preset::Anthropic,
            413,
            json!({ "error": { "type": "request_too_large", "message": "no" } }).to_string(),
        ),
        (Preset::Openrouter, 201, "a proxy".to_owned()),
        (
            Preset::Openrouter,
            403,
            json!({ "error": { "code": 401, "message": "User not found." } }).to_string(),
        ),
        (Preset::Openrouter, 401, budget("openrouter_key_limit")),
        (Preset::Openrouter, 418, "a teapot".to_owned()),
        (Preset::Openrouter, 401, "[{\"error\":\"no\"}]".to_owned()),
        (Preset::Openai, 404, "a page that names no model".to_owned()),
    ] {
        rig.fake.script(Reply::new(status, &[]).chunk(&body));
        let ask = rig.ask(preset, Wire::Chat)?;
        let failure = failed(rig.run(&ask).await)?;
        let context = format!("{preset:?} {status} {body}");
        assert_eq!(failure.error.code(), ErrorCode::UnknownReply, "{context}");
        let says = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|body| body["error"]["message"].as_str().map(str::to_owned))
            .unwrap_or(body);
        assert!(failure.error.detail().contains(&says), "{failure:?}");
        assert!(
            failure.error.detail().contains(&status.to_string()),
            "{failure:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_zai_code_that_no_row_names_is_an_unknown_reply() -> Outcome {
    let rig = Rig::start().await?;
    for (status, code) in [
        (429, 1000),
        (401, 1002),
        (401, 1004),
        (429, 1112),
        (500, 1201),
        (400, 1209),
        (400, 1216),
        (400, 1219),
        (400, 1223),
        (400, 1260),
        (400, 1262),
        (429, 1303),
        (429, 1307),
        (429, 1312),
        (429, 1322),
    ] {
        let body = json!({ "error": { "code": code.to_string(), "message": "a new code" } });
        for (preset, wire) in [
            (Preset::Zai, Wire::Chat),
            (Preset::ZaiCoding, Wire::Messages),
        ] {
            rig.fake
                .script(Reply::new(status, &[]).chunk(body.to_string()));
            let ask = rig.ask(preset, wire)?;
            let failure = failed(rig.run(&ask).await)?;
            assert_eq!(
                failure.error.code(),
                ErrorCode::UnknownReply,
                "{status} {code}"
            );
            assert!(
                failure.error.detail().contains(&code.to_string()),
                "{failure:?}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_zai_code_written_as_a_number_is_the_same_code() -> Outcome {
    let rig = Rig::start().await?;
    for (status, code, expected) in [
        (401, 1000, ErrorCode::AuthFailed),
        (400, 1302, ErrorCode::RateLimited),
        (429, 1113, ErrorCode::CreditsOut),
    ] {
        for (preset, wire, field) in [
            (Preset::Zai, Wire::Chat, "code"),
            (Preset::ZaiCoding, Wire::Messages, "type"),
        ] {
            let body = json!({ "error": { field: code, "message": "a message" } });
            rig.fake
                .script(Reply::new(status, &[]).chunk(body.to_string()));
            let ask = rig.ask(preset, wire)?;
            let failure = failed(rig.run(&ask).await)?;
            assert_eq!(failure.error.code(), expected, "{status} {body}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_zai_code_in_a_reply_with_status_200_is_an_unknown_reply() -> Outcome {
    let rig = Rig::start().await?;
    let body = json!({ "error": { "code": "1113", "message": "Insufficient balance" } });
    let json_type = [("content-type", "application/json")];
    for reply in [
        Reply::new(200, &json_type).chunk(body.to_string()),
        Reply::stream().chunk(format!("data: {body}\n\n")),
    ] {
        rig.fake.script(reply);
        let ask = rig.ask(Preset::Zai, Wire::Chat)?;
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::UnknownReply);
        assert!(failure.error.detail().contains("1113"), "{failure:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_the_first_row_that_matches_a_reply_wins() -> Outcome {
    let rig = Rig::start().await?;
    let body = json!({ "error": { "code": 403, "message": "Request blocked", "metadata": {
        "limit_source": "openrouter_key_limit", "reasons": ["violence"],
    } } });
    rig.fake
        .script(Reply::new(403, &[]).chunk(body.to_string()));
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::KeyLimit);
    Ok(())
}

#[tokio::test]
async fn r3_21_a_refusal_that_is_empty_or_null_refuses_nothing() -> Outcome {
    let rig = Rig::start().await?;
    for refusal in [json!(""), json!(null)] {
        let piece = json!({ "model": MODEL, "choices": [{
            "index": 0, "delta": { "content": "OK", "refusal": refusal }, "finish_reason": null,
        }] });
        let stream = format!("data: {piece}\n\n{}data: [DONE]\n\n", chat_end("stop"));
        rig.fake.script(Reply::stream().chunk(stream));
        let ask = rig.ask(Preset::Openai, Wire::Chat)?;
        assert_eq!(replied(rig.run(&ask).await)?.text, "OK");
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_an_error_inside_a_stream_that_no_row_names_is_an_unknown_reply() -> Outcome {
    let rig = Rig::start().await?;
    let error = json!({ "code": "1302", "type": "overloaded_error", "message": "a message", "error_type": "server" });
    for preset in [
        Preset::Openai,
        Preset::Zai,
        Preset::ZaiCoding,
        Preset::Opencode,
        Preset::Local,
    ] {
        for (error, says) in [(error.clone(), "a message"), (json!({}), "no message")] {
            rig.fake
                .script(Reply::stream().chunk(format!("data: {}\n\n", json!({ "error": error }))));
            let ask = rig.ask(preset, Wire::Chat)?;
            let failure = failed(rig.run(&ask).await)?;
            assert_eq!(failure.error.code(), ErrorCode::UnknownReply, "{preset:?}");
            assert!(failure.error.detail().contains(says), "{failure:?}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_an_error_from_any_other_provider_goes_by_its_status() -> Outcome {
    let rig = Rig::start().await?;
    let not_found = format!("{{\"error\":{{\"message\":\"model \\\"{MODEL}\\\" not found\"}}}}");
    for (status, body, code) in [
        (404, not_found.clone(), ErrorCode::ModelUnavailable),
        (400, not_found, ErrorCode::BadRequest),
        (
            400,
            "{\"error\":\"a word\"}".to_owned(),
            ErrorCode::BadRequest,
        ),
        (400, "a proxy".to_owned(), ErrorCode::BadRequest),
        (429, "a proxy".to_owned(), ErrorCode::RateLimited),
        (499, "a proxy".to_owned(), ErrorCode::UnknownReply),
        (500, "a proxy".to_owned(), ErrorCode::ProviderError),
        (503, String::new(), ErrorCode::ProviderError),
        (599, "a proxy".to_owned(), ErrorCode::ProviderError),
        (600, "a proxy".to_owned(), ErrorCode::UnknownReply),
    ] {
        for preset in [Preset::Local, Preset::Zai, Preset::Openai] {
            rig.fake.script(Reply::new(status, &[]).chunk(&body));
            let ask = rig.ask(preset, Wire::Chat)?;
            let failure = failed(rig.run(&ask).await)?;
            assert_eq!(failure.error.code(), code, "{preset:?} {status} {body}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_finish_reason_of_1_provider_means_nothing_from_another() -> Outcome {
    let rig = Rig::start().await?;
    for reason in ["sensitive", "network_error", "error"] {
        let stream = chat_piece("OK") + &chat_end(reason) + "data: [DONE]\n\n";
        rig.fake.script(Reply::stream().chunk(stream));
        let ask = rig.ask(Preset::Openai, Wire::Chat)?;
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::UnknownReply, "{reason}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_cut_reply_names_the_kind_and_the_output_limit() -> Outcome {
    let rig = Rig::start().await?;
    for (kind, name) in [
        (Kind::Score, "score"),
        (Kind::Tailor, "tailor"),
        (Kind::Cover, "cover"),
        (Kind::Research, "research"),
        (Kind::Extract, "extract"),
        (Kind::Draft, "draft"),
        (Kind::Apply, "apply"),
        (Kind::Chat, "chat"),
        (Kind::LlmTest, "llm_test"),
    ] {
        let stream = chat_piece("OK") + &chat_end("length") + "data: [DONE]\n\n";
        rig.fake.script(Reply::stream().chunk(stream));
        let mut ask = rig.ask(Preset::Openai, Wire::Chat)?;
        ask.request.kind = kind;
        ask.request.max_tokens = 1234;
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::ReplyCut);
        let detail = failure.error.detail();
        assert!(detail.contains(name) && detail.contains("1234"), "{detail}");
    }
    Ok(())
}
