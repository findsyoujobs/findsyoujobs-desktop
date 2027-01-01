//! What `sends.list` says of every form, invite and message that went out.

use super::*;

/// 1 application with a run for each way a form can end, and an ask for each way an ask can.
const STORY: &str = "
    INSERT INTO jobs (id, content_hash, title, company, source, origin, ingested_at, feed_since)
    VALUES ('j1', 'h1', 'AI Engineer', 'Halcyon', 'lever', 'scan', 0, 0),
        ('j2', 'h2', 'Cook', 'Tideline', 'lever', 'scan', 0, 0),
        ('j3', 'h3', 'Pilot', 'Northwind', 'lever', 'scan', 0, 0),
        ('j4', 'h4', 'Nurse', 'Kelpie', 'lever', 'scan', 0, 0);
    INSERT INTO applications (id, job_id, stage, origin, removed_at)
    VALUES ('a1', 'j1', 'applied', 'discovered', NULL), ('a2', 'j2', 'queued', 'discovered', 5),
        ('a3', 'j3', 'applied', 'discovered', NULL), ('a4', 'j4', 'applied', 'discovered', NULL);
    INSERT INTO operations (id, kind, requested_by, state, input, created_at, finished_at)
    VALUES ('by-user', 'apply', 'user', 'succeeded', '{}', 0, 1),
        ('by-casey', 'apply', 'agent', 'succeeded', '{}', 0, 1),
        ('by-app', 'apply', 'app', 'failed', '{}', 0, 1);
    INSERT INTO apply_runs (id, application_id, operation_id, status, code, detail, source_url,
        evidence_from, evidence, clicks, sends, started_at, submitted_at, ended_at)
    VALUES ('page', 'a1', 'by-user', 'submitted', NULL, '', 'u', 'page', 'Thank you', 1, 1, 0, 10, 11),
        ('refused', 'a1', 'by-casey', 'not_submitted', 'submit_refused', 'This job is closed', 'u',
            'page', '', 1, 1, 0, 20, 21),
        ('removed', 'a2', 'by-app', 'blocked', 'captcha_shown', '', 'u', NULL, '', 1, 1, 0, 30, 31),
        ('mail', 'a3', 'by-app', 'submitted', NULL, '', 'u', 'mail', 'We got it', 1, 1, 0, 40, 41),
        ('by-hand', 'a4', 'gone', 'unconfirmed', 'submit_unconfirmed', '', 'u', NULL, '', 0, 1, 0, 50, 51),
        ('never', 'a1', 'by-app', 'failed', 'form_stuck', '', 'u', NULL, '', 0, 1, 0, NULL, 61),
        ('test', 'a1', 'by-app', 'failed', 'stopped_before_submit', '', 'u', NULL, '', 0, 0, 0, NULL, 62);
    INSERT INTO contacts (id, handle, name, headline, place, found_at)
    VALUES ('c1', 'mira', 'Mira K.', '', '', 0), ('c2', 'dev', 'Dev P.', '', '', 0),
        ('c3', 'rhea', 'Rhea N.', '', '', 0);
    INSERT INTO referrals (application_id, wanted_at) VALUES ('a1', 0);
    INSERT INTO referral_asks (id, application_id, contact_id, kind, text, state, why, created_at,
        due_at, sent_at, settled_at)
    VALUES ('noted', 'a1', 'c1', 'invite', 'Hello', 'sent', NULL, 0, 0, 70, 71),
        ('bare', 'a1', 'c2', 'invite', '', 'unconfirmed', NULL, 0, 0, 80, 81),
        ('message', 'a1', 'c1', 'message', 'Hello', 'sending', NULL, 0, 0, 90, NULL),
        ('stopped', 'a1', 'c3', 'invite', '', 'cancelled', 'stopped', 0, 0, NULL, 95),
        ('lost', 'a1', 'c3', 'message', 'Hello', 'not_sent', 'not_there', 0, 0, 100, 101);";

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

#[tokio::test]
async fn sends_list_says_who_started_each_act_how_it_settled_and_what_proves_it() -> Outcome {
    let (_folder, app) = told().await?;
    let page = app
        .run("sends.list", json!({}))
        .await
        .map_err(|code| format!("{code:?}"))?;
    let rows: Vec<Value> = page["sends"]
        .as_array()
        .ok_or("no list")?
        .iter()
        .map(|send| {
            let keys = [
                "id",
                "action",
                "started_by",
                "settled",
                "evidence_from",
                "words",
                "code",
                "why",
            ];
            keys.iter().map(|key| send[key].clone()).collect()
        })
        .collect();
    assert_eq!(
        rows,
        [
            json!([
                "lost",
                "message",
                "app",
                "not_sent",
                null,
                "",
                null,
                "not_there"
            ]),
            json!([
                "message",
                "message",
                "app",
                "not_confirmed",
                null,
                "",
                null,
                null
            ]),
            json!([
                "bare",
                "invite",
                "app",
                "not_confirmed",
                null,
                "",
                null,
                null
            ]),
            json!([
                "noted",
                "invite_with_note",
                "app",
                "sent",
                null,
                "",
                null,
                null
            ]),
            json!([
                "by-hand",
                "submit",
                "user",
                "not_confirmed",
                null,
                "",
                "submit_unconfirmed",
                null
            ]),
            json!([
                "mail",
                "submit",
                "app",
                "sent",
                "mail",
                "We got it",
                null,
                null
            ]),
            json!([
                "removed",
                "submit",
                "app",
                "not_sent",
                null,
                "",
                "captcha_shown",
                null
            ]),
            json!([
                "refused",
                "submit",
                "agent",
                "not_sent",
                "page",
                "This job is closed",
                "submit_refused",
                null
            ]),
            json!([
                "page",
                "submit",
                "user",
                "sent",
                "page",
                "Thank you",
                null,
                null
            ]),
        ],
        "no form that never reached Submit, no test run and no stopped ask"
    );
    assert_eq!(page["total"], 9);
    let statuses: Vec<_> = page["sends"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|send| send["status"].as_str())
        .collect();
    assert_eq!(
        statuses,
        [
            "unconfirmed",
            "submitted",
            "blocked",
            "not_submitted",
            "submitted"
        ],
        "an ask has none"
    );
    let of = |id: &str| {
        page["sends"]
            .as_array()
            .and_then(|sends| sends.iter().find(|send| send["id"] == id))
    };
    let removed = of("removed").ok_or("no removed")?;
    assert_eq!(
        (
            &removed["application_id"],
            &removed["title"],
            &removed["company"],
            &removed["person"]
        ),
        (
            &Value::Null,
            &json!("Cook"),
            &json!("Tideline"),
            &Value::Null
        )
    );
    let noted = of("noted").ok_or("no noted")?;
    assert_eq!(
        (
            &noted["application_id"],
            &noted["company"],
            &noted["person"],
            &noted["sent_at"],
            &noted["settled_at"]
        ),
        (
            &json!("a1"),
            &json!("Halcyon"),
            &json!("Mira K."),
            &json!(70),
            &json!(71)
        )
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
    let starters: Vec<_> = page["sends"]
        .as_array()
        .ok_or("no list")?
        .iter()
        .map(|send| &send["started_by"])
        .collect();
    assert_eq!(
        starters,
        [
            &json!("user"),
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null
        ]
    );
    Ok(())
}

#[tokio::test]
async fn sends_list_filters_by_the_act_and_by_how_it_settled() -> Outcome {
    let (_folder, app) = told().await?;
    for (input, listed) in [
        (json!({ "action": "message" }), vec!["lost", "message"]),
        (json!({ "action": "invite_with_note" }), vec!["noted"]),
        (json!({ "action": "invite" }), vec!["bare"]),
        (json!({ "settled": "sent" }), vec!["noted", "mail", "page"]),
        (
            json!({ "action": "submit", "settled": "not_sent" }),
            vec!["removed", "refused"],
        ),
        (json!({ "action": "invite", "settled": "sent" }), vec![]),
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
        SELECT 'run-' || i, 'a1', 'by-app', 'not_submitted', 'u', 1, 0, 10, 11 FROM n;",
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
