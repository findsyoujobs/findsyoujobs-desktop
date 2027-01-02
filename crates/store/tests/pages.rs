use std::error::Error;
use std::time::Duration;

use findsyoujobs_store::sources::{self, Page};
use findsyoujobs_store::{Connection, MIGRATIONS};

type Outcome = Result<(), Box<dyn Error>>;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

fn pages() -> Result<Connection, Box<dyn Error>> {
    let db = Connection::open_in_memory()?;
    findsyoujobs_store::add_functions(&db)?;
    db.execute_batch(&MIGRATIONS.concat())?;
    Ok(db)
}

fn for_minutes(minutes: u64) -> Duration {
    Duration::from_mins(minutes)
}

#[test]
fn r12_4_no_hour_holds_more_pages_of_a_board_than_it_gives() -> Outcome {
    let db = pages()?;
    let take = |source, minute: i64| sources::take_page(&db, source, "a", 2, DAY + minute * MINUTE);
    assert_eq!(take("one", 0)?, Page::Taken);
    assert_eq!(take("one", 50)?, Page::Taken);
    assert_eq!(take("one", 59)?, Page::NoneLeft(for_minutes(1)));
    assert_eq!(take("two", 59)?, Page::Taken, "another board");
    assert_eq!(take("one", 60)?, Page::Taken, "the first is an hour old");
    assert_eq!(take("one", 61)?, Page::NoneLeft(for_minutes(49)));
    Ok(())
}

#[test]
fn r12_4_a_board_that_refused_a_page_gives_none_for_an_hour_from_then_on() -> Outcome {
    let db = pages()?;
    let take = |minute: i64| sources::take_page(&db, "one", "a", 7, DAY + minute * MINUTE);
    assert_eq!(take(0)?, Page::Taken);
    sources::page_refused(&db, "one", "a", DAY + 5 * MINUTE)?;
    assert_eq!(take(6)?, Page::Refused(for_minutes(59)));
    assert_eq!(take(64)?, Page::Refused(for_minutes(1)));
    assert_eq!(take(65)?, Page::Taken);
    Ok(())
}

#[test]
fn r12_4_the_last_read_of_each_page_stays_for_30_days() -> Outcome {
    let db = pages()?;
    for (url, at) in [("a", DAY), ("b", 2 * DAY), ("a", 3 * DAY)] {
        sources::take_page(&db, "one", url, 7, at)?;
    }
    let reads = |now| -> Result<_, Box<dyn Error>> {
        sources::take_page(&db, "one", "c", 7, now)?;
        let mut reads = Vec::from_iter(sources::last_reads(&db, "one")?);
        reads.sort();
        Ok(reads)
    };
    let kept = |url: &str, at| (url.to_owned(), at);
    let all = [kept("a", 3 * DAY), kept("b", 2 * DAY), kept("c", 32 * DAY)];
    assert_eq!(reads(32 * DAY)?, all);
    let left = [kept("a", 3 * DAY), kept("c", 32 * DAY + 1)];
    assert_eq!(reads(32 * DAY + 1)?, left);
    assert_eq!(sources::last_reads(&db, "two")?.len(), 0);
    Ok(())
}
