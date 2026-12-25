//! Serves scripted replies to an app that runs by hand, as the recipe `ai-models.md` of the project
//! skill `verify-findsyoujobs` does. It gives 1 reply per request, in the order of its arguments,
//! and answers 599 after the last one. It ends when its input ends:
//!
//! `sleep 3600 | cargo run -p findsyoujobs-fake-llm --example serve -- models answer refused`

use std::error::Error;
use std::io;

use findsyoujobs_fake_llm::{FakeLlm, Reply};
use serde_json::{Value, json};

const MODELS: [&str; 2] = ["anthropic/claude-haiku-5.5", "a-model/from-the-fake-server"];

fn json_reply(status: u16, body: &Value) -> Reply {
    Reply::new(status, &[("content-type", "application/json")]).chunk(body.to_string())
}

fn answer() -> Reply {
    let word = json!({ "model": MODELS[0], "choices": [{ "delta": { "content": "ready" } }] });
    let end = json!({
        "model": MODELS[0],
        "choices": [{ "delta": {}, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": 14, "completion_tokens": 4, "cost": 0.000_034 },
    });
    Reply::stream().chunk(format!("data: {word}\n\ndata: {end}\n\ndata: [DONE]\n\n"))
}

fn reply(name: &str) -> Result<Reply, String> {
    match name {
        "models" => {
            let models: Vec<Value> = MODELS.iter().map(|id| json!({ "id": id })).collect();
            Ok(json_reply(200, &json!({ "data": models })))
        }
        "answer" => Ok(answer()),
        "refused" => Ok(json_reply(
            401,
            &json!({ "error": { "code": 401, "message": "User not found." } }),
        )),
        _ => Err(format!("{name} is none of models, answer and refused")),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let fake = FakeLlm::start().await?;
    for name in std::env::args().skip(1) {
        fake.script(reply(&name)?);
    }
    println!("{}", fake.url());
    let input = tokio::task::spawn_blocking(|| io::copy(&mut io::stdin(), &mut io::sink()));
    input.await??;
    Ok(())
}
