use findsyoujobs_core::llm::Usage;
use findsyoujobs_fake_llm::Reply;
use serde::Deserialize;
use serde_json::json;

use crate::rig::{
    MODEL, Outcome, Preset, Rig, Said, Tokens, Wire, beside, chat_end, chat_piece, events, go_on,
    message_end, message_piece, message_start, replied, table, text, used, user,
};

const BOTH: [Wire; 2] = [Wire::Chat, Wire::Messages];

#[derive(Deserialize)]
struct Example {
    name: String,
    provider: Preset,
    engine: Wire,
    events: Vec<String>,
    text: String,
    model: String,
    usage: Tokens,
}

#[tokio::test]
async fn r3_2_a_recorded_openrouter_reply_gives_its_text_model_usage_and_cost_in_both_formats()
-> Outcome {
    for (wire, path) in [
        (Wire::Chat, "/chat/completions"),
        (Wire::Messages, "/v1/messages"),
    ] {
        let rig = Rig::start().await?;
        let mut ask = rig.ask(Preset::Openrouter, wire)?;
        ask.model = "anthropic/claude-haiku-5.5".to_owned();
        ask.request.system = "Reply with the single word OK.".to_owned();
        ask.request.messages = vec![user("Are you there?")];
        let reply = replied(rig.run(&ask).await)?;
        assert_eq!(reply.text, "OK", "{wire:?}");
        assert_eq!(reply.model, "anthropic/claude-haiku-5.5", "{wire:?}");
        assert_eq!(
            reply.usage,
            Usage {
                tokens_in: Some(24),
                tokens_out: Some(4),
                tokens_cache_read: Some(0),
                tokens_cache_write: Some(0),
                cost_usd: Some(0.000_004_4),
                pays_extra: false,
            },
            "{wire:?}"
        );
        assert_eq!(
            rig.said(),
            [Said::Reference("redacted-1".to_owned()), text("OK")],
            "{wire:?}"
        );
        assert_eq!(rig.fake.requests()[0].path, path);
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_each_providers_example_gives_1_reply_however_its_bytes_are_written_and_split()
-> Outcome {
    let rig = Rig::start().await?;
    for example in table::<Example>("streams.json")? {
        let whole = example.events.concat();
        let with_keep_alives = example
            .events
            .iter()
            .map(|event| format!(": OPENROUTER PROCESSING\n\n:\n{event}"))
            .collect::<String>();
        for (written, stream) in [
            ("as the example", whole.clone()),
            ("with CRLF", whole.replace('\n', "\r\n")),
            ("with no space", whole.replace("data: ", "data:")),
            ("with keep-alives", with_keep_alives),
        ] {
            for size in [1, 7, stream.len()] {
                let mut reply = Reply::stream();
                for piece in stream.as_bytes().chunks(size) {
                    reply = reply.chunk(piece);
                }
                rig.fake.script(reply);
                let ask = rig.ask(example.provider, example.engine)?;
                let context = format!("{}, {written}, {size} bytes a chunk", example.name);
                let reply = replied(rig.run(&ask).await).map_err(|e| format!("{context}: {e}"))?;
                assert_eq!(reply.text, example.text, "{context}");
                assert_eq!(reply.model, example.model, "{context}");
                assert_eq!(reply.usage, example.usage.into(), "{context}");
                assert_eq!(rig.said_text(), example.text, "{context}");
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_a_character_split_at_any_byte_arrives_whole() -> Outcome {
    let said = "Grüße, 你好, 🦀";
    let rig = Rig::start().await?;
    for wire in BOTH {
        let stream = events(wire, &[said]).concat();
        for at in 1..stream.len() {
            let (start, end) = stream.as_bytes().split_at(at);
            rig.fake.script(Reply::stream().chunk(start).chunk(end));
            let ask = rig.ask(Preset::Openrouter, wire)?;
            assert_eq!(replied(rig.run(&ask).await)?.text, said, "{wire:?} at {at}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_an_event_may_hold_its_json_on_2_data_lines() -> Outcome {
    let rig = Rig::start().await?;
    let two_lines = format!(
        "id: 7\nretry: 10\ndata: {{\"model\":\"{MODEL}\",\ndata: \"choices\":[{{\"index\":0,\"delta\":{{\"content\":\"OK\"}}}}]}}\n\n"
    );
    let empty = "data:\n\ndata\n\n";
    rig.fake
        .script(Reply::stream().chunk(two_lines + empty + &chat_end("stop") + "data: [DONE]\n\n"));
    let ask = rig.ask(Preset::Local, Wire::Chat)?;
    assert_eq!(replied(rig.run(&ask).await)?.text, "OK");
    Ok(())
}

#[tokio::test]
async fn r3_2_a_piece_of_100_000_characters_and_a_prompt_as_long_arrive_whole() -> Outcome {
    let long = "a \"quoted\"\n\u{1F980} ".repeat(100_000 / 13 + 1);
    assert!(long.chars().count() >= 100_000);
    let rig = Rig::start().await?;
    for wire in BOTH {
        rig.fake
            .script(Reply::stream().chunk(events(wire, &[&long]).concat()));
        let mut ask = rig.ask(Preset::Openrouter, wire)?;
        ask.request.messages = vec![user(&long)];
        assert!(replied(rig.run(&ask).await)?.text == long, "{wire:?}");
        let requests = rig.fake.requests();
        let sent = requests.last().ok_or("no request")?.json()?;
        let messages = sent["messages"].as_array().ok_or("no messages")?;
        let prompt = messages.last().ok_or("no message")?;
        assert!(prompt["content"] == long, "{wire:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_reasoning_is_never_part_of_the_answer() -> Outcome {
    let rig = Rig::start().await?;
    let reasons = json!({
        "model": MODEL,
        "choices": [{ "index": 0, "delta": {
            "content": "", "reasoning": "thinking", "reasoning_content": "thinking",
        } }],
    });
    rig.fake.script(
        Reply::stream()
            .chunk(format!("data: {reasons}\n\n"))
            .chunk(events(Wire::Chat, &["OK"]).concat()),
    );
    let ask = rig.ask(Preset::Zai, Wire::Chat)?;
    assert_eq!(replied(rig.run(&ask).await)?.text, "OK");
    Ok(())
}

#[tokio::test]
async fn r3_2_the_text_a_block_starts_with_is_part_of_the_answer() -> Outcome {
    let rig = Rig::start().await?;
    let block = json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "text", "text": "O" } });
    rig.fake.script(
        Reply::stream()
            .chunk(message_start())
            .chunk(format!("event: content_block_start\ndata: {block}\n\n"))
            .chunk(message_piece("K"))
            .chunk(message_end("end_turn"))
            .chunk("data: {\"type\":\"message_stop\"}\n\n"),
    );
    let ask = rig.ask(Preset::Anthropic, Wire::Messages)?;
    assert_eq!(replied(rig.run(&ask).await)?.text, "OK");
    assert_eq!(rig.said(), [text("O"), text("K")]);
    Ok(())
}

#[tokio::test]
async fn r3_2_a_reply_ends_at_its_last_event_while_the_connection_stays_open() -> Outcome {
    let rig = Rig::start().await?;
    for wire in BOTH {
        let (reply, reached, open) = Reply::stream()
            .chunk(events(wire, &["O", "K"]).concat())
            .hold();
        rig.fake.script(reply.chunk(chat_piece(" and more")));
        let ask = rig.ask(Preset::Openrouter, wire)?;
        let steps = async {
            reached.await?;
            go_on(open)
        };
        let outcome = beside(rig.run(&ask), steps).await?;
        assert_eq!(replied(outcome)?.text, "OK", "{wire:?}");
        assert_eq!(rig.said(), [text("O"), text("K")], "{wire:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_the_last_usage_a_stream_reports_is_the_replys_usage() -> Outcome {
    let rig = Rig::start().await?;
    let chat = |usage: serde_json::Value| {
        format!(
            "data: {}\n\n",
            json!({ "model": MODEL, "choices": [], "usage": usage })
        )
    };
    let details = json!({ "cached_tokens": 100, "cache_write_tokens": 20 });
    rig.fake.script(
        Reply::stream()
            .chunk(chat(json!({ "prompt_tokens": 1, "completion_tokens": 1 })))
            .chunk(chat_piece("OK"))
            .chunk(chat_end("stop"))
            .chunk(chat(json!({
                "prompt_tokens": 124, "completion_tokens": 4, "cost": 0.5, "prompt_tokens_details": details,
            })))
            .chunk(chat(serde_json::Value::Null))
            .chunk("data: [DONE]\n\n"),
    );
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let expected = Usage {
        tokens_in: Some(124),
        tokens_out: Some(4),
        tokens_cache_read: Some(100),
        tokens_cache_write: Some(20),
        cost_usd: Some(0.5),
        pays_extra: false,
    };
    assert_eq!(replied(rig.run(&ask).await)?.usage, expected);

    let start = json!({ "type": "message_start", "message": { "model": MODEL, "usage": {
        "input_tokens": 4, "cache_read_input_tokens": 100, "cache_creation_input_tokens": 20, "output_tokens": 1,
    } } });
    let end = json!({
        "type": "message_delta", "delta": { "stop_reason": "end_turn" }, "usage": { "output_tokens": 4, "cost": 0.5 },
    });
    rig.fake.script(
        Reply::stream()
            .chunk(format!("data: {start}\n\n"))
            .chunk(message_piece("OK"))
            .chunk(format!("data: {end}\n\n"))
            .chunk("data: {\"type\":\"message_stop\"}\n\n"),
    );
    let ask = rig.ask(Preset::Openrouter, Wire::Messages)?;
    assert_eq!(replied(rig.run(&ask).await)?.usage, expected);
    Ok(())
}

#[tokio::test]
async fn r3_2_what_an_event_leaves_out_keeps_the_value_of_the_event_before() -> Outcome {
    let rig = Rig::start().await?;
    let only_usage = json!({ "type": "message_delta", "delta": { "stop_reason": null }, "usage": { "output_tokens": 9 } });
    rig.fake.script(
        Reply::stream()
            .chunk(message_start() + &message_piece("OK") + &message_end("end_turn"))
            .chunk(format!("data: {only_usage}\n\n"))
            .chunk("data: {\"type\":\"message_stop\"}\n\n"),
    );
    let ask = rig.ask(Preset::Anthropic, Wire::Messages)?;
    assert_eq!(replied(rig.run(&ask).await)?.usage, used(24, 9));

    let only_text = json!({ "choices": [{ "delta": { "content": "K" }, "finish_reason": null }] });
    rig.fake.script(
        Reply::stream()
            .chunk(chat_piece("O") + &chat_end("stop"))
            .chunk(format!("data: {only_text}\n\ndata: [DONE]\n\n")),
    );
    let ask = rig.ask(Preset::Local, Wire::Chat)?;
    let reply = replied(rig.run(&ask).await)?;
    assert_eq!((reply.text.as_str(), reply.model.as_str()), ("OK", MODEL));
    Ok(())
}

#[tokio::test]
async fn r3_2_token_counts_past_the_largest_number_stop_at_it() -> Outcome {
    let rig = Rig::start().await?;
    let start = json!({ "type": "message_start", "message": { "model": MODEL, "usage": {
        "input_tokens": u64::MAX, "cache_read_input_tokens": 1, "output_tokens": 1,
    } } });
    let rest = events(Wire::Messages, &["OK"])[1..].concat();
    rig.fake
        .script(Reply::stream().chunk(format!("data: {start}\n\n{rest}")));
    let ask = rig.ask(Preset::Anthropic, Wire::Messages)?;
    let usage = replied(rig.run(&ask).await)?.usage;
    assert_eq!(usage.tokens_in, Some(u64::MAX));
    Ok(())
}

#[tokio::test]
async fn r3_2_a_good_stream_may_mix_its_line_ends_carry_a_byte_order_mark_and_end_twice() -> Outcome
{
    let rig = Rig::start().await?;
    for wire in BOTH {
        let events = events(wire, &["O", "K"]);
        let whole = events.concat();
        let every_other = |change: fn(&str) -> String| {
            let changed = events.iter().enumerate().map(|(at, event)| {
                if at % 2 == 0 {
                    change(event)
                } else {
                    event.clone()
                }
            });
            changed.collect::<String>()
        };
        let last = &events[events.len() - 1];
        for (written, stream) in [
            (
                "CRLF on every other event",
                every_other(|event| event.replace('\n', "\r\n")),
            ),
            (
                "no space on every other event",
                every_other(|event| event.replace("data: ", "data:")),
            ),
            ("a byte order mark first", format!("\u{feff}{whole}")),
            (
                "a byte order mark before every other event",
                every_other(|event| format!("\u{feff}{event}")),
            ),
            ("its last event twice", format!("{whole}{last}")),
        ] {
            for size in [1, stream.len()] {
                let mut reply = Reply::stream();
                for piece in stream.as_bytes().chunks(size) {
                    reply = reply.chunk(piece);
                }
                rig.fake.script(reply);
                let ask = rig.ask(Preset::Openrouter, wire)?;
                let context = format!("{wire:?}, {written}, {size} bytes a chunk");
                let reply = replied(rig.run(&ask).await).map_err(|e| format!("{context}: {e}"))?;
                assert_eq!(reply.text, "OK", "{context}");
                assert_eq!(reply.model, MODEL, "{context}");
                assert_eq!(reply.usage, used(24, 4), "{context}");
                assert_eq!(rig.said_text(), "OK", "{context}");
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_a_stream_that_reports_no_usage_gives_a_reply_with_none() -> Outcome {
    let rig = Rig::start().await?;
    let end = json!({
        "model": MODEL,
        "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }],
    });
    let stream = format!("{}data: {end}\n\ndata: [DONE]\n\n", chat_piece("OK"));
    rig.fake.script(Reply::stream().chunk(stream));
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let reply = replied(rig.run(&ask).await)?;
    assert_eq!(reply.text, "OK");
    assert_eq!(reply.usage, Usage::default());
    Ok(())
}
