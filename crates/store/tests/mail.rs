use std::error::Error;

use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, MIGRATIONS, Store, applications, mail};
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

#[tokio::test]
async fn r10_5_an_update_keeps_each_mail_its_application_its_move_and_how_far_a_folder_is_read()
-> Outcome {
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..31])?;
    let fill = |db: &Connection| {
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
        let application = applications::start(db, &job, RequestedBy::User, 1)?;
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
