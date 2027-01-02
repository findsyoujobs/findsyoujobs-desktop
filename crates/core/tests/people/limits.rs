//! What the app does once the site shows a limit, or the candidate lowers one.

use findsyoujobs_core::event::Event;
use findsyoujobs_store::people::{Pause, Signal, pause};

use super::*;

const WEEK: Duration = Duration::from_hours(7 * 24);

fn counted(app: &App, meter: Meter, times: usize) -> impl Future<Output = Outcome> {
    let (store, now) = (Arc::clone(&app.ctx.store), app.ctx.clock.now());
    let all =
        move |db: &Connection| (0..times).try_for_each(|_| spend(db, meter.name(), None, now));
    async move { Ok(store.write(all).await?) }
}

fn stop(signal: Signal, meter: Option<Meter>, now: i64, until_at: Option<i64>) -> Pause {
    Pause {
        signal,
        meter: meter.map(|meter| meter.name().to_owned()),
        counted: json!([{ "meter": "invites", "window": "day", "count": 12 }]),
        wait_ms: until_at.map_or(0, |until| until - now),
        started_at: now,
        until_at,
        cleared_at: None,
    }
}

/// A search for one more job. An ask that is due goes first, so each one has had its turn when this ends.
async fn another_search_ends(app: &App, title: &str) -> Outcome {
    app.site.on("people", nobody());
    app.start_for(title).await?;
    app.until("referrals.list", |list| {
        let mut jobs = list["jobs"].as_array().into_iter().flatten();
        jobs.any(|job| job["title"] == title && job["is_searched"] == true)
    })
    .await?;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_6_a_limit_that_comes_while_an_invite_is_on_its_way_stops_its_click() -> Outcome {
    for by_hand in [true, false] {
        let app = App::in_chrome().await?;
        counted(&app, Meter::Invites, 5).await?;
        let go = Arc::new(Notify::new());
        app.site.on("people", one_person(2));
        app.site
            .on("invite", Says::Held(Arc::clone(&go), Box::new(sent(BARE))));
        app.start().await?;
        app.stand(&[("Omar S.", "queued")]).await?;
        app.seam.run(FIRST);
        app.until("referrals.list", |_| app.site.times("invite") == 1)
            .await?;
        if by_hand {
            let limit = json!({ "meter": "invites", "span": "day", "most": 5 });
            app.call("people.set", json!({ "limit": limit })).await?;
        } else {
            let now = app.ctx.clock.now();
            let limit = stop(Signal::Limit, Some(Meter::Invites), now, Some(now + 1));
            app.ctx.store.write(move |db: &_| pause(db, &limit)).await?;
        }
        go.notify_one();
        assert_eq!(app.failed("people_send").await?, "people_paused");
        let job = app.stand(&[("Omar S.", "queued")]).await?;
        assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], Value::Null);
        assert_eq!(app.used().await?, [5, 0], "by hand: {by_hand}");
        let refused = locked(&app.site.refused).join("");
        assert!(refused.contains("invites"), "{refused}");
        app.end().await?;
    }
    Ok(())
}

#[tokio::test]
async fn r12_5_a_limit_that_comes_while_a_search_is_on_its_way_stops_it() -> Outcome {
    let app = App::connected().await?;
    let go = Arc::new(Notify::new());
    let meter = Meter::Searches;
    let people = Vec::new();
    let search = Says::After(vec![Act::Spend { meter }], Ok(Found::People { people }));
    app.site
        .on("people", Says::Held(Arc::clone(&go), Box::new(search)));
    app.start().await?;
    app.until("referrals.list", |_| app.site.times("people") == 1)
        .await?;
    counted(&app, meter, 1).await?;
    locked(&app.site.budgets)[3].most = 1;
    go.notify_one();
    assert_eq!(app.failed("people_find").await?, "people_paused");
    let now = app.ctx.clock.now();
    let spends = app.ctx.store.read(move |db: &_| spends(db, now)).await?;
    assert_eq!(spends.len(), 1, "{spends:?}");
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_6_a_limit_on_a_later_page_takes_no_count_back() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", one_person(2));
    let limit = Err(Fault::LimitReached { for_ms: None });
    app.site.on("invite", after_a_send(NOTED, limit));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    let account = app
        .until("people.get", |account| account["pauses"] != json!([]))
        .await?;
    assert_eq!(account["pauses"][0]["meter"], "invites");
    app.stand(&[("Omar S.", "checking")]).await?;
    assert_eq!(app.used().await?, [1, 1]);
    app.site.on("is_invited", Says::Now(it_is_out()));
    app.seam.run(MINUTE * 10);
    app.stand(&[("Omar S.", "invite_sent")]).await?;
    assert_eq!(app.used().await?, [1, 1]);
    app.end().await
}

#[tokio::test]
async fn r12_7_a_look_with_no_answer_comes_again_after_10_minutes_and_3_times_at_most() -> Outcome {
    let changed = || {
        let wanted = "listed()".to_owned();
        Says::Now(Err(Fault::PageChanged { wanted }))
    };
    type End = (&'static str, fn() -> Says, Value);
    let ends: [End; 4] = [
        ("a limit", || limit(None), json!("invites")),
        ("a changed page", changed, Value::Null),
        ("a cancel", || Says::Now(Err(Fault::Cancelled)), Value::Null),
        (
            "a module that dies",
            || Says::PanicsAfter(Vec::new()),
            Value::Null,
        ),
    ];
    for (name, end, stopped) in ends {
        let app = App::connected().await?;
        app.site.on("people", one_person(2));
        app.start().await?;
        app.stand(&[("Omar S.", "queued")]).await?;
        app.until_no_run_goes_on().await?;
        let now = app.ctx.clock.now();
        let out = move |db: &Connection| {
            let ask = asks(db)?.remove(0);
            sending(db, &ask.id, &[Meter::Invites.name()], now)
        };
        assert!(app.ctx.store.write(out).await?);
        app.ctx.events.send(Event::PeopleChanged)?;
        for look in 1..=3 {
            app.site.on("is_invited", end());
            app.seam.run(MINUTE * 10);
            app.until("people.get", |_| app.site.times("is_invited") >= look)
                .await?;
            another_search_ends(&app, &format!("Engineer {look}")).await?;
            assert_eq!(app.site.times("is_invited"), look, "{name}");
        }
        app.stand(&[("Omar S.", "not_confirmed")]).await?;
        assert_eq!(app.used().await?, [1, 0], "{name}");
        let account = app.call("people.get", json!({})).await?;
        assert_eq!(account["pauses"][0]["meter"], stopped, "{name}");
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_7_after_a_limit_an_invite_waits_until_the_site_was_read_with_no_limit() -> Outcome {
    let detail = "503".to_owned();
    for (read, wait) in [
        (Fault::Transient { detail }, HOUR),
        (Fault::LimitReached { for_ms: None }, WEEK),
    ] {
        let app = App::in_chrome().await?;
        app.site.on("people", one_person(2));
        app.site.on("invite", limit_after_a_send(NOTED));
        app.site.on("invite", sent(NOTED));
        app.start().await?;
        app.stand(&[("Omar S.", "queued")]).await?;
        app.seam.run(FIRST);
        app.until("people.get", |account| account["pauses"] != json!([]))
            .await?;
        app.until_no_run_goes_on().await?;
        app.site.on("session", Says::Now(Err(read)));
        app.seam.run(WEEK);
        app.failed("people_check").await?;
        another_search_ends(&app, "Data Engineer").await?;
        assert_eq!(app.site.times("invite"), 1);
        let account = app.call("people.get", json!({})).await?;
        assert_eq!(account["pauses"][0]["meter"], "invites");
        assert_eq!(account["pauses"][1], Value::Null);
        if wait > HOUR {
            app.seam.run(HOUR);
            another_search_ends(&app, "Platform Engineer").await?;
            assert_eq!(app.site.times("session"), 1);
        }

        app.site.on("session", signed_in());
        app.seam.run(wait);
        app.stand(&[("Omar S.", "invite_sent")]).await?;
        assert_eq!(app.site.times("session"), 2);
        app.end().await?;
    }
    Ok(())
}

#[tokio::test]
async fn r12_7_the_strip_has_no_room_and_no_day_before_the_end_of_a_pause() -> Outcome {
    let (day, week) = (
        i64::try_from(DAY.as_millis())?,
        i64::try_from(WEEK.as_millis())?,
    );
    for (signal, meter, lasts, is_paused, free_in) in [
        (
            Signal::Limit,
            Some(Meter::Invites),
            Some(week),
            [false, true, false],
            Some(week),
        ),
        (Signal::Throttled, None, Some(1), [true; 3], Some(day)),
        (Signal::Restricted, None, None, [true; 3], None),
    ] {
        let app = App::connected().await?;
        counted(&app, Meter::Invites, 12).await?;
        let now = app.ctx.clock.now();
        let stop = stop(signal, meter, now, lasts.map(|lasts| now + lasts));
        app.ctx.store.write(move |db: &_| pause(db, &stop)).await?;
        let account = app.call("people.get", json!({})).await?;
        let of_all: Vec<_> = account["meters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| one["is_paused"].clone())
            .collect();
        assert_eq!(of_all, is_paused, "{signal}");
        let free_at = free_in.map(|wait| now + wait);
        assert_eq!(account["meters"][1]["free_at"], json!(free_at), "{signal}");
        let window = json!({ "span": "day", "used": 12, "most": 10, "usual": 13, "own": null });
        assert_eq!(account["meters"][1]["windows"][0], window, "{signal}");
    }
    Ok(())
}

#[tokio::test]
async fn r12_7_a_restriction_for_good_ends_at_no_time() -> Outcome {
    let app = App::connected().await?;
    let for_good = Fault::Restricted {
        for_ms: None,
        is_final: true,
    };
    let id = a_stopped_search(&app, Says::Now(Err(for_good))).await?;
    let asked = app.site.asked();
    app.seam.run(DAY * 40);
    app.until("people.get", |_| true).await?;
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["pauses"][0]["until"], Value::Null);
    for (action, input) in [
        ("referrals.discover", json!({ "id": id })),
        ("people.check", json!({})),
    ] {
        let refused = app.refused(action, input).await?;
        assert_eq!(refused, ErrorCode::PeoplePaused, "{action}");
    }
    assert_eq!(app.site.asked(), asked);
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_5_a_disconnect_forgets_no_count() -> Outcome {
    let app = App::in_chrome().await?;
    counted(&app, Meter::Invites, 13).await?;
    app.call("people.disconnect", json!({})).await?;
    app.sign_in().await?;
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["meters"][1]["windows"][0]["used"], 13);
    app.end().await
}
