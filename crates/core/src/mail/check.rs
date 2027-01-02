use findsyoujobs_mail::mailbox::{Holds, Listed, Mailbox};
use findsyoujobs_mail::message::{Headers, Mail};
use findsyoujobs_mail::place::{self, Tracked, is_from_employer};
use findsyoujobs_mail::sort::{self, is_about_applying};
use findsyoujobs_store::mail::{self as rows, Account, Kind, New, Reads, Rule};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, StoreError, new_id};
use serde_json::json;

use super::{SORT, answered, close, open, sort::can_ask};
use crate::app::{NoInput, NoOutput};
use crate::applications::moved_by;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

/// The first check reads the mail of this many milliseconds.
const FIRST_READ: i64 = 30 * 24 * 60 * 60 * 1_000;

/// Reads the mail that came since the last check, and moves each application that a mail answers.
pub(crate) async fn run(run: OpCtx, _input: NoInput) -> Result<NoOutput, CoreError> {
    let ctx = &run.core;
    let Some((account, reads)) = ctx.store.read(rows::readable).await? else {
        return Ok(NoOutput {});
    };
    let read = tokio::select! {
        () = run.cancel.cancelled() => {
            return Err(CoreError::new(ErrorCode::Cancelled, "the check was cancelled"));
        }
        read = check(ctx, &account, &reads) => read,
    };
    let code = read.as_ref().err().map(|error| error.code().to_string());
    let now = ctx.clock.now();
    let keep = move |db: &Connection| match rows::is_current(db, &account)? {
        true => rows::checked(db, code.as_deref(), now),
        false => Ok(()),
    };
    ctx.store.write(keep).await?;
    read.map(|()| NoOutput {})
}

async fn check(ctx: &Ctx, account: &Account, reads: &Reads) -> Result<(), CoreError> {
    let mut mailbox = open(ctx, account).await?;
    let folders = match reads {
        Reads::Folder(name) => vec![name.clone()],
        Reads::All => every_folder(ctx, &mut mailbox).await?,
    };
    for folder in folders {
        Reader {
            ctx,
            account,
            mailbox: &mut mailbox,
            folder,
        }
        .read()
        .await?;
    }
    close(ctx, mailbox).await;
    Ok(())
}

/// The folders that hold every mail that came, spam too. A folder with all mail stands for the
/// others.
async fn every_folder(ctx: &Ctx, mailbox: &mut Mailbox) -> Result<Vec<String>, CoreError> {
    let folders = answered(ctx, mailbox.folders()).await?;
    let has_all = folders.iter().any(|folder| folder.holds == Holds::All);
    let is_read = |holds: Holds| match holds {
        Holds::All | Holds::Junk => true,
        Holds::Mail => !has_all,
        Holds::Own => false,
    };
    let read = folders.into_iter().filter(|folder| is_read(folder.holds));
    Ok(read.map(|folder| folder.name).collect())
}

struct Reader<'a> {
    ctx: &'a Ctx,
    account: &'a Account,
    mailbox: &'a mut Mailbox,
    folder: String,
}

impl Reader<'_> {
    async fn read(&mut self) -> Result<(), CoreError> {
        let ctx = self.ctx;
        let folder = self.folder.clone();
        let mut from = ctx.store.read(move |db| rows::cursor(db, &folder)).await?;
        let since = ctx.clock.now().saturating_sub(FIRST_READ);
        loop {
            let newer = self.mailbox.newer(&self.folder, from.as_deref(), since);
            let part = answered(ctx, newer).await?;
            let every = ctx.store.read(|db| rows::tracked(db, i64::MAX)).await?;
            let every = known(every);
            for listed in part.listed {
                if self.is_wanted(&listed.headers, &every)
                    && let Some(mail) =
                        answered(ctx, self.mailbox.mail(&self.folder, &listed.id)).await?
                {
                    self.keep(listed, mail).await?;
                }
            }
            if let Some(cursor) = part.cursor {
                let folder = self.folder.clone();
                self.write(move |db| rows::read_up_to(db, &folder, &cursor))
                    .await?;
            }
            if part.next.is_none() {
                return Ok(());
            }
            from = part.next;
            let next = rows::next_part(ctx.clock.now(), part.rest);
            ctx.clock.until(next).await;
        }
    }

    /// Whether the headers alone say that the mail may answer an application. The app opens no other
    /// mail.
    fn is_wanted(&self, headers: &Headers, every: &[Tracked]) -> bool {
        headers.sender != self.account.address.to_lowercase()
            && (headers.is_from_hiring()
                || is_from_employer(headers, every)
                || is_about_applying(&headers.subject))
    }

    async fn keep(&self, listed: Listed, mail: Mail) -> Result<(), CoreError> {
        let received_at = listed.received_at;
        let under_way = self
            .ctx
            .store
            .read(move |db| rows::tracked(db, received_at));
        let under_way = known(under_way.await?);
        let Some(new) = signal(&self.folder, listed, &mail, &under_way) else {
            return Ok(());
        };
        let now = self.ctx.clock.now();
        if new.kind != Kind::Unknown || new.beside.is_empty() {
            let id = new.id.clone();
            self.write(move |db| rows::take(db, &new, now).map(drop))
                .await?;
            return moved_by(self.ctx, id).await;
        }
        let account = self.account.clone();
        let input = json!({ "id": new.id });
        let claim = move |db: &Connection, _: &str| {
            let is_current = rows::is_current(db, &account)?;
            Ok(is_current && rows::take(db, &new, now)? && can_ask(db)?)
        };
        let runner = &self.ctx.runner;
        runner.submit_if(SORT, RequestedBy::App, input, claim).await
    }

    /// Writes, unless the candidate turned mail off or changed the mailbox since the check began.
    async fn write(
        &self,
        job: impl FnOnce(&Connection) -> Result<(), StoreError> + Send + 'static,
    ) -> Result<(), CoreError> {
        let account = self.account.clone();
        let write = move |db: &Connection| match rows::is_current(db, &account)? {
            true => job(db),
            false => Ok(()),
        };
        Ok(self.ctx.store.write(write).await?)
    }
}

/// What the app keeps of a mail, or `None` for a mail that says nothing about an application.
fn signal(folder: &str, listed: Listed, mail: &Mail, under_way: &[Tracked]) -> Option<New> {
    let placed = place::place(mail, under_way);
    let sorted = sort::sort(mail, listed.received_at);
    let kind = kind(sorted.kind);
    let is_known = listed.headers.is_from_hiring() || is_from_employer(&listed.headers, under_way);
    if !is_known
        && (placed.beside.is_empty() && kind == Kind::Unknown || kind == Kind::Verification)
    {
        return None;
    }
    let rule = |rule: place::Rule| match rule {
        place::Rule::Link => Rule::Link,
        place::Rule::Domain => Rule::Domain,
        place::Rule::Name => Rule::Name,
        place::Rule::Sender => Rule::Sender,
    };
    let beside = placed.beside.into_iter();
    Some(New {
        id: new_id(),
        message_id: listed.headers.message_id,
        folder: folder.to_owned(),
        server_id: listed.id,
        sender: listed.headers.sender,
        sender_name: listed.headers.sender_name,
        subject: listed.headers.subject,
        received_at: listed.received_at,
        kind,
        code: sorted.code,
        link: sorted.link.map(String::from),
        due_on: sorted.due_on,
        beside: beside.map(|(id, by)| (id, rule(by))).collect(),
        is_sure: placed.is_sure,
    })
}

fn kind(kind: sort::Kind) -> Kind {
    match kind {
        sort::Kind::Verification => Kind::Verification,
        sort::Kind::Confirmation => Kind::Confirmation,
        sort::Kind::Interview => Kind::Interview,
        sort::Kind::Assessment => Kind::Assessment,
        sort::Kind::Rejection => Kind::Rejection,
        sort::Kind::Offer => Kind::Offer,
        sort::Kind::Unknown => Kind::Unknown,
    }
}

fn known(rows: Vec<rows::Tracked>) -> Vec<Tracked> {
    let known = rows.into_iter().map(|row| Tracked {
        id: row.id,
        company: row.company,
        title: row.title,
        location: row.location,
        url: row.url,
        senders: row.senders,
    });
    known.collect()
}
