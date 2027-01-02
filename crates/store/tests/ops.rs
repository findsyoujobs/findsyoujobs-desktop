use std::error::Error;

use findsyoujobs_store::holds::{self, Put, Reason};
use findsyoujobs_store::ops::{self, End, Filter, New, RequestedBy, State, Subject};
use findsyoujobs_store::{MIGRATIONS, StoreError, add_functions};
use rusqlite::Connection;
use serde_json::{Value, json};

type Outcome = Result<(), Box<dyn Error>>;

const PRIORITIES: &str = r#"{"data_export":1,"data_import":2}"#;
const ALL: Filter = Filter {
    kind: None,
    states: None,
};

struct Queue {
    db: Connection,
}

impl Queue {
    fn open() -> Result<Self, Box<dyn Error>> {
        let db = Connection::open_in_memory()?;
        add_functions(&db)?;
        db.execute_batch(&MIGRATIONS.concat())?;
        Ok(Self { db })
    }

    /// Each row is older by the clock than the row before it, as after a clock set back.
    fn add(&self, id: &str, kind: &str, requested_by: RequestedBy) -> Result<(), StoreError> {
        self.add_retry(id, kind, requested_by, None)
    }

    fn add_retry(
        &self,
        id: &str,
        kind: &str,
        requested_by: RequestedBy,
        retry_of: Option<&str>,
    ) -> Result<(), StoreError> {
        let new = New {
            id: id.to_owned(),
            kind: kind.to_owned(),
            requested_by,
            parent_id: None,
            subject: Subject::default(),
            input: json!({ "of": id }),
            retry_of: retry_of.map(str::to_owned),
            batch_id: None,
            created_at: -self.db.last_insert_rowid(),
        };
        ops::enqueue(&self.db, &new)
    }

    fn finish(&self, id: &str, end: &End, running_ms: i64) -> Result<(), StoreError> {
        ops::claim(&self.db, id, 1)?;
        ops::end(&self.db, id, State::Running, end, 2, running_ms)?;
        Ok(())
    }

    fn ids(&self, filter: &Filter, offset: u32, limit: u8) -> Result<(u32, String), StoreError> {
        let (total, page) = ops::list(&self.db, filter, offset, limit)?;
        let ids: Vec<_> = page.into_iter().map(|row| row.id).collect();
        Ok((total, ids.join(" ")))
    }

    /// The columns no list reads.
    fn end_of(&self, id: &str) -> rusqlite::Result<[Option<String>; 4]> {
        let sql = "SELECT result, error_code, error_detail, CAST(finished_running_ms AS TEXT)
            FROM operations WHERE id = ?1";
        self.db.query_row(sql, [id], |row| {
            Ok([row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?])
        })
    }
}

fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

fn failed() -> End {
    End::Failed {
        code: "store_failed".to_owned(),
        detail: "the disk is full".to_owned(),
    }
}

#[test]
fn r2_7_an_operation_keeps_what_it_was_asked_from_the_queue_to_its_end() -> Outcome {
    let queue = Queue::open()?;
    let subject = Subject {
        job_id: some("job"),
        application_id: some("application"),
        contact_id: some("contact"),
    };
    let new = New {
        id: "a".to_owned(),
        kind: "data_export".to_owned(),
        requested_by: RequestedBy::Agent,
        parent_id: some("turn"),
        subject: subject.clone(),
        input: json!({ "to": "a \"quoted\" folder" }),
        retry_of: None,
        batch_id: some("batch"),
        created_at: 10,
    };
    ops::enqueue(&queue.db, &new)?;
    let times = |state| -> Result<_, Box<dyn Error>> {
        let row = ops::get(&queue.db, "a")?.ok_or("the row is gone")?;
        assert_eq!((row.id, row.kind), (new.id.clone(), new.kind.clone()));
        assert_eq!((row.requested_by, row.state), (RequestedBy::Agent, state));
        assert_eq!((row.subject, row.error_code), (subject.clone(), None));
        Ok((row.created_at, row.started_at, row.finished_at))
    };
    assert_eq!(times(State::Queued)?, (10, None, None));

    let run = ops::claim(&queue.db, "a", 20)?;
    assert_eq!(
        (run.id, run.kind, run.input),
        ("a".into(), "data_export".into(), new.input.clone())
    );
    assert_eq!(times(State::Running)?, (10, Some(20), None));

    let done = End::Succeeded(json!({ "rows": 3 }));
    let ended = ops::end(&queue.db, "a", State::Running, &done, 30, 7_000)?;
    assert_eq!(
        (ended.id, ended.kind, ended.state),
        ("a".into(), "data_export".into(), State::Succeeded)
    );
    assert_eq!(times(State::Succeeded)?, (10, Some(20), Some(30)));
    let kept = [some(r#"{"rows":3}"#), None, None, some("7000")];
    assert_eq!(queue.end_of("a")?, kept);
    Ok(())
}

#[test]
fn r2_44_each_end_keeps_the_app_s_running_time() -> Outcome {
    let queue = Queue::open()?;
    assert_eq!(ops::running_ms(&queue.db)?, 0);
    for (id, end, running_ms) in [("a", End::Succeeded(Value::Null), 5), ("b", failed(), 9)] {
        queue.add(id, "data_export", RequestedBy::User)?;
        queue.finish(id, &end, running_ms)?;
        assert_eq!(ops::running_ms(&queue.db)?, running_ms);
    }
    let kept = [
        None,
        some("store_failed"),
        some("the disk is full"),
        some("9"),
    ];
    assert_eq!(queue.end_of("b")?, kept);
    let row = ops::get(&queue.db, "b")?.ok_or("the row is gone")?;
    assert_eq!(
        (row.state, row.error_code),
        (State::Failed, some("store_failed"))
    );
    assert!(ops::get(&queue.db, "c")?.is_none());
    Ok(())
}

#[test]
fn r2_9_a_cancelled_row_keeps_no_result_and_the_code_only_of_a_forced_end() -> Outcome {
    let queue = Queue::open()?;
    let forced = End::Cancelled {
        code: some("cancel_forced"),
    };
    let calm = End::Cancelled { code: None };
    for (id, end, code) in [
        ("calm", calm, None),
        ("forced", forced, some("cancel_forced")),
    ] {
        queue.add(id, "data_export", RequestedBy::User)?;
        queue.finish(id, &end, 5)?;
        let row = ops::get(&queue.db, id)?.ok_or("the row is gone")?;
        assert_eq!((row.state, row.finished_at), (State::Cancelled, Some(2)));
        assert_eq!(queue.end_of(id)?, [None, code, None, some("5")]);
    }
    Ok(())
}

#[test]
fn r2_10_a_recovery_interrupts_the_running_rows_alone() -> Outcome {
    let queue = Queue::open()?;
    for id in ["run-1", "run-2", "done", "queued"] {
        queue.add(id, "data_export", RequestedBy::User)?;
    }
    queue.finish("done", &End::Succeeded(json!({})), 5)?;
    ops::claim(&queue.db, "run-1", 1)?;
    ops::claim(&queue.db, "run-2", 1)?;
    ops::recover(&queue.db, 9, 7)?;
    ops::recover(&queue.db, 10, 8)?;
    for (id, state, finished_at, running_ms) in [
        ("run-1", State::Interrupted, Some(9), some("7")),
        ("run-2", State::Interrupted, Some(9), some("7")),
        ("done", State::Succeeded, Some(2), some("5")),
        ("queued", State::Queued, None, None),
    ] {
        let row = ops::get(&queue.db, id)?.ok_or("the row is gone")?;
        assert_eq!((row.state, row.finished_at), (state, finished_at), "{id}");
        assert_eq!(queue.end_of(id)?[3], running_ms, "{id}");
    }
    assert!(ops::claim(&queue.db, "run-1", 11).is_err());
    Ok(())
}

#[test]
fn r2_11_a_row_names_its_newest_retry_and_gives_its_input_back() -> Outcome {
    let queue = Queue::open()?;
    for (id, retry_of) in [
        ("first", None),
        ("other", None),
        ("retry-1", Some("first")),
        ("retry-2", Some("first")),
        ("retry-3", Some("retry-1")),
    ] {
        queue.add_retry(id, "data_export", RequestedBy::User, retry_of)?;
        assert_eq!(ops::input(&queue.db, id)?, json!({ "of": id }));
    }
    let named = |id: &str| -> Result<_, Box<dyn Error>> {
        Ok(ops::get(&queue.db, id)?
            .ok_or("the row is gone")?
            .retried_as)
    };
    assert_eq!(named("first")?, some("retry-2"));
    assert_eq!(named("retry-1")?, some("retry-3"));
    assert_eq!(named("retry-2")?, None);
    assert_eq!(named("other")?, None);
    let (_, page) = ops::list(&queue.db, &ALL, 4, 1)?;
    let last: Vec<_> = page
        .into_iter()
        .map(|row| (row.id, row.retried_as))
        .collect();
    assert_eq!(last, [("first".to_owned(), some("retry-2"))]);
    Ok(())
}

#[test]
fn r2_7_a_row_is_claimed_once_and_ends_once() -> Outcome {
    let queue = Queue::open()?;
    queue.add("a", "data_export", RequestedBy::User)?;
    let end = |from| ops::end(&queue.db, "a", from, &failed(), 2, 5).map(|ended| ended.state);
    let refused = |state: Result<State, StoreError>| {
        matches!(
            state,
            Err(StoreError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
        )
    };
    assert!(refused(end(State::Running)));
    ops::claim(&queue.db, "a", 1)?;
    assert!(ops::claim(&queue.db, "a", 1).is_err());
    assert!(refused(end(State::Queued)));
    assert_eq!(ops::running_ms(&queue.db)?, 0);
    assert_eq!(end(State::Running)?, State::Failed);
    assert!(refused(end(State::Running)));
    assert!(ops::claim(&queue.db, "a", 1).is_err());
    Ok(())
}

#[test]
fn r2_13_the_next_one_is_the_candidate_s_then_by_priority_then_the_oldest() -> Outcome {
    let queue = Queue::open()?;
    for (id, kind, requested_by) in [
        ("backlog-low", "data_import", RequestedBy::Schedule),
        ("backlog-1", "data_export", RequestedBy::App),
        ("backlog-2", "data_export", RequestedBy::Schedule),
        ("other-lane", "maintenance", RequestedBy::User),
        ("low", "data_import", RequestedBy::User),
        ("casey", "data_export", RequestedBy::Agent),
        ("user", "data_export", RequestedBy::User),
    ] {
        queue.add(id, kind, requested_by)?;
    }
    let mut order = Vec::new();
    while let Some(id) = ops::next(&queue.db, "data", PRIORITIES, false)? {
        ops::claim(&queue.db, &id, 1)?;
        order.push(id);
    }
    let wanted = [
        "casey",
        "user",
        "low",
        "backlog-1",
        "backlog-2",
        "backlog-low",
    ];
    assert_eq!(order, wanted);
    let other = ops::next(&queue.db, "maintenance", PRIORITIES, false)?;
    assert_eq!(other, some("other-lane"));
    Ok(())
}

#[test]
fn r6_27_a_lane_that_gives_way_hands_out_all_but_the_work_of_the_schedule() -> Outcome {
    let queue = Queue::open()?;
    queue.add("by-itself", "score", RequestedBy::Schedule)?;
    queue.add("pressed", "score", RequestedBy::App)?;
    let next = |gives_way| ops::next(&queue.db, "scoring", PRIORITIES, gives_way);
    assert_eq!(next(false)?, some("by-itself"));
    assert_eq!(next(true)?, some("pressed"));
    ops::claim(&queue.db, "pressed", 1)?;
    assert_eq!(next(true)?, None);
    Ok(())
}

#[test]
fn r6_27_a_hold_knows_if_nothing_but_scores_of_the_schedule_waits_for_it() -> Outcome {
    let queue = Queue::open()?;
    let used_up = Put {
        provider: Some("claude"),
        model: None,
        reason: Reason::ExtraUsageOff,
        detail: "",
        wait_ms: Some(1_000),
    };
    let hold = holds::put(&queue.db, &used_up, false, 1)?;
    let holds_only_unasked = || -> Result<bool, Box<dyn Error>> {
        let hold = holds::get(&queue.db, &hold)?.ok_or("no hold")?;
        Ok(hold.holds_only_unasked)
    };
    let waits = |id, kind, requested_by| -> Outcome {
        queue.add(id, kind, requested_by)?;
        ops::claim(&queue.db, id, 1)?;
        holds::park(&queue.db, id, &hold)?;
        Ok(())
    };
    assert!(!holds_only_unasked()?, "nothing waits");
    waits("by-itself", "score", RequestedBy::Schedule)?;
    assert!(holds_only_unasked()?);
    waits("pressed", "score", RequestedBy::App)?;
    assert!(!holds_only_unasked()?);
    ops::end(
        &queue.db,
        "pressed",
        State::Waiting,
        &End::Cancelled { code: None },
        2,
        2,
    )?;
    assert!(holds_only_unasked()?);
    waits("resume", "tailor", RequestedBy::App)?;
    assert!(!holds_only_unasked()?);
    Ok(())
}

#[test]
fn r2_14_a_kind_with_no_lane_for_whoever_asks_is_refused_and_writes_no_row() -> Outcome {
    let queue = Queue::open()?;
    let schedule = "DELETE FROM kind_lanes WHERE kind = 'data_move' AND requested_by = 'schedule'";
    queue.db.execute(schedule, [])?;
    for (kind, asked) in [
        ("email_read", RequestedBy::User),
        ("data_move", RequestedBy::Schedule),
    ] {
        let refused = queue.add("a", kind, asked);
        assert!(matches!(
            refused,
            Err(StoreError::NoLane { kind: named, requested_by }) if named == kind && requested_by == asked
        ));
    }
    assert_eq!(queue.ids(&ALL, 0, 50)?, (0, String::new()));
    queue.add("a", "data_move", RequestedBy::User)?;
    assert_eq!(queue.ids(&ALL, 0, 50)?, (1, "a".to_owned()));
    Ok(())
}

#[test]
fn r2_16_a_page_holds_the_running_then_the_queued_then_the_finished_newest_first() -> Outcome {
    let queue = Queue::open()?;
    for id in ["end-1", "end-2", "run-1", "run-2", "wait-1", "wait-2"] {
        queue.add(id, "data_export", RequestedBy::User)?;
    }
    queue.add("import", "data_import", RequestedBy::User)?;
    queue.finish("end-2", &End::Succeeded(json!({})), 5)?;
    queue.finish("end-1", &failed(), 9)?;
    ops::claim(&queue.db, "run-1", 1)?;
    ops::claim(&queue.db, "run-2", 1)?;

    let whole = "run-2 run-1 import wait-2 wait-1 end-1 end-2";
    assert_eq!(queue.ids(&ALL, 0, 50)?, (7, whole.to_owned()));
    assert_eq!(queue.ids(&ALL, 1, 2)?, (7, "run-1 import".to_owned()));
    let of = |kind: Option<&str>, states: Option<Vec<State>>| Filter {
        kind: kind.map(str::to_owned),
        states,
    };
    let ended = of(None, Some(vec![State::Succeeded, State::Failed]));
    assert_eq!(queue.ids(&ended, 0, 50)?, (2, "end-1 end-2".to_owned()));
    let imports = of(Some("data_import"), Some(vec![State::Queued]));
    assert_eq!(queue.ids(&imports, 0, 50)?, (1, "import".to_owned()));
    let none = of(Some("data_import"), Some(vec![]));
    assert_eq!(queue.ids(&none, 0, 50)?, (0, String::new()));
    Ok(())
}

#[test]
fn r2_16_each_state_and_each_requester_reads_back_and_an_unknown_one_is_an_error() -> Outcome {
    let queue = Queue::open()?;
    queue.add("a", "data_export", RequestedBy::User)?;
    let read = |column: &str, value: &str| -> Result<_, StoreError> {
        let set = format!("UPDATE operations SET {column} = ?1");
        queue.db.execute(&set, [value])?;
        ops::get(&queue.db, "a")
    };
    for (state, name) in [
        (State::Queued, "queued"),
        (State::Running, "running"),
        (State::Waiting, "waiting"),
        (State::Unconfirmed, "unconfirmed"),
        (State::Succeeded, "succeeded"),
        (State::Failed, "failed"),
        (State::Cancelled, "cancelled"),
        (State::Interrupted, "interrupted"),
    ] {
        assert_eq!(state.to_string(), name);
        assert_eq!(read("state", name)?.map(|row| row.state), Some(state));
    }
    for (requested_by, name) in [
        (RequestedBy::User, "user"),
        (RequestedBy::Agent, "agent"),
        (RequestedBy::Schedule, "schedule"),
        (RequestedBy::App, "app"),
    ] {
        assert_eq!(requested_by.to_string(), name);
        let row = read("requested_by", name)?;
        assert_eq!(row.map(|row| row.requested_by), Some(requested_by));
    }
    queue
        .db
        .execute_batch("PRAGMA ignore_check_constraints = ON")?;
    assert!(matches!(
        read("state", "paused"),
        Err(StoreError::Sqlite(_))
    ));
    Ok(())
}
