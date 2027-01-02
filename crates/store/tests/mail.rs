use std::error::Error;

use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::mail::Provider;
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{
    Connection, MIGRATIONS, STATEMENTS, Store, StoreError, add_functions, applications, mail,
};
use rusqlite::StatementStatus;
use tempfile::TempDir;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const KEPT: &str = "
    INSERT INTO mail_account (id, address, host, port, is_picked, connected_at)
      VALUES (1, 'asha@mail.example', 'imap.mail.example', 993, 1, 1);
    INSERT INTO mail_folders VALUES ('INBOX', 7, 12);
    INSERT INTO mails (rowid, id, folder, uid_validity, uid, sender, sender_name, subject, received_at, kind, sorted_by, code)
      VALUES (4, 'receipt', 'INBOX', 7, 12, 'a@b.example', 'A', 'Thanks', 5, 'confirmation', 'rule', NULL),
             (2, 'code', 'INBOX', 7, 11, 'a@b.example', 'A', 'Your code', 5, 'verification', 'rule', '123456');
    INSERT INTO mail_applications SELECT 'receipt', id, 'user', 6 FROM applications;
    INSERT INTO application_events (id, application_id, kind, from_stage, to_stage, made_by, created_at, mail_id)
      SELECT 'move', id, 'stage_change', 'queued', 'applied', 'app', 5, 'receipt' FROM applications;";

const COUNT: &str = "
    CREATE TEMP TABLE many AS WITH RECURSIVE up (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM up LIMIT ?1)
      SELECT n FROM up";
/// 2 mails for each `n`, which no rule could sort, and an open read of 1 of them.
const UNSORTED: &str = "
    INSERT INTO mails (id, folder, server_id, sender, sender_name, subject, received_at, kind, sorted_by)
      SELECT printf('%036d', 2 * n + is_read), 'INBOX', 2 * n + is_read, 'a@b.example', 'A', 'News', n, 'unknown', 'rule'
      FROM many, (SELECT 0 AS is_read UNION SELECT 1);
    INSERT INTO mail_applications SELECT mails.id, applications.id, 'name', NULL FROM mails, applications;
    INSERT INTO operations (id, kind, state, requested_by, input, created_at)
      SELECT 'read ' || n, 'mail', 'queued', 'app', json_object('id', printf('%036d', 2 * n + 1)), n FROM many;";

/// Starts an application, and returns its id.
fn apply(db: &Connection) -> Result<Option<String>, StoreError> {
    let job = ManualJob {
        canonical_url: Some("https://jobs.example/1".to_owned()),
        content_hash: None,
        fingerprint: None,
        title: "Engineer".to_owned(),
        company: "Kelpie Pay".to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(db, &job, 1)?;
    applications::start(db, &job, RequestedBy::User, 1)
}

/// The steps that SQLite takes to find `many` mails for a model beside as many that it reads already.
fn steps_to_find(many: u32) -> Outcome<i32> {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS.concat())?;
    apply(&db)?;
    db.execute(COUNT, [many])?;
    db.execute_batch(UNSORTED)?;
    let statements = STATEMENTS.concat();
    let find = statements.iter().find(|sql| sql.contains("input ->> 'id'"));
    let mut find = db.prepare(find.ok_or("no such query")?)?;
    let found = find.query_map([None::<&str>], |row| row.get::<_, String>(0))?;
    assert_eq!(found.count(), usize::try_from(many)?);
    Ok(find.get_status(StatementStatus::VmStep))
}

#[test]
fn r10_13_4_times_the_mails_take_4_times_the_steps_to_find_what_a_model_can_read() -> Outcome {
    let (few, many) = (steps_to_find(100)?, steps_to_find(400)?);
    assert!(many < 5 * few, "{few} steps for 100, {many} for 400");
    Ok(())
}

#[tokio::test]
async fn r10_5_an_update_keeps_each_mail_its_application_its_move_and_how_far_a_folder_is_read()
-> Outcome {
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..31])?;
    let fill = |db: &Connection| {
        let application = apply(db)?;
        db.execute_batch(KEPT)?;
        Ok(application)
    };
    let application = old.write(fill).await?.ok_or("no application")?;
    old.close()?;

    let store = Store::open(folder.path())?;
    let cursor = store.read(|db| mail::cursor(db, "INBOX")).await?;
    assert_eq!(cursor.as_deref(), Some("7:12"));
    let (total, mails) = store.read(|db| mail::list(db, 10)).await?;
    let ids: Vec<_> = mails
        .iter()
        .map(|one| (&*one.id, &*one.server_id))
        .collect();
    assert_eq!(
        (total, ids),
        (2, vec![("receipt", "7:12"), ("code", "7:11")])
    );
    assert_eq!(mails[1].code.as_deref(), Some("123456"));
    assert_eq!(mails[0].beside[0].id, application);
    assert!(mails[0].moved_to.is_some());
    let broken = "SELECT count(*) FROM pragma_foreign_key_check";
    let broken = store.read(move |db| Ok(db.query_row(broken, [], |row| row.get::<_, i64>(0))?));
    assert_eq!(broken.await?, 0);
    Ok(())
}

#[tokio::test]
async fn r10_4_an_update_keeps_the_connected_mailbox_and_then_takes_one_at_microsoft() -> Outcome {
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..49])?;
    let whole = |db: &Connection| {
        let row = |row: &rusqlite::Row| {
            let values = (0..12).map(|at| Ok(format!("{:?}", row.get_ref(at)?)));
            values.collect::<Result<Vec<_>, _>>()
        };
        Ok(db.query_row("SELECT * FROM mail_account", [], row)?)
    };
    let fill = "INSERT INTO mail_account VALUES
        (1, 'imap', 'asha@mail.example', 'imap.mail.example', 993, 1, 'Jobs', 4, 5, 6, 'mail_refused', 3)";
    let before = old.write(move |db| {
        db.execute_batch(fill)?;
        whole(db)
    });
    let before = before.await?;
    old.close()?;

    let store = Store::open(folder.path())?;
    assert_eq!(store.read(whole).await?, before);
    let connect = |db: &Connection| {
        mail::disconnect(db)?;
        mail::connect(db, Provider::Microsoft, "asha@outlook.com", None, 7)?;
        mail::account(db)
    };
    let account = store.write(connect).await?.ok_or("no mailbox")?;
    assert_eq!(account.provider, Provider::Microsoft);
    Ok(())
}
