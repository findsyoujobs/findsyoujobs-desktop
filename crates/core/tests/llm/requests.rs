use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::{Message, Role};
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use serde_json::json;

use crate::rig::{KEY, MODEL, Outcome, PROMPT, Preset, Rig, Wire, events, failed, replied, user};

const USER_AGENT: &str = concat!("findsyoujobs/", env!("CARGO_PKG_VERSION"));

fn header_names(request: &Received) -> Vec<&str> {
    let mut names: Vec<&str> = request
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    names.sort_unstable();
    names
}

fn assistant(text: &str) -> Message {
    Message {
        role: Role::Assistant,
        text: text.to_owned(),
    }
}

#[tokio::test]
async fn r3_16_a_chat_request_holds_the_call_and_names_only_the_app() -> Outcome {
    let rig = Rig::start().await?;
    rig.fake
        .script(Reply::stream().chunk(events(Wire::Chat, &["OK"]).concat()));
    let mut ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    ask.request.messages = vec![user(PROMPT), assistant("Which job?"), user("The first.")];
    replied(rig.run(&ask).await)?;
    let request = &rig.fake.requests()[0];
    assert_eq!(request.path, "/chat/completions");
    assert_eq!(
        request.json()?,
        json!({
            "model": MODEL,
            "messages": [
                { "role": "system", "content": "Answer in 1 word." },
                { "role": "user", "content": PROMPT },
                { "role": "assistant", "content": "Which job?" },
                { "role": "user", "content": "The first." },
            ],
            "max_tokens": 8,
            "stream": true,
            "stream_options": { "include_usage": true },
        })
    );
    assert_eq!(
        header_names(request),
        [
            "accept",
            "authorization",
            "content-length",
            "content-type",
            "host",
            "user-agent"
        ]
    );
    assert_eq!(request.header("user-agent"), Some(USER_AGENT));
    assert_eq!(request.header("accept"), Some("*/*"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    let bearer = format!("Bearer {KEY}");
    assert_eq!(request.header("authorization"), Some(bearer.as_str()));
    Ok(())
}

#[tokio::test]
async fn r3_16_a_messages_request_holds_the_call_and_names_only_the_app() -> Outcome {
    let rig = Rig::start().await?;
    rig.fake
        .script(Reply::stream().chunk(events(Wire::Messages, &["OK"]).concat()));
    let mut ask = rig.ask(Preset::Anthropic, Wire::Messages)?;
    ask.request.messages = vec![user(PROMPT), assistant("Which job?"), user("The first.")];
    replied(rig.run(&ask).await)?;
    let request = &rig.fake.requests()[0];
    assert_eq!(request.path, "/v1/messages");
    assert_eq!(
        request.json()?,
        json!({
            "model": MODEL,
            "system": "Answer in 1 word.",
            "messages": [
                { "role": "user", "content": PROMPT },
                { "role": "assistant", "content": "Which job?" },
                { "role": "user", "content": "The first." },
            ],
            "max_tokens": 8,
            "stream": true,
        })
    );
    assert_eq!(
        header_names(request),
        [
            "accept",
            "anthropic-version",
            "content-length",
            "content-type",
            "host",
            "user-agent",
            "x-api-key"
        ]
    );
    assert_eq!(request.header("user-agent"), Some(USER_AGENT));
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(request.header("anthropic-version"), Some("2026-10-21"));
    assert_eq!(request.header("x-api-key"), Some(KEY));
    Ok(())
}

#[tokio::test]
async fn r3_2_only_openai_gets_the_limit_as_max_completion_tokens() -> Outcome {
    let rig = Rig::start().await?;
    for (preset, name, other) in [
        (Preset::Openai, "max_completion_tokens", "max_tokens"),
        (Preset::Openrouter, "max_tokens", "max_completion_tokens"),
        (Preset::Zai, "max_tokens", "max_completion_tokens"),
        (Preset::Opencode, "max_tokens", "max_completion_tokens"),
        (Preset::Local, "max_tokens", "max_completion_tokens"),
    ] {
        rig.fake
            .script(Reply::stream().chunk(events(Wire::Chat, &["OK"]).concat()));
        let ask = rig.ask(preset, Wire::Chat)?;
        replied(rig.run(&ask).await)?;
        let requests = rig.fake.requests();
        let sent = requests.last().ok_or("no request")?.json()?;
        assert_eq!(sent[name], 8, "{preset:?}");
        assert_eq!(sent.get(other), None, "{preset:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_16_a_call_with_no_key_sends_no_header_for_one() -> Outcome {
    let rig = Rig::start().await?;
    for wire in [Wire::Chat, Wire::Messages] {
        rig.fake
            .script(Reply::stream().chunk(events(wire, &["OK"]).concat()));
        let mut ask = rig.ask(Preset::Local, wire)?;
        ask.key = None;
        replied(rig.run(&ask).await)?;
        let requests = rig.fake.requests();
        let request = requests.last().ok_or("no request")?;
        assert_eq!(request.header("authorization"), None, "{wire:?}");
        assert_eq!(request.header("x-api-key"), None, "{wire:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_16_a_call_with_an_empty_key_is_sent_and_the_provider_answers_it() -> Outcome {
    let rig = Rig::start().await?;
    for wire in [Wire::Chat, Wire::Messages] {
        rig.fake
            .script(Reply::stream().chunk(events(wire, &["OK"]).concat()));
        let mut ask = rig.ask(Preset::Openrouter, wire)?;
        ask.key = Some(String::new());
        assert_eq!(replied(rig.run(&ask).await)?.text, "OK", "{wire:?}");
    }
    let requests = rig.fake.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].header("authorization"), Some("Bearer"));
    Ok(())
}

#[tokio::test]
async fn r3_2_the_path_of_the_base_address_stays_with_or_without_a_last_slash() -> Outcome {
    let rig = Rig::start().await?;
    for (wire, path) in [
        (Wire::Chat, "/api/paas/v4/chat/completions"),
        (Wire::Messages, "/api/paas/v4/v1/messages"),
    ] {
        for end in ["", "/"] {
            rig.fake
                .script(Reply::stream().chunk(events(wire, &["OK"]).concat()));
            let base = format!("{}/api/paas/v4{end}", rig.fake.url());
            let ask = rig.ask_at(Preset::Zai, wire, &base)?;
            replied(rig.run(&ask).await)?;
            let requests = rig.fake.requests();
            assert_eq!(requests.last().ok_or("no request")?.path, path);
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_21_a_key_or_an_address_that_no_request_can_carry_fails_before_a_request() -> Outcome {
    let rig = Rig::start().await?;
    for wire in [Wire::Chat, Wire::Messages] {
        let mut ask = rig.ask(Preset::Openrouter, wire)?;
        ask.key = Some("pasted-with-a\nnew-line".to_owned());
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::InvalidInput);
        assert!(!failure.error.detail().contains("pasted"), "{failure:?}");

        let ask = rig.ask_at(Preset::Local, wire, "localhost:11434")?;
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::InvalidInput, "{failure:?}");
    }
    assert_eq!(rig.fake.requests().len(), 0);
    Ok(())
}

#[tokio::test]
async fn r3_16_a_redirect_sends_the_key_and_the_prompt_nowhere_else() -> Outcome {
    let rig = Rig::start().await?;
    let elsewhere = FakeLlm::start().await?;
    for wire in [Wire::Chat, Wire::Messages] {
        rig.fake
            .script(Reply::new(307, &[("location", elsewhere.url())]));
        let ask = rig.ask(Preset::Anthropic, wire)?;
        let failure = failed(rig.run(&ask).await)?;
        assert_eq!(failure.error.code(), ErrorCode::UnknownReply);
        assert!(failure.error.detail().contains("307"), "{failure:?}");
    }
    assert_eq!(elsewhere.requests().len(), 0);
    Ok(())
}
