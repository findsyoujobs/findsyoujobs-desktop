//! How long the search box of Discover takes to answer, on a store of 10,000 jobs.

use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::Store;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use serde_json::{Value, json};
use tempfile::TempDir;

const JOBS: usize = 10_000;
/// A job's text on the boards of the registry has 6,065 letters on average (a scan on 2026-12-26).
const WORDS_IN_A_TEXT: usize = 900;
const A_LETTER: Duration = Duration::from_millis(100);
/// Another test on the same machine may slow 1 answer.
const BEST_OF: usize = 3;
const WORDS: [&str; 24] = [
    "you",
    "build",
    "strong",
    "systems",
    "with",
    "our",
    "team",
    "and",
    "customers",
    "across",
    "product",
    "engineering",
    "streams",
    "data",
    "platform",
    "support",
    "business",
    "string",
    "partners",
    "growth",
    "stripes",
    "design",
    "kubernetes",
    "bengaluru",
];

/// The word at `at` in the text of job `number`. "Streams" is in each job, and the last 2 words of the list are
/// in 1 job of 50.
fn word(number: usize, at: usize) -> &'static str {
    let common = WORDS.len() - 2;
    match at {
        0 | 1 if number.is_multiple_of(50) => WORDS[common + at],
        2 => "streams",
        _ => WORDS[(number * 7 + at * at + at / 5) % common],
    }
}

fn job(number: usize) -> ScannedJob {
    let text: Vec<&str> = (0..WORDS_IN_A_TEXT).map(|at| word(number, at)).collect();
    ScannedJob {
        canonical_url: Some(format!("https://acme.example/{number}")),
        fingerprint: None,
        title: format!("Engineer {number}"),
        company: "Acme".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: text.join(" "),
        posted_at: Some(number as i64),
        posted_text: String::new(),
        pay: Pay::default(),
        source: "greenhouse",
        board_url: None,
        trust_flags: "[]".to_owned(),
        search_text: format!("engineer {number} acme pune"),
        role_key: None,
    }
}

#[tokio::test]
async fn each_letter_in_the_search_box_answers_in_100_ms_on_10_000_jobs()
-> Result<(), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let clock = Arc::new(Clock::start(0));
    let ctx = Ctx::new(folder.path().to_owned(), Arc::clone(&store), clock)?;
    store
        .write(|db| (0..JOBS).try_for_each(|number| jobs::insert(db, &job(number), 0).map(|_| ())))
        .await?;
    let app = Dispatcher::start(ACTIONS, || ctx)?;
    app.dispatch("places.suggest", json!({ "text": "pune" }))
        .await?;
    let mut slow = Vec::new();
    for (text, found) in [
        ("streams", 10_000),
        ("kubernetes", 200),
        ("bangalore", 200),
        ("jerusalem", 0),
        ("senior engineer pune", 0),
    ] {
        for (end, letter) in text.char_indices() {
            let typed = &text[..end + letter.len_utf8()];
            let mut took = Duration::MAX;
            let mut list = Value::Null;
            for _ in 0..BEST_OF {
                let started = Instant::now();
                list = app
                    .dispatch("jobs.list", json!({ "search": typed }))
                    .await?;
                took = took.min(started.elapsed());
            }
            println!("{typed}: {} ms", took.as_millis());
            if took > A_LETTER {
                slow.push(format!("{typed}: {} ms", took.as_millis()));
            }
            if typed == text {
                assert_eq!(list["counts"]["all"], found, "{typed}");
            }
        }
    }
    assert_eq!(slow, [""; 0]);
    Ok(())
}
