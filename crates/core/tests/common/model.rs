use findsyoujobs_core::dispatch::Ctx;
use findsyoujobs_core::error::CoreError;
use findsyoujobs_core::llm::Provider;
use findsyoujobs_core::llm::settings::{Connect, connect};
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use serde_json::json;

/// Connects the candidate's model, answered by `fake`.
pub async fn connect_to(fake: &FakeLlm, ctx: &Ctx) -> Result<(), CoreError> {
    let input = Connect {
        provider: Provider::OpenRouter,
        key: Some("the-key".to_owned()),
        base_url: Some(fake.url().to_owned()),
    };
    connect(ctx.clone(), input).await.map(drop)
}

/// A reply the way OpenRouter streams it, a few characters at a time.
pub fn streamed(text: &str) -> Reply {
    streamed_after(Reply::stream(), text)
}

/// The same reply after what `start` already sends.
pub fn streamed_after(start: Reply, text: &str) -> Reply {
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
    start.chunk(events + "data: [DONE]\n\n")
}
