use std::error::Error;

use findsyoujobs_store::Store;
use findsyoujobs_store::people::Signal;
use serde_json::json;
use tempfile::TempDir;

use super::*;

const NOW: i64 = 1_000 * HOUR_MS;

fn stopped_search(by: RequestedBy) -> Try {
    Try {
        id: "first".to_owned(),
        application_id: "application".to_owned(),
        requested_by: by,
        state: State::Failed,
        ended_at: Some(NOW - MINUTE_MS),
        error_code: Some(ErrorCode::PeoplePaused.to_string()),
        repeats: None,
    }
}

fn referral() -> Referral {
    Referral {
        application_id: "application".to_owned(),
        job_id: "job".to_owned(),
        title: "Backend Engineer".to_owned(),
        company: "Lumen Health".to_owned(),
        board_url: None,
        place: String::new(),
        score: None,
        stage: Stage::SeekingReferral,
        wanted_at: NOW,
        next_page: 1,
        searched_at: None,
        pitch: None,
        ended_at: None,
        is_archived: false,
        is_closed: false,
    }
}

fn a_desk(db: &Connection) -> Result<Desk, StoreError> {
    let mut account = store::account(db)?;
    account.state = AccountState::Connected;
    store::set_account(db, &account)?;
    let mut desk = Desk::read(db, NOW)?;
    desk.referrals.push(referral());
    Ok(desk)
}

fn next_search(desk: &Desk) -> Option<(Option<String>, i64)> {
    let mut dues = desk.dues(&[], NOW).into_iter();
    dues.find_map(|due| match due.step {
        Step::Find { repeats, .. } => Some((repeats, due.at)),
        _ => None,
    })
}

type Change = fn(&mut Desk, &mut Try);

#[tokio::test]
async fn r12_7_a_search_that_the_site_stopped_runs_again_only_while_it_is_wanted()
-> Result<(), Box<dyn Error>> {
    let again = Some((Some("first".to_owned()), NOW));
    let by_hand: [(&str, Change, Option<_>); 8] = [
        ("nothing changed", |_, _| (), again.clone()),
        (
            "a sign-in",
            |_, last| last.error_code = Some("people_signed_out".to_owned()),
            again.clone(),
        ),
        (
            "asking is off",
            |desk, _| desk.account.asks_first = false,
            again.clone(),
        ),
        (
            "the posting closed",
            |desk, _| desk.referrals[0].is_closed = true,
            again.clone(),
        ),
        (
            "the application is archived",
            |desk, _| desk.referrals[0].is_archived = true,
            None,
        ),
        (
            "the candidate cancelled it",
            |_, last| last.state = State::Cancelled,
            None,
        ),
        (
            "the app could not read it",
            |_, last| last.error_code = Some("site_changed".to_owned()),
            None,
        ),
        (
            "a quit cut it short",
            |_, last| last.state = State::Interrupted,
            None,
        ),
    ];
    let by_the_app: [(&str, Change, Option<_>); 5] = [
        ("nothing changed", |_, _| (), again.clone()),
        (
            "asking is off",
            |desk, _| desk.account.asks_first = false,
            None,
        ),
        (
            "the application is archived",
            |desk, _| desk.referrals[0].is_archived = true,
            None,
        ),
        (
            "the posting closed",
            |desk, _| desk.referrals[0].is_closed = true,
            None,
        ),
        (
            "the candidate cancelled it",
            |_, last| last.state = State::Cancelled,
            Some((None, NOW - MINUTE_MS + DAY_MS)),
        ),
    ];
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    for (by, searched_at, cases) in [
        (RequestedBy::User, Some(NOW - HOUR_MS), by_hand.as_slice()),
        (RequestedBy::Agent, None, &by_hand[..3]),
        (RequestedBy::App, None, &by_the_app),
    ] {
        for (name, change, expected) in cases {
            let mut desk = store.write(a_desk).await?;
            let mut last = stopped_search(by);
            desk.referrals[0].searched_at = searched_at;
            change(&mut desk, &mut last);
            desk.finds.insert(last.application_id.clone(), last);
            assert_eq!(next_search(&desk), *expected, "{by}: {name}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r12_7_a_repeat_that_a_quit_cut_short_runs_1_more_time() -> Result<(), Box<dyn Error>> {
    let runs = |db: &Connection| {
        let mut next = Vec::new();
        for (id, repeats) in [
            ("first", None),
            ("second", Some("first")),
            ("third", Some("second")),
        ] {
            let new = ops::New {
                id: id.to_owned(),
                kind: FIND.to_owned(),
                requested_by: RequestedBy::User,
                subject: ops::Subject {
                    application_id: Some("application".to_owned()),
                    ..ops::Subject::default()
                },
                input: json!({}),
                retry_of: repeats.map(str::to_owned),
                batch_id: None,
                parent_id: None,
                created_at: NOW,
            };
            ops::enqueue(db, &new)?;
            ops::claim(db, id, NOW)?;
            if id == "first" {
                let end = ops::End::Failed {
                    code: ErrorCode::PeoplePaused.to_string(),
                    detail: String::new(),
                };
                ops::end(db, id, State::Running, &end, NOW, 0)?;
            } else {
                ops::recover(db, NOW, 0)?;
            }
            let mut desk = a_desk(db)?;
            desk.referrals[0].searched_at = Some(NOW);
            next.push(next_search(&desk).and_then(|(repeats, _)| repeats));
        }
        Ok(next)
    };
    let folder = TempDir::new()?;
    let next = Store::open(folder.path())?.write(runs).await?;
    let of = |id: &str| Some(id.to_owned());
    assert_eq!(next, [of("first"), of("second"), None]);
    Ok(())
}

fn stop(signal: Signal, wait_ms: Option<i64>) -> Pause {
    Pause {
        signal,
        meter: (signal == Signal::Limit).then(|| Meter::Searches.name().to_owned()),
        counted: json!([]),
        wait_ms: wait_ms.unwrap_or_default(),
        started_at: NOW,
        until_at: wait_ms.map(|wait| NOW + wait),
        cleared_at: None,
    }
}

#[tokio::test]
async fn r12_7_the_next_search_waits_for_the_last_of_the_pauses() -> Result<(), Box<dyn Error>> {
    let (limit, all) = (Signal::Limit, Signal::Throttled);
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    for (pauses, hours) in [
        (vec![], Some(0)),
        (vec![stop(all, Some(HOUR_MS))], Some(1)),
        (
            vec![stop(limit, Some(3 * HOUR_MS)), stop(all, Some(HOUR_MS))],
            Some(3),
        ),
        (
            vec![stop(limit, Some(HOUR_MS)), stop(all, Some(3 * HOUR_MS))],
            Some(3),
        ),
        (
            vec![stop(limit, Some(3 * HOUR_MS)), stop(limit, Some(HOUR_MS))],
            Some(3),
        ),
        (
            vec![stop(limit, Some(HOUR_MS)), stop(Signal::Restricted, None)],
            None,
        ),
    ] {
        let mut desk = store.write(a_desk).await?;
        desk.pauses = pauses;
        let expected = hours.map(|hours| NOW + hours * HOUR_MS);
        assert_eq!(desk.searches_at(&[], NOW), expected, "{:?}", desk.pauses);
    }
    Ok(())
}

#[tokio::test]
async fn r12_7_after_2_pauses_the_app_reads_the_session_when_the_later_one_ends()
-> Result<(), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let plan = |db: &Connection| {
        let mut account = store::account(db)?;
        account.state = AccountState::Connected;
        store::set_account(db, &account)?;
        for wait_ms in [HOUR_MS, 3 * HOUR_MS] {
            let pause = Pause {
                signal: Signal::Throttled,
                meter: None,
                counted: json!([]),
                wait_ms,
                started_at: NOW,
                until_at: Some(NOW + wait_ms),
                cleared_at: None,
            };
            store::pause(db, &pause)?;
        }
        Ok(Desk::read(db, NOW)?.dues(&[], NOW))
    };
    let dues = Store::open(folder.path())?.write(plan).await?;
    let check = Due {
        step: Step::Check,
        at: NOW + 3 * HOUR_MS,
    };
    assert_eq!(dues, [check]);
    Ok(())
}
