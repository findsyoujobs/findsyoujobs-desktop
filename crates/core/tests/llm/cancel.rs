use std::pin::pin;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::Usage;
use findsyoujobs_fake_llm::Reply;
use tokio_util::sync::CancellationToken;

use crate::rig::{
    Ask, Outcome, Preset, Rig, Wire, beside, events, failed, go_on, message_piece, message_start,
    replied, soon, text, the_call_looks, used,
};

/// How often a cancel meets the last event of a reply. A call that picks 1 of the 2 by chance
/// answers with the event in half of the meetings.
const MEETINGS: usize = 64;

/// The connection reads a chunk that the fake sent within 2 turns of the runtime.
const TURNS: usize = 20;

#[tokio::test]
async fn r3_2_a_call_cancelled_before_it_starts_does_nothing() -> Outcome {
    let rig = Rig::start().await?;
    rig.cancel.cancel();
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::Cancelled);
    assert_eq!(rig.fake.requests().len(), 0);

    let fails_at_once = Ask {
        key: Some("no header carries\nthis".to_owned()),
        ..ask
    };
    let failure = failed(rig.run(&fails_at_once).await)?;
    assert_eq!(failure.error.code(), ErrorCode::Cancelled, "{failure:?}");
    Ok(())
}

#[tokio::test]
async fn r3_2_a_cancel_before_the_first_byte_ends_the_call_and_closes_the_connection() -> Outcome {
    for reply in [Reply::nothing(), Reply::stream()] {
        let rig = Rig::start().await?;
        let (reply, reached, open) = reply.hold();
        rig.fake.script(reply);
        let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
        let steps = async {
            reached.await?;
            rig.cancel.cancel();
            the_call_looks().await;
            go_on(open)
        };
        let failure = failed(beside(rig.run(&ask), steps).await?)?;
        assert_eq!(failure.error.code(), ErrorCode::Cancelled);
        assert_eq!(failure.usage, Usage::default());
        soon(rig.fake.until_a_client_left()).await??;
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_a_cancel_in_the_middle_of_a_stream_keeps_its_usage_and_closes_the_connection()
-> Outcome {
    let rig = Rig::start().await?;
    let (reply, _reached, open) = Reply::stream()
        .chunk(message_start() + &message_piece("One "))
        .hold();
    rig.fake.script(reply);
    let ask = rig.ask(Preset::Anthropic, Wire::Messages)?;
    let first = text("One ");
    let steps = async {
        rig.until_said(&first).await?;
        rig.cancel.cancel();
        the_call_looks().await;
        go_on(open)
    };
    let failure = failed(beside(rig.run(&ask), steps).await?)?;
    assert_eq!(failure.error.code(), ErrorCode::Cancelled);
    assert_eq!(failure.usage, used(24, 1));
    soon(rig.fake.until_a_client_left()).await??;
    Ok(())
}

#[tokio::test]
async fn r3_2_a_cancel_that_meets_the_last_event_ends_the_call_as_cancelled() -> Outcome {
    let mut rig = Rig::start().await?;
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let stream = events(Wire::Chat, &["OK"]);
    let first = text("OK");
    for _ in 0..MEETINGS {
        rig.cancel = CancellationToken::new();
        let (reply, _reached, open) = Reply::stream().chunk(&stream[0]).hold();
        let (reply, sent, _open) = reply.chunk(stream[1..].concat()).hold();
        rig.fake.script(reply);
        let mut call = pin!(rig.run(&ask));
        tokio::select! {
            biased;
            _ = &mut call => return Err("the call ended before its last event".into()),
            said = rig.until_said(&first) => said?,
        }
        go_on(open)?;
        soon(sent).await??;
        for _ in 0..TURNS {
            tokio::task::yield_now().await;
        }
        rig.cancel.cancel();
        let failure = failed(soon(&mut call).await?)?;
        assert_eq!(failure.error.code(), ErrorCode::Cancelled);
    }
    Ok(())
}

#[tokio::test]
async fn r3_2_a_cancel_after_the_reply_leaves_it_and_ends_the_next_call_before_a_request() -> Outcome
{
    let rig = Rig::start().await?;
    rig.fake
        .script(Reply::stream().chunk(events(Wire::Chat, &["OK"]).concat()));
    let ask = rig.ask(Preset::Openrouter, Wire::Chat)?;
    let reply = replied(rig.run(&ask).await)?;
    rig.cancel.cancel();
    assert_eq!(reply.text, "OK");
    let failure = failed(rig.run(&ask).await)?;
    assert_eq!(failure.error.code(), ErrorCode::Cancelled);
    assert_eq!(rig.fake.requests().len(), 1);
    Ok(())
}
