use std::time::Duration;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_fake_llm::Reply;

use crate::rig::{
    Outcome, Preset, Rig, Wire, beside, chat_piece, events, failed, go_on, replied, text,
    the_call_looks, used,
};

const TICK: Duration = Duration::from_millis(1);
const FIRST_BYTE: Duration = Duration::from_secs(300);
const IDLE: Duration = Duration::from_secs(60);
const NIGHT: Duration = Duration::from_hours(10);

/// No event says when the client has read a part of an error reply or of a keep-alive, so those
/// tests let the client look this many times. The last look comes long after the client read what
/// the fake sent.
const LOOKS: usize = 1_000;

/// More than the 2 sockets of a connection hold between them on macOS and Linux, so the server
/// finishes writing it only after the client has read a part of it. Windows holds all of it.
const LONG_KEEP_ALIVE: usize = 16 * 1024 * 1024;

#[tokio::test]
async fn r3_2_the_first_byte_may_take_300_s_and_no_longer() -> Outcome {
    let answer = events(Wire::Chat, &["OK"]).concat();
    for headers_come_first in [true, false] {
        for (span, in_time) in [(FIRST_BYTE - TICK, true), (FIRST_BYTE, false)] {
            let rig = Rig::start().await?;
            let (reply, reached, open) = if headers_come_first {
                let (reply, reached, open) = Reply::stream().hold();
                (reply.chunk(&answer), reached, open)
            } else {
                let (reply, reached, open) = Reply::nothing().hold();
                (reply.stream_head().chunk(&answer), reached, open)
            };
            rig.fake.script(reply);
            let ask = rig.ask(Preset::Openai, Wire::Chat)?;
            let steps = async {
                reached.await?;
                rig.seam.run(span);
                the_call_looks().await;
                go_on(open)
            };
            let outcome = beside(rig.run(&ask), steps).await?;
            let context = format!("{span:?}, headers first: {headers_come_first}");
            if in_time {
                assert_eq!(replied(outcome)?.text, "OK", "{context}");
            } else {
                let failure = failed(outcome).map_err(|error| format!("{error}: {context}"))?;
                assert_eq!(failure.error.code(), ErrorCode::Timeout, "{context}");
                assert!(failure.error.detail().contains("first byte"), "{failure:?}");
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_each_later_byte_may_take_60_s_and_no_longer() -> Outcome {
    for (span, in_time) in [(IDLE - TICK, true), (IDLE, false)] {
        let rig = Rig::start().await?;
        let stream = events(Wire::Messages, &["One ", "two ", "three"]);
        let (reply, _reached, open) = Reply::stream().chunk(stream[..2].concat()).hold();
        let (reply, _reached_again, open_again) = reply.chunk(&stream[2]).hold();
        rig.fake.script(reply.chunk(stream[3..].concat()));
        let ask = rig.ask(Preset::Anthropic, Wire::Messages)?;
        let (first, second) = (text("One "), text("two "));
        let steps = async {
            rig.until_said(&first).await?;
            rig.seam.run(IDLE - TICK);
            the_call_looks().await;
            go_on(open)?;
            rig.until_said(&second).await?;
            rig.seam.run(span);
            the_call_looks().await;
            go_on(open_again)
        };
        let outcome = beside(rig.run(&ask), steps).await?;
        if in_time {
            assert_eq!(replied(outcome)?.text, "One two three");
        } else {
            let failure = failed(outcome)?;
            assert_eq!(failure.error.code(), ErrorCode::Timeout);
            assert!(failure.error.detail().contains("silent"), "{failure:?}");
            assert_eq!(failure.usage, used(24, 1));
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_a_keep_alive_starts_the_wait_for_the_next_byte_again() -> Outcome {
    let rig = Rig::start().await?;
    let (reply, _reached, open) = Reply::stream().chunk(chat_piece("One ")).hold();
    let keep_alive = format!(": {}\n\n", "x".repeat(LONG_KEEP_ALIVE));
    let (reply, written, open_again) = reply.chunk(keep_alive).hold();
    rig.fake
        .script(reply.chunk(events(Wire::Chat, &["two"]).concat()));
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let first = text("One ");
    let steps = async {
        rig.until_said(&first).await?;
        rig.seam.run(IDLE - TICK);
        go_on(open)?;
        written.await?;
        for _ in 0..LOOKS {
            the_call_looks().await;
        }
        rig.seam.run(IDLE - TICK);
        the_call_looks().await;
        go_on(open_again)
    };
    let outcome = beside(rig.run(&ask), steps).await?;
    assert_eq!(replied(outcome)?.text, "One two");
    Ok(())
}

#[tokio::test]
async fn r3_2_an_error_reply_that_stops_in_the_middle_times_out() -> Outcome {
    let rig = Rig::start().await?;
    let (reply, reached, open) = Reply::new(500, &[]).chunk("{\"error\":").hold();
    rig.fake.script(reply);
    let ask = rig.ask(Preset::Openai, Wire::Chat)?;
    let steps = async {
        reached.await?;
        for _ in 0..LOOKS {
            rig.seam.run(FIRST_BYTE);
            the_call_looks().await;
        }
        go_on(open)
    };
    let failure = failed(beside(rig.run(&ask), steps).await?)?;
    assert_eq!(failure.error.code(), ErrorCode::Timeout);
    Ok(())
}

#[tokio::test]
async fn r3_2_a_deadline_that_passes_while_the_computer_sleeps_starts_again_at_the_wake() -> Outcome
{
    for (first_piece, limit) in [(None, FIRST_BYTE), (Some(text("One ")), IDLE)] {
        for answers in [true, false] {
            let rig = Rig::start().await?;
            let mut reply = Reply::stream();
            if first_piece.is_some() {
                reply = reply.chunk(chat_piece("One "));
            }
            let (reply, reached, open) = reply.hold();
            rig.fake
                .script(reply.chunk(events(Wire::Chat, &["two"]).concat()));
            let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
            let steps = async {
                reached.await?;
                if let Some(piece) = &first_piece {
                    rig.until_said(piece).await?;
                }
                rig.seam.sleep(NIGHT);
                rig.seam.run(limit);
                the_call_looks().await;
                if !answers {
                    rig.seam.run(limit);
                    the_call_looks().await;
                }
                go_on(open)
            };
            let outcome = beside(rig.run(&ask), steps).await?;
            let context = format!("{limit:?}, answers: {answers}");
            if answers {
                assert!(replied(outcome)?.text.ends_with("two"), "{context}");
            } else {
                let failure = failed(outcome).map_err(|error| format!("{error}: {context}"))?;
                assert_eq!(failure.error.code(), ErrorCode::Timeout, "{context}");
            }
        }
    }
    Ok(())
}
