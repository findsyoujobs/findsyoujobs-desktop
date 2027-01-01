use std::error::Error;
use std::fs;
use std::io::ErrorKind;
use std::time::Duration;

use findsyoujobs_fake_llm::{FakeLlm, Reply};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::yield_now;

type Outcome = Result<(), Box<dyn Error>>;

const PATH: &str = "/chat/completions";
const ASKED: &str =
    r#"{"max_tokens":8,"messages":[{"content":"Grüße","role":"user"}],"model":"m"}"#;
const ASKED_SHA256: &str = "edc231b1bee78d10af84866e7d7fdfd4b6288c3ef6987fd120c564f452c6295d";

fn asked_in_another_order() -> String {
    r#"{ "model": "m",
         "messages": [ { "role": "user", "content": "Grüße" } ],
         "max_tokens": 8 }"#
        .to_owned()
}

fn recordings() -> Result<TempDir, Box<dyn Error>> {
    let folder = TempDir::new()?;
    let recording = json!({
        "source": "written by this test",
        "url": "https://provider.example/chat/completions",
        "request": { "model": "m", "max_tokens": 8, "messages": [{ "role": "user", "content": "Grüße" }] },
        "status": 200,
        "headers": { "content-type": "text/event-stream", "x-generation-id": "gen-1" },
        "body": ["data: 1\n\n", "data: 2\n\n"],
    });
    fs::write(folder.path().join("grüße.json"), recording.to_string())?;
    Ok(folder)
}

#[allow(
    clippy::disallowed_methods,
    reason = "a fake that never answers must fail its test and not hang it. A test that passes ends on the answer"
)]
async fn answered<T, E: Error + 'static>(
    answer: impl Future<Output = Result<T, E>>,
) -> Result<T, Box<dyn Error>> {
    Ok(tokio::time::timeout(Duration::from_secs(5), answer).await??)
}

fn address(fake: &FakeLlm) -> Result<(&str, &str), Box<dyn Error>> {
    let (_, address) = fake.url().split_once("//").ok_or("no address")?;
    Ok(address.split_once('/').ok_or("no path of its own")?)
}

async fn ask(fake: &FakeLlm, body: &str) -> Result<TcpStream, Box<dyn Error>> {
    let (_, own_path) = address(fake)?;
    ask_at(fake, &format!("/{own_path}{PATH}"), body).await
}

async fn ask_at(fake: &FakeLlm, path: &str, body: &str) -> Result<TcpStream, Box<dyn Error>> {
    let (address, _) = address(fake)?;
    let mut socket = TcpStream::connect(address).await?;
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nX-Asked-By: this test\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    socket.write_all(request.as_bytes()).await?;
    Ok(socket)
}

async fn answer(fake: &FakeLlm, body: &str) -> Result<String, Box<dyn Error>> {
    let mut answer = String::new();
    let mut socket = ask(fake, body).await?;
    answered(socket.read_to_string(&mut answer)).await?;
    Ok(answer)
}

async fn read(socket: &mut TcpStream, expected: &str) -> Outcome {
    let mut bytes = vec![0; expected.len()];
    answered(socket.read_exact(&mut bytes)).await?;
    assert_eq!(String::from_utf8(bytes)?, expected);
    Ok(())
}

#[tokio::test]
async fn r3_2_a_recorded_request_gets_its_recorded_reply_whatever_the_order_of_its_fields()
-> Outcome {
    let folder = recordings()?;
    let fake = FakeLlm::with_recordings(folder.path()).await?;
    let expected = "HTTP/1.1 200 \r\n\
        connection: close\r\n\
        transfer-encoding: chunked\r\n\
        content-type: text/event-stream\r\n\
        x-generation-id: gen-1\r\n\
        \r\n\
        9\r\ndata: 1\n\n\r\n\
        9\r\ndata: 2\n\n\r\n\
        0\r\n\r\n";
    assert_eq!(answer(&fake, ASKED).await?, expected);
    assert_eq!(answer(&fake, &asked_in_another_order()).await?, expected);
    Ok(())
}

#[tokio::test]
async fn r3_2_a_request_with_no_recording_gets_599_with_its_hash() -> Outcome {
    let fake = FakeLlm::with_recordings(TempDir::new()?.path()).await?;
    let answer = answer(&fake, ASKED).await?;
    assert!(answer.starts_with("HTTP/1.1 599 \r\n"), "{answer}");
    assert!(
        answer.contains(&format!("no recording of {ASKED_SHA256}")),
        "{answer}"
    );
    Ok(())
}

#[tokio::test]
async fn r3_2_a_request_that_is_not_json_gets_599_with_the_reason() -> Outcome {
    let fake = FakeLlm::with_recordings(TempDir::new()?.path()).await?;
    let answer = answer(&fake, "{").await?;
    assert!(answer.starts_with("HTTP/1.1 599 \r\n"), "{answer}");
    assert!(answer.contains("the request is not JSON"), "{answer}");
    Ok(())
}

#[tokio::test]
async fn r3_16_the_log_holds_every_request_in_order_with_its_path_headers_and_body() -> Outcome {
    let folder = recordings()?;
    let fake = FakeLlm::with_recordings(folder.path()).await?;
    answer(&fake, ASKED).await?;
    answer(&fake, r#"{"model":"unrecorded"}"#).await?;
    let log = fake.requests();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].path, PATH);
    assert_eq!(log[0].header("x-asked-by"), Some("this test"));
    assert_eq!(log[0].header("x-absent"), None);
    assert_eq!(
        log[0].json()?,
        serde_json::from_str::<serde_json::Value>(ASKED)?
    );
    assert_eq!(log[1].json()?, json!({ "model": "unrecorded" }));
    Ok(())
}

#[tokio::test]
async fn r3_21_scripted_replies_come_first_in_order_and_keep_each_chunk_as_written() -> Outcome {
    let folder = recordings()?;
    let fake = FakeLlm::with_recordings(folder.path()).await?;
    fake.script(
        Reply::new(429, &[("retry-after", "60")])
            .chunk("sl")
            .chunk("ow"),
    );
    fake.script(Reply::new(500, &[]));
    assert_eq!(
        answer(&fake, ASKED).await?,
        "HTTP/1.1 429 \r\nconnection: close\r\ntransfer-encoding: chunked\r\nretry-after: 60\r\n\r\n\
         2\r\nsl\r\n2\r\now\r\n0\r\n\r\n"
    );
    assert_eq!(
        answer(&fake, ASKED).await?,
        "HTTP/1.1 500 \r\nconnection: close\r\ntransfer-encoding: chunked\r\n\r\n0\r\n\r\n"
    );
    assert!(answer(&fake, ASKED).await?.starts_with("HTTP/1.1 200 "));
    Ok(())
}

#[tokio::test]
async fn r3_21_a_scripted_stream_has_status_200_and_the_type_of_a_stream_of_events() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(Reply::stream().chunk("a"));
    assert_eq!(
        answer(&fake, ASKED).await?,
        "HTTP/1.1 200 \r\nconnection: close\r\ntransfer-encoding: chunked\r\n\
         content-type: text/event-stream\r\n\r\n1\r\na\r\n0\r\n\r\n"
    );
    Ok(())
}

#[tokio::test]
async fn r3_2_a_held_reply_sends_the_rest_only_after_the_test_opens_it() -> Outcome {
    let fake = FakeLlm::start().await?;
    let (reply, reached, open) = Reply::new(200, &[]).chunk("a").hold();
    fake.script(reply.chunk("b"));
    let mut socket = ask(&fake, ASKED).await?;
    answered(reached).await?;
    read(
        &mut socket,
        "HTTP/1.1 200 \r\nconnection: close\r\ntransfer-encoding: chunked\r\n\r\n1\r\na\r\n",
    )
    .await?;
    let mut early = [0; 1];
    assert!(socket.try_read(&mut early).is_err(), "{early:?}");
    open.send(()).map_err(|()| "the fake let go of the reply")?;
    read(&mut socket, "1\r\nb\r\n0\r\n\r\n").await
}

#[tokio::test]
async fn r3_2_a_cut_reply_closes_the_connection_with_no_last_chunk() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(Reply::new(200, &[]).chunk("a").cut());
    fake.script(Reply::nothing());
    assert_eq!(
        answer(&fake, ASKED).await?,
        "HTTP/1.1 200 \r\nconnection: close\r\ntransfer-encoding: chunked\r\n\r\n1\r\na\r\n"
    );
    assert_eq!(answer(&fake, ASKED).await?, "");
    assert_eq!(fake.requests().len(), 2);
    Ok(())
}

#[tokio::test]
async fn r3_2_the_fake_sees_a_client_that_leaves_in_the_middle_of_a_reply() -> Outcome {
    let fake = FakeLlm::start().await?;
    let (reply, reached, _open) = Reply::new(200, &[]).chunk("a").hold();
    fake.script(reply);
    let socket = ask(&fake, ASKED).await?;
    answered(reached).await?;
    assert_eq!(fake.clients_left(), 0);
    drop(socket);
    answered(fake.until_a_client_left()).await?;
    assert_eq!(fake.clients_left(), 1);
    Ok(())
}

#[tokio::test]
async fn r3_2_a_dropped_fake_listens_no_more() -> Outcome {
    let fake = FakeLlm::start().await?;
    let address = address(&fake)?.0.to_owned();
    TcpStream::connect(&address).await?;
    drop(fake);
    yield_now().await;
    let refused = TcpStream::connect(&address).await.map_err(|e| e.kind());
    assert_eq!(refused.err(), Some(ErrorKind::ConnectionRefused));
    Ok(())
}

#[tokio::test]
async fn r3_2_a_request_of_another_program_gets_no_scripted_reply_and_does_not_count() -> Outcome {
    let fake = FakeLlm::start().await?;
    fake.script(Reply::new(200, &[]).chunk("for the app"));
    let mut refused = String::new();
    let mut other = ask_at(&fake, "/mcp", ASKED).await?;
    answered(other.read_to_string(&mut refused)).await?;
    assert!(refused.starts_with("HTTP/1.1 404 "), "{refused}");
    assert!(fake.requests().is_empty());

    let reply = answer(&fake, ASKED).await?;
    assert!(reply.contains("for the app"), "{reply}");
    let paths = fake.requests().into_iter().map(|request| request.path);
    assert_eq!(paths.collect::<Vec<_>>(), [PATH]);
    Ok(())
}
