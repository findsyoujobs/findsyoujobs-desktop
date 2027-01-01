//! What `runs.list` says of every run: 1 line for each, and 1 line for many that did the same.

use super::*;

/// 1 application for each way a form can end. The run of a form and its operation share their name.
const FORMS: &str = "
    CREATE TEMP TABLE form (name TEXT, operation TEXT, status TEXT, code TEXT);
    INSERT INTO form VALUES
        ('sent', 'succeeded', 'submitted', NULL),
        ('had it', 'succeeded', 'already_applied', NULL),
        ('by mail', 'failed', 'submitted', NULL),
        ('unproven', 'failed', 'unconfirmed', 'submit_unconfirmed'),
        ('asks', 'failed', 'waiting_for_user', 'needs_answer'),
        ('puzzle', 'failed', 'blocked', 'captcha_shown'),
        ('code', 'failed', 'blocked', 'email_code_needed'),
        ('asked before', 'failed', 'waiting_for_user', 'needs_answer'),
        ('removed', 'failed', 'waiting_for_user', 'needs_answer'),
        ('test run', 'failed', 'failed', 'stopped_before_submit'),
        ('stopped', 'cancelled', 'cancelled', 'cancelled'),
        ('cut', 'interrupted', 'interrupted', NULL),
        ('refused', 'failed', 'not_submitted', 'submit_refused'),
        ('stuck', 'failed', 'failed', 'form_stuck');
    INSERT INTO jobs (id, content_hash, title, company, source, origin, ingested_at, feed_since)
        SELECT name, name, 'AI Engineer', name, 'lever', 'scan', 0, 0 FROM form;
    INSERT INTO applications (id, job_id, stage, origin, removed_at)
        SELECT name, name, 'queued', 'discovered', iif(name = 'removed', 5, NULL) FROM form;
    INSERT INTO operations (id, kind, state, requested_by, application_id, batch_id, error_code,
        created_at, started_at, finished_at)
        SELECT name, 'apply', operation, 'app', name, 'all forms',
            iif(operation = 'failed', 'needs_answer', NULL), rowid, rowid, rowid + 1000 FROM form;
    INSERT INTO apply_runs (id, application_id, operation_id, status, code, source_url, started_at, ended_at)
        SELECT name, name, name, status, code, 'u', 0, 1 FROM form;
    INSERT INTO operations (id, kind, state, requested_by, application_id, created_at)
        VALUES ('asked again', 'apply', 'queued', 'user', 'asked before', 100);";

const SCORES: &str = "
    INSERT INTO operations (id, kind, state, requested_by, application_id, created_at, started_at, finished_at)
        VALUES ('form', 'apply', 'failed', 'app', NULL, 1, 1, 2);
    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1815)
    INSERT INTO operations (id, kind, state, requested_by, job_id, batch_id, created_at, started_at, finished_at)
        SELECT 'score ' || i, 'score', iif(i <= 245, 'succeeded', 'cancelled'), 'app', 'job ' || i,
            'the request', 10 + i, iif(i <= 245, 1000 + i, NULL), 3000 + i FROM n;
    INSERT INTO operations (id, kind, state, requested_by, job_id, created_at, started_at, finished_at)
        VALUES ('alone', 'score', 'succeeded', 'user', 'job 1', 5000, 5000, 5600);";

const WORK: &str = "
    INSERT INTO jobs (id, content_hash, title, company, source, origin, ingested_at, feed_since)
        VALUES ('j', 'j', 'AI Engineer', 'Halcyon', 'lever', 'scan', 0, 0);
    INSERT INTO applications (id, job_id, stage, origin) VALUES ('a', 'j', 'queued', 'discovered');
    INSERT INTO contacts (id, handle, name, headline, place, found_at)
        VALUES ('c', 'rhea', 'Rhea N.', '', '', 0), ('d', 'dev', 'Dev P.', '', '', 0);
    INSERT INTO referrals (application_id, wanted_at) VALUES ('a', 0);
    INSERT INTO referral_asks (id, application_id, contact_id, kind, text, state, created_at, due_at)
        VALUES ('ask', 'a', 'c', 'invite', '', 'queued', 0, 0);
    INSERT INTO replies (id, contact_id, quote, read_at) VALUES ('reply', 'd', 'Yes', 0);
    INSERT INTO chats (id, title, face, created_at, updated_at) VALUES ('chat', 'Why is it stuck?', 0, 0, 0);
    INSERT INTO llm_holds (id, provider, reason, detail, until_at, wait_ms, created_at)
        VALUES ('key', 'anthropic', 'auth_failed', '', NULL, NULL, 0),
            ('pause', 'openai', 'rate_limited', '', 99, 9, 0);
    INSERT INTO operations (id, kind, state, requested_by, job_id, application_id, input, hold_id, error_code,
        created_at, started_at, finished_at)
    VALUES ('check 1', 'mail_check', 'succeeded', 'schedule', NULL, NULL, '{}', NULL, NULL, 1, 1, 51),
        ('check 2', 'mail_check', 'succeeded', 'schedule', NULL, NULL, '{}', NULL, NULL, 2, 2, 92),
        ('check 3', 'mail_check', 'failed', 'schedule', NULL, NULL, '{}', NULL, 'mail_refused', 3, 3, 4),
        ('pressed', 'mail_check', 'succeeded', 'user', NULL, NULL, '{}', NULL, NULL, 4, 4, 5),
        ('scan', 'scan', 'interrupted', 'schedule', NULL, NULL, '{}', NULL, NULL, 5, 5, 900),
        ('by casey', 'scan', 'running', 'agent', NULL, NULL, '{}', NULL, NULL, 6, 7, NULL),
        ('resume', 'tailor', 'waiting', 'app', 'j', 'a', '{}', 'key', NULL, 8, NULL, NULL),
        ('sorts', 'mail', 'waiting', 'app', NULL, NULL, '{}', 'pause', NULL, 9, NULL, NULL),
        ('ask', 'people_send', 'succeeded', 'app', NULL, 'a', '{\"ask_id\":\"ask\"}', NULL, NULL, 10, 10, 11),
        ('reply', 'referral_reply', 'succeeded', 'app', NULL, NULL, '{\"id\":\"reply\"}', NULL, NULL, 11, 11, 12),
        ('answer', 'chat', 'succeeded', 'agent', NULL, NULL, '{\"chat_id\":\"chat\"}', NULL, NULL, 12, 12, 13);";

async fn told(story: &'static str) -> Result<(TempDir, Opened), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    app.sql(story).await?;
    Ok((folder, app))
}

async fn listed(app: &Opened, input: Value) -> Result<(Value, Vec<Value>), Box<dyn Error>> {
    let page = app.run("runs.list", input).await;
    let page = page.map_err(|code| format!("{code:?}"))?;
    let lines = page["lines"].as_array().ok_or("no lines")?.clone();
    Ok((page["total"].clone(), lines))
}

fn cells(lines: &[Value], keys: &[&str]) -> Vec<Value> {
    let cells = |line: &Value| keys.iter().map(|key| line[*key].clone()).collect();
    lines.iter().map(cells).collect()
}

#[tokio::test]
async fn runs_list_gives_the_scores_of_1_request_1_line_for_each_way_they_ended() -> Outcome {
    let (_folder, app) = told(SCORES).await?;
    let (total, lines) = listed(&app, json!({ "limit": 10 })).await?;
    assert_eq!(total, 4);
    assert_eq!(
        cells(
            &lines,
            &["kind", "runs", "ended", "started_by", "at", "took_ms"]
        ),
        [
            json!(["score", 1, "done", "user", 5000, 600]),
            json!(["score", 245, "done", "app", 1001, 2244]),
            json!(["score", 1570, "stopped", "app", 256, null]),
            json!(["apply", 1, "failed", "app", 1, 1]),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn runs_list_says_how_each_form_ended_and_its_filter_finds_it() -> Outcome {
    let (_folder, app) = told(FORMS).await?;
    let (total, lines) = listed(&app, json!({})).await?;
    let ends = [
        ("asked again", "working"),
        ("stuck", "failed"),
        ("refused", "failed"),
        ("cut", "interrupted"),
        ("stopped", "stopped"),
        ("test run", "tested"),
        ("removed", "stopped"),
        ("asked before", "stopped"),
        ("code", "needs_you"),
        ("puzzle", "needs_you"),
        ("asks", "needs_you"),
        ("unproven", "not_confirmed"),
        ("by mail", "done"),
        ("had it", "done"),
        ("sent", "done"),
    ];
    assert_eq!(
        cells(&lines, &["id", "ended"]),
        ends.map(|(id, ended)| json!([id, ended])),
        "the forms of 1 batch are a line each"
    );
    assert_eq!(total, ends.len());
    for (_, ended) in ends {
        let (total, lines) = listed(&app, json!({ "ended": [ended] })).await?;
        let of_it: Vec<_> = ends
            .iter()
            .filter(|(_, end)| *end == ended)
            .map(|(id, _)| json!([id, ended]))
            .collect();
        assert_eq!(cells(&lines, &["id", "ended"]), of_it);
        assert_eq!(total, of_it.len());
    }
    let of = |id: &str| lines.iter().find(|line| line["id"] == id).ok_or("no line");
    assert_eq!(
        of("by mail")?["code"],
        Value::Null,
        "a proven form has no error"
    );
    assert_eq!(of("refused")?["code"], "submit_refused");
    assert_eq!(
        (
            &of("removed")?["application_id"],
            &of("removed")?["company"]
        ),
        (&Value::Null, &json!("removed"))
    );
    Ok(())
}

#[tokio::test]
async fn runs_list_names_who_asked_what_it_was_about_and_what_it_waits_for() -> Outcome {
    let (_folder, app) = told(WORK).await?;
    let (total, lines) = listed(&app, json!({})).await?;
    let keys = [
        "id",
        "runs",
        "started_by",
        "ended",
        "at",
        "took_ms",
        "company",
        "person",
        "chat",
    ];
    let halcyon = "Halcyon";
    assert_eq!(
        cells(&lines, &keys),
        [
            json!([
                "answer",
                1,
                "user",
                "done",
                12,
                1,
                null,
                null,
                "Why is it stuck?"
            ]),
            json!(["reply", 1, "app", "done", 11, 1, null, "Dev P.", null]),
            json!(["ask", 1, "app", "done", 10, 1, halcyon, "Rhea N.", null]),
            json!(["sorts", 1, "app", "working", 9, null, null, null, null]),
            json!([
                "resume",
                1,
                "app",
                "needs_you",
                8,
                null,
                halcyon,
                null,
                null
            ]),
            json!(["by casey", 1, "agent", "working", 7, null, null, null, null]),
            json!([
                "scan",
                1,
                "schedule",
                "interrupted",
                5,
                null,
                null,
                null,
                null
            ]),
            json!(["pressed", 1, "user", "done", 4, 1, null, null, null]),
            json!(["check 3", 1, "schedule", "failed", 3, 1, null, null, null]),
            json!(["check 2", 2, "schedule", "done", 2, 90, null, null, null]),
        ]
    );
    assert_eq!(total, 10);
    let (total, lines) = listed(
        &app,
        json!({ "kinds": ["scan", "chat"], "offset": 1, "limit": 1 }),
    )
    .await?;
    assert_eq!(
        (total, cells(&lines, &["id"])),
        (json!(3), vec![json!(["by casey"])])
    );
    assert_eq!(
        app.run("runs.list", json!({ "kinds": ["lunch"] })).await,
        Err(ErrorCode::InvalidInput)
    );
    Ok(())
}

#[tokio::test]
async fn runs_list_adds_up_what_the_model_calls_of_a_line_cost() -> Outcome {
    let (_folder, app) = told(SCORES).await?;
    app.sql(
        "INSERT INTO llm_calls (id, operation_id, kind, provider, model, tokens_in, cost_usd, cost_source, state, created_at)
        VALUES ('1', 'score 1', 'score', 'anthropic', 'm', 10, 0.25, 'provider', 'ok', 0),
            ('2', 'score 1', 'score', 'anthropic', 'm', 20, 0.5, 'price_list', 'ok', 0),
            ('3', 'score 245', 'score', 'anthropic', 'm', 30, NULL, 'unknown', 'ok', 0),
            ('4', 'score 300', 'score', 'anthropic', 'm', 40, NULL, 'plan', 'cancelled', 0),
            ('5', NULL, 'score', 'anthropic', 'm', 50, 8, 'provider', 'ok', 0);",
    )
    .await?;
    let (_, lines) = listed(&app, json!({})).await?;
    let used: Vec<_> = lines.iter().map(|line| line["used"].clone()).collect();
    assert_eq!(
        cells(
            &used,
            &[
                "calls",
                "paid",
                "plan",
                "unpriced",
                "tokens_in",
                "spend_usd"
            ]
        ),
        [
            json!([0, 0, 0, 0, 0, 0.0]),
            json!([3, 2, 0, 1, 60, 0.75]),
            json!([1, 0, 1, 0, 40, 0.0]),
            json!([0, 0, 0, 0, 0, 0.0]),
        ]
    );
    Ok(())
}
