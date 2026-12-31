//! The operations that work on the site, 1 at a time, and what each answer of the site changes
//! (`coding-agent/specs/12-linkedin-plugin.md`, R12.6 to R12.10, R12.14).

use findsyoujobs_people::{Ask as Want, Card, Fault, Found, Line, Outcome, Person, Talk, Why};
use findsyoujobs_store::people::{
    self as store, AccountState, Ask, AskKind, AskState, Employer, Referral, Signal,
};
use findsyoujobs_store::{Connection, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::limits::{self, Shown};
use super::plan::{ALREADY_CONNECTED, LOOK_AGAIN_MS, meter};
use super::site;
use super::{changed, employer, words};
use crate::app::{NoInput, NoOutput};
use crate::applications::ApplicationInput;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

const DAY_MS: i64 = 24 * 60 * 60 * 1_000;
/// The first ask after a sign-in waits this long, so the account does not start with one.
const AFTER_SIGN_IN_MS: i64 = 20 * 60 * 1_000;
/// A send that broke after its point of no return gives no rest of its own, so the next one waits for the
/// longest rest between 2 sends (R12.11).
const LONGEST_REST_MS: i64 = 15 * 60 * 1_000;
/// How often the app looks for an ask that may have gone out before it says that nobody can tell.
const MOST_LOOKS: u32 = 3;
/// How much of a reply the app keeps.
const MOST_QUOTE: usize = 200;

/// The input of a run about 1 ask.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AboutAsk {
    pub ask_id: String,
}

/// Reads whether the session works, which ends each pause whose time is over.
pub(crate) async fn check(run: OpCtx, _input: NoInput) -> Result<NoOutput, CoreError> {
    session(&run, Want::Session).await
}

/// Shows the candidate the site's sign-in page until they are through.
pub(crate) async fn sign_in(run: OpCtx, _input: NoInput) -> Result<NoOutput, CoreError> {
    session(&run, Want::SignIn).await
}

async fn session(run: &OpCtx, want: Want) -> Result<NoOutput, CoreError> {
    let Found::Session { name } = asked(run, want, None).await? else {
        return Err(off_script("a session"));
    };
    let now = run.core.clock.now();
    let keep = move |db: &Connection| {
        let mut account = store::account(db)?;
        let state = match account.state {
            AccountState::Checkpoint | AccountState::ToContinue => AccountState::ToContinue,
            _ => AccountState::Connected,
        };
        if account.state != state {
            account.state = state;
            account.state_since = now;
            account.next_send_at = account.next_send_at.max(now + AFTER_SIGN_IN_MS);
        }
        account.name = name;
        account.checked_at = Some(now);
        store::set_account(db, &account)?;
        store::clear_pauses(db, now)
    };
    run.core.store.write(keep).await?;
    changed(&run.core);
    Ok(NoOutput {})
}

/// Finds people at the company of 1 application, by the job's title first and anybody there when that finds
/// nobody. It stops at the question which company it is, and the answer starts the next search.
pub(crate) async fn find(run: OpCtx, input: ApplicationInput) -> Result<NoOutput, CoreError> {
    let id = input.id.clone();
    let read = move |db: &Connection| {
        let mut referrals = store::referrals(db)?.into_iter();
        let Some(referral) = referrals.find(|referral| referral.application_id == id) else {
            return Ok(None);
        };
        let key = employer::key(&referral);
        let known = store::employers(db)?.into_iter().find(|one| one.key == key);
        Ok(Some((referral, known)))
    };
    let Some((referral, known)) = run.core.store.read(read).await? else {
        return Err(CoreError::new(ErrorCode::UnknownApplication, input.id));
    };
    let known = match known {
        Some(known) => Some(known),
        None => look_up(&run, &referral).await?,
    };
    let company = match known {
        Some(Employer {
            picked_at: None, ..
        }) => return Ok(NoOutput {}),
        Some(known) => known.handle,
        None => None,
    };
    let mut people = Vec::new();
    if let Some(company) = company {
        let want = Want::People {
            company,
            roles: vec![referral.title.clone(), String::new()],
            page: referral.next_page,
        };
        let found = asked(&run, want, None).await?;
        let Found::People { people: found } = found else {
            return Err(off_script("people"));
        };
        people.extend(found.into_iter().map(|card| person(card, &referral.title)));
    }
    let now = run.core.clock.now();
    let keep = move |db: &Connection| store::found(db, &referral.application_id, &people, now);
    run.core.store.write(keep).await?;
    changed(&run.core);
    Ok(NoOutput {})
}

/// Reads which companies of the site the employer could be, and keeps what they say.
async fn look_up(run: &OpCtx, referral: &Referral) -> Result<Option<Employer>, CoreError> {
    let name = referral.company.clone();
    let found = asked(run, Want::Companies { name }, None).await?;
    let Found::Companies { companies } = found else {
        return Err(off_script("companies"));
    };
    let known = employer::read(referral, companies, run.core.clock.now());
    if let Some(known) = known.clone() {
        let keep = move |db: &Connection| store::set_employer(db, &known);
        run.core.store.write(keep).await?;
        changed(&run.core);
    }
    Ok(known)
}

fn person(card: Card, title: &str) -> store::Found {
    store::Found {
        role: words::role(&card.headline, title),
        handle: card.person.handle,
        name: card.person.name,
        headline: card.headline,
        place: card.place,
        degree: card.degree,
        is_invited: card.is_invited,
    }
}

/// Sends 1 ask, or looks for one that may have gone out. It never sends an ask twice.
pub(crate) async fn send(run: OpCtx, input: AboutAsk) -> Result<NoOutput, CoreError> {
    let id = input.ask_id;
    let of = id.clone();
    let read = move |db: &Connection| {
        let Some(ask) = store::get_ask(db, &of)? else {
            return Ok(None);
        };
        let mut people = store::people(db)?.into_iter();
        let person = people.find(|person| person.contact_id == ask.contact_id);
        Ok(person.map(|person| (ask, person)))
    };
    let Some((ask, person)) = run.core.store.read(read).await? else {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("no ask is {id}"),
        ));
    };
    let person = Person {
        handle: person.handle,
        name: person.name,
    };
    let text = ask.text.clone();
    let want = match (ask.state, ask.kind) {
        (AskState::Queued, AskKind::Invite) => Want::Invite {
            person,
            note: Some(text).filter(|text| !text.is_empty()),
        },
        (AskState::Queued, AskKind::Message) => Want::Message { person, text },
        (AskState::Sending, AskKind::Invite) => Want::IsInvited { person },
        (AskState::Sending, AskKind::Message) => Want::IsMessaged { person, text },
        _ => return Ok(NoOutput {}),
    };
    let Found::Settled { outcome, rest_ms } = asked(&run, want, Some(&ask)).await? else {
        return Err(off_script("how an ask ended"));
    };
    let now = run.core.clock.now();
    let keep = move |db: &Connection| settle(db, &ask, &outcome, rest_ms, now);
    run.core.store.write(keep).await?;
    changed(&run.core);
    Ok(NoOutput {})
}

/// Keeps how a try to send, or a look at the site, ended.
fn settle(
    db: &Connection,
    ask: &Ask,
    outcome: &Outcome,
    rest_ms: u64,
    now: i64,
) -> Result<(), StoreError> {
    let state = store::get_ask(db, &ask.id)?.map(|ask| ask.state);
    match outcome {
        Outcome::Sent => store::sent(db, &ask.id, now)?,
        Outcome::NotSent { why: Why::NotThere } | Outcome::Unconfirmed => look_again(db, ask, now)?,
        Outcome::NotSent {
            why: Why::DraftInTheWay,
        } => store::put_off(db, &ask.id, now + DAY_MS)?,
        Outcome::NotSent { why } => store::not_sent(db, &ask.id, word(*why), now)?,
    }
    if state == Some(AskState::Sending) && ask.state == AskState::Queued {
        let mut account = store::account(db)?;
        account.next_send_at = now.saturating_add(i64::try_from(rest_ms).unwrap_or(i64::MAX));
        store::set_account(db, &account)?;
    }
    Ok(())
}

/// A send that the site shows no trace of right after the click may still arrive, so only a later look
/// counts.
fn look_again(db: &Connection, ask: &Ask, now: i64) -> Result<(), StoreError> {
    if ask.state == AskState::Sending {
        store::read_again(db, &ask.id, now + LOOK_AGAIN_MS, MOST_LOOKS, now)?;
    }
    Ok(())
}

/// The store's word for why nothing went out.
fn word(why: Why) -> &'static str {
    match why {
        Why::AsksForEmail => "asks_for_email",
        Why::NoInvite => "no_invite",
        Why::AlreadyInvited => "already_invited",
        Why::AlreadyConnected => ALREADY_CONNECTED,
        Why::NotConnected => "not_connected",
        Why::DraftInTheWay => "draft_in_the_way",
        Why::NotThere => "not_there",
    }
}

/// Reads who accepted, and what the people the app asked wrote since.
pub(crate) async fn read(run: OpCtx, _input: NoInput) -> Result<NoOutput, CoreError> {
    let found = asked(&run, Want::Inbox, None).await?;
    let Found::Inbox { talks, accepted } = found else {
        return Err(off_script("the inbox"));
    };
    let now = run.core.clock.now();
    let keep = move |db: &Connection| {
        store::accepted(db, &accepted, now)?;
        asked_people(db)
    };
    let people = run.core.store.write(keep).await?;
    let wrote: Vec<_> = talks.iter().filter(|talk| !talk.is_ours).collect();
    let people = people.iter().filter_map(|person| {
        let is_theirs = |talk: &&&Talk| same(&talk.name, &person.name);
        wrote.iter().find(is_theirs).map(|_| person)
    });
    let people: Vec<_> = people.collect();
    for (done, person) in people.iter().enumerate() {
        run.progress(done as f32 / people.len() as f32, "");
        let name = person.name.clone();
        let found = asked(&run, Want::Thread { name }, None).await?;
        let Found::Thread { lines } = found else {
            return Err(off_script("a thread"));
        };
        let quotes = quotes(&lines, &person.name, &person.texts);
        let contact = person.contact_id.clone();
        let keep = move |db: &Connection| {
            for quote in &quotes {
                store::reply(db, &contact, quote, now)?;
            }
            Ok(())
        };
        run.core.store.write(keep).await?;
    }
    let done = move |db: &Connection| {
        let mut account = store::account(db)?;
        account.read_at = Some(now);
        account.checked_at = Some(now);
        store::set_account(db, &account)
    };
    run.core.store.write(done).await?;
    changed(&run.core);
    Ok(NoOutput {})
}

/// A person who got an ask, with every text that went to them.
struct Asked {
    contact_id: String,
    name: String,
    texts: Vec<String>,
}

/// The people whose reply counts, the one asked last first. The inbox knows people by name only, so of 2
/// with 1 name the one asked last has the thread.
fn asked_people(db: &Connection) -> Result<Vec<Asked>, StoreError> {
    let people = store::people(db)?;
    let mut asked: Vec<Asked> = Vec::new();
    for ask in store::asks(db)?.into_iter().rev() {
        if ask.sent_at.is_none() || matches!(ask.state, AskState::NotSent | AskState::Cancelled) {
            continue;
        }
        if let Some(known) = asked
            .iter_mut()
            .find(|one| one.contact_id == ask.contact_id)
        {
            known.texts.push(ask.text);
            continue;
        }
        let person = people.iter().find(|one| one.contact_id == ask.contact_id);
        if let Some(person) =
            person.filter(|one| !asked.iter().any(|old| same(&old.name, &one.name)))
        {
            asked.push(Asked {
                contact_id: person.contact_id.clone(),
                name: person.name.clone(),
                texts: vec![ask.text],
            });
        }
    }
    Ok(asked)
}

/// The first line of each message that a person wrote after the app's first ask. When the thread does
/// not show the ask, the messages after the candidate's last one count.
fn quotes(lines: &[Line], name: &str, texts: &[String]) -> Vec<String> {
    let is_theirs = |line: &Line| same(&line.from, name);
    let is_ask = |line: &Line| {
        let is_text = |text: &String| !text.is_empty() && same(text, &line.text);
        !is_theirs(line) && texts.iter().any(is_text)
    };
    let ask = lines.iter().position(is_ask);
    let ask = ask.or_else(|| lines.iter().rposition(|line| !is_theirs(line)));
    let since = lines.iter().skip(ask.map_or(0, |at| at + 1));
    let first_line = |line: &Line| {
        let mut lines = line.text.lines().map(str::trim);
        let first = lines.find(|line| !line.is_empty())?;
        Some(first.chars().take(MOST_QUOTE).collect())
    };
    since
        .filter(|line| is_theirs(line))
        .filter_map(first_line)
        .collect()
}

/// Whether 2 texts have the same words.
fn same(one: &str, other: &str) -> bool {
    one.split_whitespace().eq(other.split_whitespace())
}

fn off_script(wanted: &str) -> CoreError {
    let detail = format!("the module did not answer with {wanted}");
    CoreError::new(ErrorCode::RunPanicked, detail)
}

/// Asks the site 1 thing, and keeps what a refusal of the site means for the account and the ask.
async fn asked(run: &OpCtx, want: Want, ask: Option<&Ask>) -> Result<Found, CoreError> {
    let fault = match site::ask(run, want, ask.map(|ask| ask.id.clone())).await? {
        Ok(found) => return Ok(found),
        Err(fault) => fault,
    };
    let now = run.core.clock.now();
    let error = coded(&fault);
    let ask = ask.cloned();
    let keep = move |db: &Connection| keep_fault(db, &fault, ask.as_ref(), now);
    run.core.store.write(keep).await?;
    changed(&run.core);
    Err(error)
}

fn coded(fault: &Fault) -> CoreError {
    let (code, detail) = match fault {
        Fault::SignedOut => (ErrorCode::PeopleSignedOut, "the site asks for a sign-in"),
        Fault::Checkpoint => (
            ErrorCode::PeopleCheckpoint,
            "the site asks who the candidate is",
        ),
        Fault::Throttled => (ErrorCode::PeoplePaused, "the site asks for less work"),
        Fault::LimitReached { .. } => (ErrorCode::PeoplePaused, "the site takes no more of these"),
        Fault::Restricted { .. } => (ErrorCode::PeoplePaused, "the site limits the account"),
        Fault::PersonGone => (ErrorCode::PersonGone, "the site shows no such person"),
        Fault::PageChanged { wanted } => (ErrorCode::SiteChanged, wanted.as_str()),
        Fault::TimedOut { wanted } => (ErrorCode::BrowserTimedOut, wanted.as_str()),
        Fault::Transient { detail } => (ErrorCode::Network, detail.as_str()),
        Fault::Refused { detail } => (ErrorCode::PeoplePaused, detail.as_str()),
        Fault::Cancelled => (ErrorCode::Cancelled, "the run was cancelled"),
    };
    CoreError::new(code, detail)
}

fn keep_fault(
    db: &Connection,
    fault: &Fault,
    ask: Option<&Ask>,
    now: i64,
) -> Result<(), StoreError> {
    let is_out = |ask: &Ask| {
        let state = store::get_ask(db, &ask.id)?.map(|ask| ask.state);
        Ok::<_, StoreError>(state == Some(AskState::Sending))
    };
    match fault {
        Fault::SignedOut => become_state(db, AccountState::SignedOut, now)?,
        Fault::Checkpoint => become_state(db, AccountState::Checkpoint, now)?,
        Fault::Throttled => shown(db, Signal::Throttled, None, None, false, now)?,
        Fault::Restricted { for_ms, is_final } => {
            shown(db, Signal::Restricted, None, *for_ms, *is_final, now)?;
        }
        Fault::LimitReached { for_ms } => {
            let kind = ask.map_or(AskKind::Invite, |ask| ask.kind);
            shown(db, Signal::Limit, Some(kind), *for_ms, false, now)?;
            if let Some(ask) = ask.filter(|ask| ask.state == AskState::Queued) {
                store::put_back(db, &ask.id, now)?;
            }
        }
        Fault::PersonGone => {
            if let Some(ask) = ask
                && !is_out(ask)?
            {
                store::not_sent(db, &ask.id, "person_gone", now)?;
            }
        }
        Fault::PageChanged { .. }
        | Fault::TimedOut { .. }
        | Fault::Transient { .. }
        | Fault::Refused { .. } => {
            if let Some(ask) = ask {
                if ask.state == AskState::Sending {
                    look_again(db, ask, now)?;
                } else if !is_out(ask)? {
                    store::put_off(db, &ask.id, now + DAY_MS)?;
                }
            }
        }
        Fault::Cancelled => {
            if let Some(ask) = ask
                && !is_out(ask)?
            {
                store::put_off(db, &ask.id, now + DAY_MS)?;
            }
        }
    }
    if let Some(ask) = ask
        && ask.state == AskState::Queued
        && is_out(ask)?
    {
        let mut account = store::account(db)?;
        account.next_send_at = account.next_send_at.max(now + LONGEST_REST_MS);
        store::set_account(db, &account)?;
    }
    Ok(())
}

fn become_state(db: &Connection, state: AccountState, now: i64) -> Result<(), StoreError> {
    let mut account = store::account(db)?;
    if account.state != AccountState::Off && account.state != state {
        account.state = state;
        account.state_since = now;
        store::set_account(db, &account)?;
    }
    Ok(())
}

/// Starts the pause that a signal of the site asks for.
fn shown(
    db: &Connection,
    signal: Signal,
    kind: Option<AskKind>,
    for_ms: Option<u64>,
    is_final: bool,
    now: i64,
) -> Result<(), StoreError> {
    let shown = Shown {
        signal,
        meter: kind.map(meter),
        for_ms,
        is_final,
    };
    let (before, spends) = (store::pauses(db)?, store::spends(db, now)?);
    let back_off = store::account(db)?.back_off;
    let pause = limits::pause(shown, &before, &spends, back_off, now);
    store::pause(db, &pause)
}

/// The input of a run as the queue keeps it.
pub(super) fn input<T: Serialize>(input: T) -> Value {
    serde_json::json!(input)
}
