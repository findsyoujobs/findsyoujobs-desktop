use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, call};
use findsyoujobs_store::jobs::{self, ScannedJob, Score};
use findsyoujobs_store::mail::{self, Kind, Rule};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, Store, StoreError, applications};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{NOW, Outcome, job};

const DAY: Duration = Duration::from_hours(24);

struct Days {
    ctx: Ctx,
    hands: Seam,
    _folder: TempDir,
}

impl Days {
    async fn new() -> Outcome<Self> {
        let folder = TempDir::new()?;
        let store = Arc::new(Store::open(folder.path())?);
        let (clock, hands) = Clock::seam(NOW, 0);
        let ctx = Ctx::new(PathBuf::new(), store, Arc::new(clock))?;
        let resume = "INSERT INTO resume (id, markdown, version, source_format, updated_at)
            VALUES (1, '# Asha', 1, 'typed', 0);";
        ctx.store.write(|db| Ok(db.execute_batch(resume)?)).await?;
        Ok(Self {
            ctx,
            hands,
            _folder: folder,
        })
    }

    /// Ends the first scan at `at`.
    async fn scanned(&self, at: i64) -> Result<(), StoreError> {
        let end = move |db: &Connection| {
            let scan = "INSERT INTO operations (id, kind, requested_by, state, input, result, created_at, finished_at)
                VALUES ('first', 'scan', 'app', 'succeeded', '{}', '{\"boards\":[],\"titles\":[],\"places\":[]}', ?1, ?1)";
            db.execute(scan, [at])?;
            Ok(())
        };
        self.ctx.store.write(end).await
    }

    async fn nudge(&self) -> Outcome<Value> {
        let today = call(ACTIONS, self.ctx.clone(), "nudges.next", json!({})).await?;
        Ok(today["nudge"].clone())
    }

    /// Keeps a job that a scan found now, with its score if a model gave it one.
    async fn found(&self, title: &str, score: Option<u8>) -> Result<String, StoreError> {
        let (job, now) = (job(title), self.ctx.clock.now());
        let keep = move |db: &Connection| {
            let recent = ScannedJob {
                posted_at: Some(now),
                ..job
            };
            let id = jobs::insert(db, &recent, now)?;
            if let Some(score) = score {
                let score = Score {
                    score,
                    reasons: json!([]),
                    factors: json!([]),
                    breakdown_md: String::new(),
                    model: "a-model".to_owned(),
                    scored_at: now,
                    resume_version: 1,
                    posting_version: 1,
                };
                jobs::set_score(db, &id, &score)?;
            }
            Ok(id)
        };
        self.ctx.store.write(keep).await
    }

    /// Keeps a mail that came now about a job the user applied to, and returns the application.
    async fn mail(&self, kind: Kind) -> Outcome<String> {
        let id = self.found(&format!("{kind}-job"), None).await?;
        let now = self.ctx.clock.now();
        let keep = move |db: &Connection| {
            let Some(application) = applications::start(db, &id, RequestedBy::User, now)? else {
                return Ok(None);
            };
            let mail = mail::New {
                id: format!("mail-{kind}"),
                message_id: None,
                folder: "INBOX".to_owned(),
                server_id: format!("7:{kind}"),
                sender: "talent@kelpie.example".to_owned(),
                sender_name: "Kelpie Pay".to_owned(),
                subject: format!("Your {kind}"),
                received_at: now,
                kind,
                code: None,
                link: None,
                due_on: None,
                beside: vec![(application.clone(), Rule::Name)],
                is_sure: true,
            };
            assert!(mail::take(db, &mail, now)?, "the app has this mail");
            Ok(Some(application))
        };
        let application = self.ctx.store.write(keep).await?;
        Ok(application.ok_or("the role has an application already")?)
    }
}

#[tokio::test]
async fn r13_13_a_nudge_shows_once_a_day_and_never_repeats_its_key() -> Outcome {
    let days = Days::new().await?;
    days.scanned(NOW - 1).await?;
    let new = |number| json!({ "type": "new_jobs", "number": number });
    let fit = |id: &str, title: &str, score| json!({ "type": "great_fit", "job_id": id, "title": title, "company": "Kelpie Pay", "score": score });
    let application = days.mail(Kind::Interview).await?;
    let engineer = days.found("Data-engineer", Some(91)).await?;
    let reply = json!({ "type": "reply", "application_id": application, "company": "Kelpie Pay" });
    assert_eq!(days.nudge().await?, reply);
    assert_eq!(days.nudge().await?, Value::Null, "1 a day");

    days.hands.run(DAY);
    let look = days.nudge().await?;
    assert_eq!(
        look,
        fit(&engineer, "Data-engineer", 91),
        "the reply had its nudge"
    );

    days.hands.run(DAY);
    let scientist = days.found("Data-scientist", Some(95)).await?;
    days.found("Cook", Some(40)).await?;
    assert_eq!(days.nudge().await?, fit(&scientist, "Data-scientist", 95));

    days.hands.run(DAY);
    assert_eq!(days.nudge().await?, new(2), "the great fit had its nudge");

    days.hands.run(DAY);
    assert_eq!(days.nudge().await?, Value::Null, "nothing is new");
    days.found("Clerk", None).await?;
    days.found("Baker", Some(84)).await?;
    let look = days.nudge().await?;
    assert_eq!(look, new(2), "a look with no news leaves the day free");

    days.hands.run(DAY);
    assert_eq!(
        days.nudge().await?,
        Value::Null,
        "both jobs had their nudge"
    );
    days.found("Tailor", None).await?;
    assert_eq!(days.nudge().await?, new(1));
    Ok(())
}

#[tokio::test]
async fn r13_13_the_jobs_of_the_first_scan_are_not_new_and_a_great_fit_among_them_is_told()
-> Outcome {
    let days = Days::new().await?;
    days.found("Cook", None).await?;
    assert_eq!(
        days.nudge().await?,
        Value::Null,
        "the first scan still runs"
    );
    days.scanned(NOW).await?;
    assert_eq!(days.nudge().await?, Value::Null, "there was no yesterday");
    let engineer = days.found("Data-engineer", Some(91)).await?;
    assert_eq!(days.nudge().await?["job_id"], engineer);
    Ok(())
}

#[tokio::test]
async fn r13_13_an_old_mail_a_rejection_a_mail_the_user_saw_and_an_old_score_make_no_nudge()
-> Outcome {
    let days = Days::new().await?;
    days.scanned(NOW - 1).await?;
    days.mail(Kind::Interview).await?;
    days.hands.run(DAY * 2);
    days.mail(Kind::Rejection).await?;
    let seen = days.mail(Kind::Offer).await?;
    let now = days.ctx.clock.now();
    let see = move |db: &Connection| mail::see(db, &seen, now);
    days.ctx.store.write(see).await?;
    days.found("Data-engineer", Some(91)).await?;
    let change = "UPDATE resume SET major_version = 2";
    days.ctx
        .store
        .write(|db| Ok(db.execute_batch(change)?))
        .await?;
    let new = json!({ "type": "new_jobs", "number": 1 });
    assert_eq!(days.nudge().await?, new);
    Ok(())
}
