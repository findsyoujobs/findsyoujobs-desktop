//! What the search box of Discover reads for each letter, and how long it takes. The time depends on the machine,
//! so the tests print it and never judge it. `FINDSYOUJOBS_SEARCH_JOBS=10000 cargo test -p findsyoujobs-core
//! --test search_speed -- --nocapture` shows it on a store of 10,000 jobs, which takes minutes to fill.

use std::collections::BTreeSet;
use std::env::{self, VarError};
use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::{Connection, STATEMENTS, Store, StoreError};
use serde_json::{Value, json};
use tempfile::TempDir;

const JOBS: &str = "FINDSYOUJOBS_SEARCH_JOBS";
const ENOUGH_TO_COUNT: usize = 500;
/// A job's text on the boards of the registry has 6,065 letters on average (a scan on 2026-12-26).
const LETTERS_IN_A_TEXT: usize = 6_065;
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

const GERMAN: [&str; 8] = [" für ", " ", " Größe, ", " ", " über ", " ", " und ", " "];
const JAPANESE: [&str; 8] = [
    "の実践",
    "を開発",
    "と設計",
    "で勤務",
    "、東京",
    "は経験",
    "が必要",
    "に興味",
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

/// A job whose text has 1 of `between` after each word, in turn.
fn job(number: usize, between: &[&str]) -> ScannedJob {
    let mut text = String::new();
    for at in 0.. {
        if text.chars().count() >= LETTERS_IN_A_TEXT {
            break;
        }
        text.extend([word(number, at), between[at % between.len()]]);
    }
    ScannedJob {
        canonical_url: Some(format!("https://acme.example/{number}")),
        fingerprint: None,
        title: format!("Engineer {number}"),
        company: "Acme".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: text,
        posted_at: Some(number as i64),
        posted_text: String::new(),
        pay: Pay::default(),
        source: "greenhouse",
        board_url: None,
        job_types: "[]".to_owned(),
        trust_flags: "[]".to_owned(),
        search_text: format!("engineer {number} acme pune"),
        role_key: None,
    }
}

/// How many jobs of the store a text finds.
#[derive(Clone, Copy)]
enum Found {
    Each,
    OneIn50,
    None,
}

/// Types each text into the search box and prints the time of each letter.
async fn type_in(
    between: &'static [&'static str],
    texts: &[(&str, Found)],
) -> Result<(), Box<dyn Error>> {
    let jobs = match env::var(JOBS) {
        Ok(jobs) => jobs.parse()?,
        Err(VarError::NotPresent) => ENOUGH_TO_COUNT,
        Err(error) => return Err(error.into()),
    };
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let clock = Arc::new(Clock::start(0));
    let ctx = Ctx::new(folder.path().to_owned(), Arc::clone(&store), clock)?;
    store
        .write(move |db| {
            (0..jobs).try_for_each(|number| jobs::insert(db, &job(number, between), 0).map(|_| ()))
        })
        .await?;
    let app = Dispatcher::start(ACTIONS, || ctx)?;
    app.dispatch("places.suggest", json!({ "text": "pune" }))
        .await?;
    for (text, found) in texts {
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
            if typed == *text {
                let found = match found {
                    Found::Each => jobs,
                    Found::OneIn50 => jobs.div_ceil(50),
                    Found::None => 0,
                };
                assert_eq!(list["counts"]["all"], found, "{typed}");
            }
        }
    }
    Ok(())
}

/// The columns that a statement reads from the rows of `jobs`, by SQLite's own program for it. A column that
/// an index holds is not one of them.
fn columns_read(db: &Connection, statement: &str) -> Result<BTreeSet<i64>, StoreError> {
    let jobs = "SELECT rootpage FROM sqlite_schema WHERE name = 'jobs'";
    let jobs: i64 = db.query_row(jobs, [], |row| row.get(0))?;
    let mut program = db.prepare(&format!("EXPLAIN {statement}"))?;
    let mut steps = program.raw_query();
    let (mut rows_of_jobs, mut read) = (BTreeSet::new(), BTreeSet::new());
    while let Some(step) = steps.next()? {
        let (name, cursor, second): (String, i64, i64) = (step.get(1)?, step.get(2)?, step.get(3)?);
        match &*name {
            "OpenRead" if second == jobs => {
                rows_of_jobs.insert(cursor);
            }
            "Column" => {
                read.insert((cursor, second));
            }
            _ => {}
        }
    }
    read.retain(|(cursor, _)| rows_of_jobs.contains(cursor));
    Ok(read.into_iter().map(|(_, column)| column).collect())
}

/// The steps of SQLite's plan for a statement that go through all jobs or all of their texts.
fn scans(db: &Connection, statement: &str) -> Result<BTreeSet<String>, StoreError> {
    let mut plan = db.prepare(&format!("EXPLAIN QUERY PLAN {statement}"))?;
    let mut steps = plan.raw_query();
    let mut scans = BTreeSet::new();
    while let Some(step) = steps.next()? {
        let step: String = step.get(3)?;
        if step.starts_with("SCAN job") {
            scans.insert(step);
        }
    }
    Ok(scans)
}

#[tokio::test]
async fn a_search_reads_no_posting_and_finds_its_words_in_the_2_text_indexes()
-> Result<(), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let (description, searches) = store
        .read(|db| {
            let description = columns_read(db, "SELECT description FROM jobs")?;
            let searches = STATEMENTS.iter().copied().flatten();
            let searches = searches.filter(|statement| statement.contains(":words"));
            let searches =
                searches.map(|search| Ok((columns_read(db, search)?, scans(db, search)?)));
            Ok((
                description,
                searches.collect::<Result<Vec<_>, StoreError>>()?,
            ))
        })
        .await?;
    assert_eq!(description.len(), 1);
    assert_eq!(searches.len(), 2, "the counts and the page");
    for (read, scans) in searches {
        assert!(
            read.is_disjoint(&description),
            "a search reads the postings"
        );
        let scans: Vec<&str> = scans
            .iter()
            .map(String::as_str)
            .filter(|scan| *scan != "SCAN jobs USING COVERING INDEX ix_jobs_list")
            .collect();
        assert_eq!(
            scans,
            [
                "SCAN job_split_text VIRTUAL TABLE INDEX 0:M1",
                "SCAN job_text VIRTUAL TABLE INDEX 0:M2",
                "SCAN jobs USING INDEX ix_jobs_list",
            ],
            "M marks a lookup of the words in a text index"
        );
    }
    Ok(())
}

/// A phrase makes SQLite compare the places of its words in each posting that holds them all. "Für" was the phrase
/// "f ü r", and it took 50 times as long as "und" on 10,000 German postings.
#[tokio::test]
async fn a_word_with_letters_outside_ascii_is_1_lookup_as_a_latin_word_is()
-> Result<(), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let words = [
        "streams",
        "für",
        "größe",
        "münchen",
        "qualität",
        "são",
        "東京",
        "東京勤務",
        "мос",
    ];
    let lookups = store
        .read(move |db| {
            let mut lookup = db.prepare("SELECT split_word(?1)")?;
            let lookups = words.map(|word| Ok(lookup.query_row([word], |row| row.get(0))?));
            lookups
                .into_iter()
                .collect::<Result<Vec<String>, StoreError>>()
        })
        .await?;
    assert_eq!(lookups, words);
    Ok(())
}

#[tokio::test]
async fn each_text_typed_letter_by_letter_finds_its_jobs() -> Result<(), Box<dyn Error>> {
    let texts = [
        ("streams", Found::Each),
        ("kubernetes", Found::OneIn50),
        ("bangalore", Found::OneIn50),
        ("jerusalem", Found::None),
        ("senior engineer pune", Found::None),
    ];
    type_in(&[" "], &texts).await
}

#[tokio::test]
async fn each_text_finds_its_jobs_in_german() -> Result<(), Box<dyn Error>> {
    let texts = [
        ("streams", Found::Each),
        ("kubernetes", Found::OneIn50),
        ("für", Found::Each),
        ("münchen", Found::None),
        ("größe", Found::Each),
    ];
    type_in(&GERMAN, &texts).await
}

#[tokio::test]
async fn each_text_finds_its_jobs_in_japanese() -> Result<(), Box<dyn Error>> {
    let texts = [
        ("streams", Found::Each),
        ("kubernetes", Found::OneIn50),
        ("実践", Found::Each),
        ("東京", Found::Each),
        ("東京都", Found::None),
        ("tokyo", Found::None),
        ("москва", Found::None),
    ];
    type_in(&JAPANESE, &texts).await
}
