use std::error::Error;
use std::sync::Arc;

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::llm::{Client, Connection, Engine, Provider, Url};
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use serde_json::json;

/// The candidate's model, answered by `fake`.
pub fn connected_to(fake: &FakeLlm) -> Result<Arc<Connection>, Box<dyn Error>> {
    Ok(Arc::new(Connection {
        client: Client::new(Arc::new(Clock::start(0)))?,
        provider: Provider::OpenRouter,
        engine: Engine::OpenAiChat {
            base_url: Url::parse(fake.url())?,
        },
        model: "a-model".to_owned(),
        key: Some("the-key".to_owned()),
    }))
}

/// A reply the way OpenRouter streams it, a few characters at a time.
pub fn streamed(text: &str) -> Reply {
    let letters: Vec<char> = text.chars().collect();
    let pieces = letters.chunks(7).map(|piece| {
        let piece: String = piece.iter().collect();
        json!({ "model": "a-model-2026", "choices": [{ "delta": { "content": piece } }] })
    });
    let end = json!({
        "model": "a-model-2026",
        "choices": [{ "delta": {}, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": 2400, "completion_tokens": 310, "cost": 0.0042 },
    });
    let events: String = pieces
        .chain([end])
        .map(|event| format!("data: {event}\n\n"))
        .collect();
    Reply::stream().chunk(events + "data: [DONE]\n\n")
}
