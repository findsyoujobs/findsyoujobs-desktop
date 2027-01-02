//! What `sends.list` says of every form, invite and message that went out.

use super::*;

/// 1 application for each way a form can end, and an ask for each way an ask can.
const STORY: &str = "
    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 16)
    INSERT INTO jobs (id, content_hash, title, company, source, origin, ingested_at, feed_since)
    SELECT 'j' || i, 'h' || i, 'AI Engineer', 'Halcyon', 'lever', 'scan', 0, 0 FROM n;
    UPDATE jobs SET title = 'Cook', company = 'Tideline' WHERE id = 'j2';
    INSERT INTO applications (id, job_id, stage, origin, removed_at)
    SELECT 'a' || substr(id, 2), id, 'queued', 'discovered', iif(id = 'j2', 5, NULL) FROM jobs;
    INSERT INTO application_events (id, application_id, kind, to_stage, made_by, created_at)
    SELECT id, id, 'started', 'queued', 'app', 0 FROM applications;
    INSERT INTO operations (id, kind, requested_by, state, input, created_at, finished_at)
    VALUES ('by-user', 'apply', 'user', 'succeeded', '{}', 0, 1),
        ('by-casey', 'apply', 'agent', 'succeeded', '{}', 0, 1),
        ('by-app', 'apply', 'app', 'failed', '{}', 0, 1);
    INSERT INTO apply_runs (id, application_id, operation_id, status, code, detail, source_url,
        evidence_from, evidence, clicks, sends, started_at, submitted_at, ended_at)
    VALUES ('page', 'a1', 'by-user', 'submitted', NULL, '', 'u', 'page', 'Thank you', 1, 1, 0, 10, 11),
        ('refused', 'a3', 'by-casey', 'not_submitted', 'submit_refused', 'words of the app', 'u',
            'page', 'This job is closed', 1, 1, 0, NULL, 29),
        ('removed', 'a2', 'by-app', 'blocked', 'captcha_shown', 'the page shows a CAPTCHA', 'u', NULL, '',
            1, 1, 0, NULL, 39),
        ('mail', 'a4', 'by-app', 'submitted', NULL, '', 'u', 'mail', 'We got it', 1, 1, 0, 40, 41),
        ('by-hand', 'a5', 'by-app', 'unconfirmed', 'submit_unconfirmed', 'the page said nothing in time', 'u',
            NULL, '', 1, 1, 0, 50, 51),
        ('still-filling', 'a6', 'by-app', 'filling', NULL, '', 'u', NULL, '', 1, 1, 0, 52, NULL),
        ('waits', 'a7', 'by-app', 'waiting_for_user', NULL, '', 'u', NULL, '', 1, 1, 0, 53, 54),
        ('both', 'a8', 'by-app', 'submitted', NULL, '', 'u', 'page', 'Thank you', 1, 1, 0, 55, 58),
        ('next-page', 'a9', 'by-app', 'unconfirmed', 'submit_unconfirmed', '', 'u', NULL, '', 0, 1, 0, 59, 60),
        ('no-steps', 'a10', 'by-app', 'submitted', NULL, '', 'u', 'page', 'Thank you', 1, 1, 0, 61, 62),
        ('already', 'a11', 'by-app', 'already_applied', NULL, '', 'u', 'page', 'You applied', 1, 1, 0, 63, 64),
        ('gone', 'a12', 'gone', 'submitted', NULL, '', 'u', 'page', 'Thank you', 1, 1, 0, 65, 66),
        ('never', 'a13', 'by-app', 'failed', 'form_stuck', '', 'u', NULL, '', 0, 1, 0, NULL, 61),
        ('test', 'a14', 'by-app', 'failed', 'stopped_before_submit', '', 'u', NULL, '', 0, 0, 0, NULL, 62),
        ('tries-again', 'a15', 'by-app', 'filling', NULL, '', 'u', NULL, '', 1, 1, 0, NULL, NULL);
    INSERT INTO run_steps (run_id, kind, page, at) SELECT id, 'page', 1, 1 FROM apply_runs WHERE id <> 'no-steps';
    INSERT INTO run_steps (run_id, kind, at)
    VALUES ('page', 'pressed', 10), ('refused', 'pressed', 20), ('removed', 'pressed', 30),
        ('mail', 'taken', 38), ('mail', 'handed_back', 39), ('mail', 'pressed', 40),
        ('by-hand', 'pressed', 45), ('by-hand', 'refused', 46), ('by-hand', 'taken', 50),
        ('still-filling', 'pressed', 52), ('waits', 'pressed', 53),
        ('both', 'pressed', 55), ('both', 'puzzle', 56), ('both', 'taken', 57), ('already', 'pressed', 63),
        ('gone', 'pressed', 65), ('tries-again', 'pressed', 67), ('tries-again', 'refused', 68);
    INSERT INTO contacts (id, handle, name, headline, place, found_at, accepted_at)
    VALUES ('c1', 'mira', 'Mira K.', '', '', 0, NULL), ('c2', 'dev', 'Dev P.', '', '', 0, NULL),
        ('c3', 'rhea', 'Rhea N.', '', '', 0, 120);
    INSERT INTO referrals (application_id, wanted_at) VALUES ('a1', 0);
    INSERT INTO referral_asks (id, application_id, contact_id, kind, text, state, why, created_at,
        due_at, sent_at, settled_at)
    VALUES ('noted', 'a1', 'c1', 'invite', 'Hello', 'sent', NULL, 0, 0, 70, 71),
        ('bare', 'a1', 'c2', 'invite', '', 'unconfirmed', NULL, 0, 0, 80, 81),
        ('message', 'a1', 'c1', 'message', 'Hello', 'sending', NULL, 0, 0, 90, NULL),
        ('queued', 'a1', 'c2', 'message', 'Hello', 'queued', NULL, 0, 0, NULL, NULL),
        ('stopped', 'a1', 'c3', 'invite', '', 'cancelled', 'stopped', 0, 0, NULL, 95),
        ('lost', 'a1', 'c3', 'message', 'Hello', 'not_sent', 'not_there', 0, 0, 100, 101),
        ('accepted', 'a1', 'c3', 'invite', '', 'unconfirmed', NULL, 0, 0, 110, 111),
        ('not-proven', 'a1', 'c3', 'message', 'Hello', 'unconfirmed', NULL, 0, 0, 130, 131);";

async fn told() -> Result<(TempDir, Opened), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    app.sql(STORY).await?;
    Ok((folder, app))
}

fn ids(page: &Value) -> Vec<&str> {
    let sends = page["sends"].as_array().into_iter().flatten();
    sends.filter_map(|send| send["id"].as_str()).collect()
}

/// The lines of a page, each with the named fields, and a dash for a null.
fn lines(page: &Value, keys: &[&str]) -> Vec<String> {
    let sends = page["sends"].as_array().into_iter().flatten();
    let field = |send: &Value, key: &str| match &send[key] {
        Value::String(words) => words.clone(),
        Value::Null => "-".to_owned(),
        other => other.to_string(),
    };
    sends
        .map(|send| {
            let fields: Vec<_> = keys.iter().map(|key| field(send, key)).collect();
            fields.join(" | ")
        })
        .collect()
}

#[tokio::test]
async fn sends_list_says_who_started_each_act_how_it_settled_and_what_proves_it() -> Outcome {
    let (_folder, app) = told().await?;
    let page = app
        .run("sends.list", json!({}))
        .await
        .map_err(|code| format!("{code:?}"))?;
    let keys = ["id", "action", "started_by", "sent_at", "settled"];
    assert_eq!(
        lines(&page, &keys),
        [
            "not-proven | message | app | 130 | not_confirmed",
            "accepted | invite | app | 110 | sent",
            "lost | message | app | 100 | not_sent",
            "message | message | app | 90 | not_confirmed",
            "bare | invite | app | 80 | not_confirmed",
            "noted | invite_with_note | app | 70 | sent",
            "gone | submit | - | 65 | sent",
            "already | submit | app | 63 | sent",
            "no-steps | submit | - | 61 | sent",
            "next-page | submit | app | 59 | not_confirmed",
            "both | submit | - | 55 | sent",
            "waits | submit | app | 53 | not_confirmed",
            "still-filling | submit | app | 52 | not_confirmed",
            "by-hand | submit | user | 50 | not_confirmed",
            "mail | submit | app | 40 | sent",
            "removed | submit | app | 30 | not_sent",
            "refused | submit | agent | 20 | not_sent",
            "page | submit | user | 10 | sent",
        ],
        "no form that never reached Submit, no test run, no queued or stopped ask, and no run that goes \
            on after a press that sent nothing"
    );
    assert_eq!(page["total"], 18);
    let keys = ["id", "evidence_from", "words", "code", "why", "accepted_at"];
    let proofs = lines(&page, &keys);
    for proof in [
        "accepted | - |  | - | - | 120",
        "lost | - |  | - | not_there | -",
        "not-proven | - |  | - | - | -",
        "by-hand | - |  | submit_unconfirmed | - | -",
        "mail | mail | We got it | - | - | -",
        "removed | - |  | captcha_shown | - | -",
        "refused | page | This job is closed | submit_refused | - | -",
        "page | page | Thank you | - | - | -",
    ] {
        assert!(proofs.iter().any(|line| line == proof), "{proof}");
    }
    let keys = [
        "id",
        "application_id",
        "title",
        "company",
        "person",
        "status",
        "settled_at",
    ];
    let about = lines(&page, &keys);
    for line in [
        "removed | - | Cook | Tideline | - | blocked | 39",
        "noted | a1 | AI Engineer | Halcyon | Mira K. | - | 71",
    ] {
        assert!(about.iter().any(|one| one == line), "{line}");
    }
    Ok(())
}

#[tokio::test]
async fn sends_list_says_not_sent_once_the_candidate_says_that_it_did_not_go_in() -> Outcome {
    let (_folder, app) = told().await?;
    let told = json!({ "run_id": "by-hand", "sent": false });
    let form = app.run("apply.settle", told).await;
    form.map_err(|code| format!("{code:?}"))?;
    let page = app
        .run("sends.list", json!({ "settled": "not_sent" }))
        .await
        .map_err(|code| format!("{code:?}"))?;
    let lines = lines(&page, &["id", "sent_at", "evidence_from"]);
    assert!(
        lines.contains(&"by-hand | 50 | user".to_owned()),
        "{lines:?}"
    );
    Ok(())
}

#[tokio::test]
async fn sends_list_still_lists_a_form_whose_run_is_not_kept() -> Outcome {
    let (_folder, app) = told().await?;
    app.sql("DELETE FROM operations").await?;
    let page = app
        .run("sends.list", json!({ "action": "submit" }))
        .await
        .map_err(|code| format!("{code:?}"))?;
    let lines = lines(&page, &["id", "started_by"]);
    assert_eq!(lines.len(), 12);
    let known: Vec<_> = lines.iter().filter(|line| !line.ends_with("| -")).collect();
    assert_eq!(known, ["by-hand | user"]);
    Ok(())
}

#[tokio::test]
async fn sends_list_filters_by_the_act_and_by_how_it_settled() -> Outcome {
    let (_folder, app) = told().await?;
    for (input, listed) in [
        (
            json!({ "action": "message" }),
            vec!["not-proven", "lost", "message"],
        ),
        (json!({ "action": "invite_with_note" }), vec!["noted"]),
        (json!({ "action": "invite" }), vec!["accepted", "bare"]),
        (
            json!({ "settled": "sent" }),
            vec![
                "accepted", "noted", "gone", "already", "no-steps", "both", "mail", "page",
            ],
        ),
        (
            json!({ "action": "submit", "settled": "not_sent" }),
            vec!["removed", "refused"],
        ),
        (json!({ "action": "invite", "settled": "not_sent" }), vec![]),
    ] {
        let page = app
            .run("sends.list", input.clone())
            .await
            .map_err(|code| format!("{code:?}"))?;
        assert_eq!(ids(&page), listed, "{input}");
        assert_eq!(page["total"], listed.len(), "{input}");
    }
    assert_eq!(
        app.run("sends.list", json!({ "settled": "lost" })).await,
        Err(ErrorCode::InvalidInput)
    );
    Ok(())
}

#[tokio::test]
async fn sends_list_shows_each_of_21_acts_of_1_millisecond_on_1_of_3_pages() -> Outcome {
    let (_folder, app) = told().await?;
    app.sql(
        "DELETE FROM referral_asks;
        DELETE FROM apply_runs;
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 21)
        INSERT INTO apply_runs (id, application_id, operation_id, status, source_url, clicks, started_at,
            submitted_at, ended_at)
        SELECT 'run-' || i, 'a1', 'by-app', 'not_submitted', 'u', 1, 10, NULL, 11 FROM n;",
    )
    .await?;
    let mut listed = Vec::new();
    for (offset, size) in [(0, 10), (10, 10), (20, 1), (30, 0)] {
        let page = app
            .run("sends.list", json!({ "offset": offset, "limit": 10 }))
            .await
            .map_err(|code| format!("{code:?}"))?;
        assert_eq!(
            (ids(&page).len(), &page["total"]),
            (size, &json!(21)),
            "{offset}"
        );
        listed.extend(ids(&page).into_iter().map(str::to_owned));
    }
    let mut by_id: Vec<_> = (1..=21).map(|at| format!("run-{at}")).collect();
    by_id.sort_by(|one, other| other.cmp(one));
    assert_eq!(
        listed, by_id,
        "none is missing, none shows twice, and the order is fixed"
    );
    Ok(())
}

#[tokio::test]
async fn sends_list_with_no_limit_answers_with_50() -> Outcome {
    let (_folder, app) = told().await?;
    app.sql(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 51)
        INSERT INTO apply_runs (id, application_id, operation_id, status, source_url, clicks, started_at,
            ended_at)
        SELECT 'run-' || i, 'a1', 'by-app', 'not_submitted', 'u', 1, 200, 201 FROM n;",
    )
    .await?;
    let page = app
        .run("sends.list", json!({}))
        .await
        .map_err(|code| format!("{code:?}"))?;
    assert_eq!((ids(&page).len(), &page["total"]), (50, &json!(69)));
    Ok(())
}
