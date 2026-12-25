use std::io::Write;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_sources::http::{Agent, Http, Network, SourceError};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc2822;
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::server::{Answer, Server, ok, redirect, reply};
use crate::{Checked, within};

const CAP: usize = 20 * 1024 * 1024;

fn not_public(host: &str) -> SourceError {
    SourceError::NotPublic {
        host: host.to_string(),
    }
}

async fn refusal<T>(read: impl Future<Output = Result<T, SourceError>>) -> Option<SourceError> {
    let read = within(Duration::from_secs(5), read).await;
    read.map_or(
        Some(SourceError::Timeout {
            url: "a refusal".to_string(),
        }),
        Result::err,
    )
}

fn zipped(body: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(body)?;
    encoder.finish()
}

#[tokio::test]
async fn an_api_read_names_the_app_and_its_version() -> Checked {
    let server = Server::plain(|_| ok("[]")).await?;
    let reply = server
        .http()?
        .get("http://api.example/jobs?limit=2", Agent::App)
        .await?;
    assert_eq!(
        (reply.url.as_str(), reply.body.as_str()),
        ("http://api.example/jobs?limit=2", "[]")
    );
    let seen = server.seen();
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str()),
        ("GET", "/jobs?limit=2")
    );
    assert_eq!(
        seen[0].headers["user-agent"],
        format!("findsyoujobs/{}", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(seen[0].headers["accept-encoding"], "gzip");
    Ok(())
}

#[tokio::test]
async fn a_search_read_sends_what_a_browser_sends() -> Checked {
    let server = Server::plain(|_| ok("<html>")).await?;
    server
        .http()?
        .get("http://search.example/", Agent::Browser)
        .await?;
    let headers = &server.seen()[0].headers;
    assert!(
        headers["user-agent"].starts_with("Mozilla/5.0 ("),
        "{}",
        headers["user-agent"]
    );
    assert!(
        headers["user-agent"].contains("Chrome/"),
        "{}",
        headers["user-agent"]
    );
    assert!(
        headers["accept"].starts_with("text/html,"),
        "{}",
        headers["accept"]
    );
    assert_eq!(headers["accept-language"], "en-US,en;q=0.9");
    Ok(())
}

#[tokio::test]
async fn a_post_sends_its_json() -> Checked {
    let server = Server::plain(|_| ok("{}")).await?;
    server
        .http()?
        .post_json("http://api.example/jobs", &json!({"offset": 20}))
        .await?;
    let seen = server.seen();
    assert_eq!(
        (seen[0].method.as_str(), seen[0].body.as_str()),
        ("POST", r#"{"offset":20}"#)
    );
    assert_eq!(seen[0].headers["content-type"], "application/json");
    assert_eq!(
        seen[0].headers["user-agent"],
        format!("findsyoujobs/{}", env!("CARGO_PKG_VERSION"))
    );
    Ok(())
}

#[tokio::test]
async fn https_works_with_a_trusted_certificate_and_fails_with_an_unknown_one() -> Checked {
    let server = Server::tls(&["api.example"], |_| ok("[]")).await?;
    assert_eq!(
        server
            .http()?
            .get("https://api.example/", Agent::App)
            .await?
            .body,
        "[]"
    );
    let stranger = Http::with(Network {
        roots: Vec::new(),
        ..server.network()
    })?;
    let refused = stranger.get("https://api.example/", Agent::App).await;
    assert!(
        matches!(&refused, Err(SourceError::Unreachable { .. })),
        "{refused:?}"
    );
    assert_eq!(server.paths(), ["/"]);
    Ok(())
}

#[tokio::test]
async fn no_first_request_reaches_a_private_address() -> Checked {
    let trap = TcpListener::bind("127.0.0.1:0").await?;
    let port = trap.local_addr()?.port();
    let http = Http::new()?;
    for (url, host) in [
        (format!("http://127.0.0.1:{port}/"), "127.0.0.1"),
        (format!("http://2130706433:{port}/"), "127.0.0.1"),
        (format!("http://localhost:{port}/"), "localhost"),
        (format!("http://[::1]:{port}/"), "::1"),
        (
            format!("http://[::ffff:127.0.0.1]:{port}/"),
            "::ffff:127.0.0.1",
        ),
        (format!("http://0.0.0.0:{port}/"), "0.0.0.0"),
        ("http://10.0.0.5/".to_string(), "10.0.0.5"),
        (
            "http://169.254.169.254/latest/meta-data/".to_string(),
            "169.254.169.254",
        ),
        ("http://printer.local/".to_string(), "printer.local"),
        ("http://PRINTER.LOCAL./".to_string(), "printer.local."),
    ] {
        assert_eq!(
            refusal(http.get(&url, Agent::App)).await,
            Some(not_public(host)),
            "{url}"
        );
        assert_eq!(
            refusal(http.post_json(&url, &json!({}))).await,
            Some(not_public(host)),
            "{url}"
        );
    }
    let reached = tokio::select! {
        biased;
        _ = trap.accept() => true,
        () = std::future::ready(()) => false,
    };
    assert!(!reached, "a request reached this computer");
    Ok(())
}

#[tokio::test]
async fn a_name_with_a_private_address_is_refused() -> Checked {
    let server = Server::plain(|_| ok("[]")).await?;
    let http = server.http()?;
    for host in ["inside.example", "half.example"] {
        assert_eq!(
            refusal(http.get(&format!("http://{host}/"), Agent::App)).await,
            Some(not_public(host))
        );
    }
    assert_eq!(server.connections(), 0);
    Ok(())
}

#[tokio::test]
async fn a_proxy_setting_does_not_carry_a_request_past_the_address_check() -> Checked {
    let proxy = Server::plain(|_| ok("[]")).await?;
    let address = format!("http://{}", proxy.address);
    let child = tokio::task::spawn_blocking(move || {
        std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "http::a_name_with_a_private_address_is_refused"])
            .envs([
                ("HTTP_PROXY", &address),
                ("http_proxy", &address),
                ("ALL_PROXY", &address),
            ])
            .output()
    })
    .await??;
    let printed = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success() && printed.contains("1 passed"),
        "{printed}"
    );
    assert_eq!(proxy.connections(), 0);
    Ok(())
}

#[tokio::test]
async fn no_redirect_reaches_a_private_address() -> Checked {
    let trap = TcpListener::bind("127.0.0.1:0").await?;
    let port = trap.local_addr()?.port();
    for (target, host) in [
        (format!("http://127.0.0.1:{port}/"), "127.0.0.1"),
        (format!("http://[::1]:{port}/"), "::1"),
        (
            "http://169.254.169.254/latest/meta-data/".to_string(),
            "169.254.169.254",
        ),
        ("http://192.168.1.1/".to_string(), "192.168.1.1"),
        ("//10.1.2.3/".to_string(), "10.1.2.3"),
        ("http://printer.local/".to_string(), "printer.local"),
        ("http://inside.example/".to_string(), "inside.example"),
    ] {
        let to = target.clone();
        let server = Server::plain(move |_| redirect(&to)).await?;
        let http = server.http()?;
        let refused = refusal(http.get("http://board.example/job", Agent::App)).await;
        assert_eq!(refused, Some(not_public(host)), "{target}");
        assert_eq!(server.paths(), ["/job"], "{target}");
    }
    let reached = tokio::select! {
        biased;
        _ = trap.accept() => true,
        () = std::future::ready(()) => false,
    };
    assert!(!reached, "a redirect reached this computer");
    Ok(())
}

#[tokio::test]
async fn a_read_follows_5_redirects_and_refuses_the_6th() -> Checked {
    let server =
        Server::plain(
            |request| match request.path.trim_start_matches('/').parse::<u8>() {
                Ok(0) => ok("arrived"),
                Ok(left) => redirect(&format!("/{}", left - 1)),
                Err(_) => redirect("/loop"),
            },
        )
        .await?;
    let http = server.http()?;
    let reply = http.get("http://board.example/5", Agent::App).await?;
    assert_eq!(
        (reply.url.as_str(), reply.body.as_str()),
        ("http://board.example/0", "arrived")
    );
    for start in ["http://board.example/6", "http://board.example/loop"] {
        let refused = http.get(start, Agent::App).await;
        assert_eq!(
            refused.err(),
            Some(SourceError::TooManyRedirects {
                url: start.to_string()
            })
        );
    }
    assert_eq!(
        server
            .paths()
            .iter()
            .filter(|path| *path == "/loop")
            .count(),
        6
    );
    Ok(())
}

#[tokio::test]
async fn only_a_web_address_is_read() -> Checked {
    let server = Server::plain(|_| redirect("ftp://files.example/jobs")).await?;
    let http = server.http()?;
    for url in [
        "",
        "jobs",
        "file:///etc/passwd",
        "ftp://files.example/jobs",
        "http://",
        "http://board.example/",
    ] {
        let refused = http.get(url, Agent::App).await;
        assert!(
            matches!(&refused, Err(SourceError::BadUrl { .. })),
            "{url}: {refused:?}"
        );
    }
    assert_eq!(server.connections(), 1);
    Ok(())
}

#[tokio::test]
async fn a_link_that_carries_a_login_is_never_requested() -> Checked {
    let server = Server::plain(|request| match request.path.as_str() {
        "/moved" => redirect("http://user:secret@board.example/job"),
        _ => ok("[]"),
    })
    .await?;
    let http = server.http()?;
    for url in [
        "http://user:secret@board.example/job",
        "http://user@board.example/job",
        "http://:secret@board.example/job",
        "http://board.example/moved",
    ] {
        let refused = http.get(url, Agent::App).await;
        assert!(
            matches!(&refused, Err(SourceError::BadUrl { .. })),
            "{url}: {refused:?}"
        );
    }
    assert_eq!(server.paths(), ["/moved"]);
    Ok(())
}

#[tokio::test]
async fn a_body_stops_at_20_mb() -> Checked {
    let server = Server::plain(|request| {
        let extra = usize::from(request.path == "/over");
        reply(200, &[], &vec![b'x'; CAP + extra])
    })
    .await?;
    let http = server.http()?;
    assert_eq!(
        http.get("http://board.example/at", Agent::App)
            .await?
            .body
            .len(),
        CAP
    );
    let url = "http://board.example/over";
    assert_eq!(
        http.get(url, Agent::App).await.err(),
        Some(SourceError::TooLarge {
            url: url.to_string()
        })
    );
    Ok(())
}

#[tokio::test]
async fn a_small_file_that_unpacks_past_20_mb_is_refused() -> Checked {
    let bomb = zipped(&vec![b' '; CAP * 4])?;
    assert!(bomb.len() < CAP / 40, "{}", bomb.len());
    let small = zipped("[\"Köln\"]".as_bytes())?;
    let server = Server::plain(move |request| {
        let body = if request.path == "/bomb" {
            &bomb
        } else {
            &small
        };
        reply(200, &[("content-encoding", "gzip")], body)
    })
    .await?;
    let http = server.http()?;
    assert_eq!(
        http.get("http://board.example/", Agent::App).await?.body,
        "[\"Köln\"]"
    );
    let url = "http://board.example/bomb";
    assert_eq!(
        http.get(url, Agent::App).await.err(),
        Some(SourceError::TooLarge {
            url: url.to_string()
        })
    );
    Ok(())
}

#[tokio::test]
async fn a_server_that_goes_quiet_costs_20_seconds() -> Checked {
    for sent in [
        "",
        "HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n[{\"title\":",
    ] {
        let quiet = Arc::new(Notify::new());
        let signal = quiet.clone();
        let server =
            Server::plain(move |_| Answer::Stuck(sent.as_bytes().to_vec(), signal.clone())).await?;
        let http = server.http()?;
        let url = "http://board.example/";
        let started = Instant::now();
        let mut read = pin!(http.get(url, Agent::App));
        tokio::select! {
            early = &mut read => return Err(format!("the read ended early: {early:?}").into()),
            () = quiet.notified() => tokio::time::pause(),
        }
        let result = read.await;
        let waited = started.elapsed();
        tokio::time::resume();
        assert_eq!(
            result.err(),
            Some(SourceError::Timeout {
                url: url.to_string()
            })
        );
        assert!((20..25).contains(&waited.as_secs()), "{waited:?}");
    }
    Ok(())
}

async fn cools_for(retry_after: Option<String>) -> Result<Duration, Box<dyn std::error::Error>> {
    let server = Server::plain(move |request| match (request.host.as_str(), &retry_after) {
        ("other.example", _) => ok("[]"),
        (_, Some(value)) => reply(429, &[("retry-after", value)], b"slow down"),
        (_, None) => reply(429, &[], b"slow down"),
    })
    .await?;
    let http = server.http()?;
    let limited = http.get("http://busy.example/a", Agent::App).await;
    let Err(SourceError::RateLimited { host, retry_after }) = limited else {
        return Err(format!("not rate limited: {limited:?}").into());
    };
    assert_eq!(host, "busy.example");
    assert_eq!(
        http.get("http://other.example/", Agent::App).await?.body,
        "[]"
    );
    assert_eq!(server.connections(), 2);
    tokio::time::pause();
    tokio::time::advance(retry_after.saturating_sub(Duration::from_secs(1))).await;
    if !retry_after.is_zero() {
        let skipped = http.get("http://busy.example/b", Agent::App).await;
        let Err(SourceError::CoolingDown { host, left }) = skipped else {
            return Err(format!("not cooling: {skipped:?}").into());
        };
        assert_eq!(host, "busy.example");
        assert!(
            left <= Duration::from_secs(1) && !left.is_zero(),
            "{left:?}"
        );
        assert_eq!(server.connections(), 2);
    }
    tokio::time::advance(Duration::from_secs(1)).await;
    tokio::time::resume();
    let again = http.get("http://busy.example/c", Agent::App).await;
    assert!(
        matches!(&again, Err(SourceError::RateLimited { .. })),
        "{again:?}"
    );
    Ok(retry_after)
}

#[tokio::test]
async fn a_429_cools_its_host_for_as_long_as_it_asks_up_to_15_minutes() -> Checked {
    let soon = (OffsetDateTime::now_utc() + time::Duration::seconds(300)).format(&Rfc2822)?;
    let dated = cools_for(Some(soon)).await?.as_secs();
    assert!((298..=300).contains(&dated), "{dated}");
    for (asked, seconds) in [
        (None, 60),
        (Some("120"), 120),
        (Some(" 7 "), 7),
        (Some("0"), 0),
        (Some("99999"), 900),
        (Some("99999999999999999999999999"), 900),
        (Some("Wed, 21 Oct 2015 07:28:00 GMT"), 60),
        (Some("Wed, 21 Oct 2099 07:28:00 GMT"), 900),
        (Some("-5"), 60),
        (Some("soon"), 60),
        (Some(""), 60),
    ] {
        assert_eq!(
            cools_for(asked.map(str::to_string)).await?.as_secs(),
            seconds,
            "{asked:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_redirect_does_not_reach_a_cooling_host() -> Checked {
    let server = Server::plain(|request| match request.host.as_str() {
        "busy.example" => reply(429, &[], b""),
        _ => redirect("http://busy.example/job"),
    })
    .await?;
    let http = server.http()?;
    let first = http.get("http://board.example/", Agent::App).await;
    assert!(
        matches!(&first, Err(SourceError::RateLimited { host, .. }) if host == "busy.example"),
        "{first:?}"
    );
    let second = http.get("http://board.example/", Agent::App).await;
    assert!(
        matches!(&second, Err(SourceError::CoolingDown { host, .. }) if host == "busy.example"),
        "{second:?}"
    );
    assert_eq!(server.connections(), 3);
    Ok(())
}

#[tokio::test]
async fn a_later_short_cool_down_does_not_cut_a_longer_one() -> Checked {
    let released = Arc::new(Notify::new());
    let arrived = Arc::new(Notify::new());
    let (gate, bell) = (released.clone(), arrived.clone());
    let server = Server::plain(move |request| {
        if request.path != "/short" {
            return reply(429, &[("retry-after", "600")], b"");
        }
        bell.notify_one();
        Answer::After(
            gate.clone(),
            b"HTTP/1.1 429 Slow\r\nretry-after: 1\r\ncontent-length: 0\r\n\r\n".to_vec(),
        )
    })
    .await?;
    let http = server.http()?;
    let mut short = pin!(http.get("http://busy.example/short", Agent::App));
    tokio::select! {
        early = &mut short => return Err(format!("the read ended early: {early:?}").into()),
        () = arrived.notified() => {}
    }
    let long = http.get("http://busy.example/long", Agent::App).await;
    released.notify_one();
    let short = short.await;
    assert!(
        matches!(&short, Err(SourceError::RateLimited { .. })),
        "{short:?}"
    );
    assert!(
        matches!(&long, Err(SourceError::RateLimited { .. })),
        "{long:?}"
    );
    let skipped = http.get("http://busy.example/again", Agent::App).await;
    assert!(
        matches!(&skipped, Err(SourceError::CoolingDown { left, .. }) if left.as_secs() > 500),
        "{skipped:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_refusal_and_a_broken_server_keep_their_status() -> Checked {
    let server = Server::plain(|request| {
        let status = request.path.trim_start_matches('/').parse().unwrap_or(599);
        reply(status, &[], b"<h1>No</h1>")
    })
    .await?;
    let http = server.http()?;
    for status in [302, 304, 403, 404, 410, 500, 503] {
        let url = format!("http://board.example/{status}");
        assert_eq!(
            http.get(&url, Agent::App).await.err(),
            Some(SourceError::Status { url, status })
        );
    }
    Ok(())
}

#[tokio::test]
async fn bytes_that_are_not_utf_8_are_refused() -> Checked {
    let server = Server::plain(|_| reply(200, &[], b"[\"caf\xe9\"]")).await?;
    let url = "http://board.example/";
    let refused = server.http()?.get(url, Agent::App).await;
    assert_eq!(
        refused.err(),
        Some(SourceError::NotText {
            url: url.to_string()
        })
    );
    Ok(())
}

#[tokio::test]
async fn a_broken_connection_says_what_broke() -> Checked {
    let server = Server::plain(|request| match request.path.as_str() {
        "/short" => Answer::Whole(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\n[".to_vec()),
        "/packed" => reply(200, &[("content-encoding", "gzip")], b"not gzip"),
        _ => Answer::Whole(b"nonsense\r\n\r\n".to_vec()),
    })
    .await?;
    let http = server.http()?;
    let mut reasons = Vec::new();
    for url in [
        "http://missing.example/",
        "http://empty.example/",
        "http://board.example/short",
        "http://board.example/packed",
        "http://board.example/nonsense",
    ] {
        match http.get(url, Agent::App).await {
            Err(SourceError::Unreachable { url: named, reason }) => {
                assert_eq!(named, url);
                reasons.push(reason);
            }
            other => return Err(format!("{url}: {other:?}").into()),
        }
    }
    assert!(reasons[0].contains("no such name"), "{reasons:?}");
    reasons.sort();
    reasons.dedup();
    assert_eq!(reasons.len(), 5, "{reasons:?}");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_page_pause_lasts_between_300_and_900_ms_and_varies() -> Checked {
    let http = Http::new()?;
    let mut pauses = Vec::new();
    for _ in 0..200 {
        let started = Instant::now();
        http.page_pause().await;
        pauses.push(started.elapsed().as_millis());
    }
    let (least, most) = (pauses.iter().min(), pauses.iter().max());
    assert!(
        pauses.iter().all(|pause| (300..=901).contains(pause)),
        "{least:?} to {most:?}"
    );
    assert!(
        least < Some(&450) && most > Some(&750),
        "{least:?} to {most:?}"
    );
    Ok(())
}

#[test]
fn each_failure_reads_as_a_sentence_a_person_understands() {
    let url = "https://board.example/".to_string();
    let host = "board.example".to_string();
    for (error, says) in [
        (
            SourceError::BadUrl {
                url: "x".to_string(),
                reason: "no scheme".to_string(),
            },
            "x is not a web address: no scheme",
        ),
        (
            SourceError::NotPublic { host: host.clone() },
            "board.example is not on the public internet",
        ),
        (
            SourceError::TooManyRedirects { url: url.clone() },
            "https://board.example/ redirected more than 5 times",
        ),
        (
            SourceError::Timeout { url: url.clone() },
            "https://board.example/ took longer than 20 seconds",
        ),
        (
            SourceError::Unreachable {
                url: url.clone(),
                reason: "refused".to_string(),
            },
            "https://board.example/ could not be read: refused",
        ),
        (
            SourceError::TooLarge { url: url.clone() },
            "https://board.example/ sent more than 20 MB",
        ),
        (
            SourceError::NotText { url: url.clone() },
            "https://board.example/ sent bytes that are not UTF-8 text",
        ),
        (
            SourceError::NoneReadable {
                url: url.clone(),
                listed: 7,
                reason: "missing field `title`".to_string(),
            },
            "https://board.example/ listed 7 jobs and the app can read none of them: missing field `title`",
        ),
        (
            SourceError::RateLimited {
                host: host.clone(),
                retry_after: Duration::from_secs(60),
            },
            "board.example asked for a pause of 60 seconds",
        ),
        (
            SourceError::CoolingDown {
                host,
                left: Duration::from_millis(59_100),
            },
            "board.example was skipped: its pause lasts 60 more seconds",
        ),
        (
            SourceError::Status { url, status: 403 },
            "https://board.example/ answered with status 403",
        ),
    ] {
        assert_eq!(error.to_string(), says);
    }
}
