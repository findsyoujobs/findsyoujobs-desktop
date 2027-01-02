use findsyoujobs_people::{
    Ask as Want, Card, Fault, Found, Line, Meter, Outcome, Person, Talk, Why,
};
use findsyoujobs_store::people::{
    self as store, AccountState, Ask, AskKind, AskState, Employer, NotAsked, Referral, Signal,
};
use findsyoujobs_store::{Connection, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::limits::{self, Shown};
use super::plan::{LOOK_AGAIN_MS, Work, meter};
use super::site;
use super::{allowed, changed, employer, words};
use crate::app::{NoInput, NoOutput};
use crate::applications::ApplicationInput;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

const DAY_MS: i64 = 24 * 60 * 60 * 1_000;
const AFTER_SIGN_IN_MS: i64 = 20 * 60 * 1_000;
const LONGEST_REST_MS: u64 = 15 * 60 * 1_000;
const MOST_LOOKS: u32 = 3;
const MOST_QUOTE: usize = 200;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AboutAsk {
    pub ask_id: String,
}

pub(crate) async fn check(run: OpCtx, _input: NoInput) -> Result<NoOutput, CoreError> {
    session(&run, Want::Session).await
}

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
    if referral.is_archived {
        let detail = "the application is archived";
        return Err(CoreError::new(ErrorCode::Cancelled, detail));
    }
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

fn settle(
    db: &Connection,
    ask: &Ask,
    outcome: &Outcome,
    rest_ms: u64,
    now: i64,
) -> Result<(), StoreError> {
    if *outcome == Outcome::Sent {
        store::sending(db, &ask.id, &[meter(ask.kind).name()], now)?;
    }
    let Some(fresh) = store::get_ask(db, &ask.id)? else {
        return Ok(());
    };
    match outcome {
        Outcome::Sent => store::sent(db, &ask.id, now)?,
        Outcome::NotSent { why: Why::NotThere } | Outcome::Unconfirmed => {
            look_again(db, &fresh, now)?;
        }
        Outcome::NotSent {
            why: Why::DraftInTheWay,
        } => store::put_off(db, &ask.id, now + DAY_MS, None)?,
        Outcome::NotSent { why } => store::not_sent(db, &ask.id, reason(*why), now)?,
    }
    if fresh.state == AskState::Sending && ask.state == AskState::Queued {
        site::rest(db, rest_ms, now)?;
    }
    Ok(())
}

fn look_again(db: &Connection, ask: &Ask, now: i64) -> Result<(), StoreError> {
    if ask.state == AskState::Sending {
        store::read_again(db, &ask.id, now + LOOK_AGAIN_MS, MOST_LOOKS, now)?;
        return Ok(());
    }
    store::put_off(db, &ask.id, now + DAY_MS, None)
}

fn reason(why: Why) -> NotAsked {
    match why {
        Why::AsksForEmail => NotAsked::AsksForEmail,
        Why::NoInvite => NotAsked::NoInvite,
        Why::AlreadyInvited => NotAsked::AlreadyInvited,
        Why::AlreadyConnected => NotAsked::AlreadyConnected,
        Why::NotConnected => NotAsked::NotConnected,
        Why::AnotherName => NotAsked::AnotherName,
        Why::ProfileMoved => NotAsked::ProfileMoved,
        Why::TextChanged => NotAsked::TextChanged,
        Why::DraftInTheWay => NotAsked::DraftInTheWay,
        Why::NotThere => NotAsked::NotThere,
    }
}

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
        let is_theirs = |talk: &&&Talk| has_same_words(&talk.name, &person.name);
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

struct Asked {
    contact_id: String,
    name: String,
    texts: Vec<String>,
}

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
            person.filter(|one| !asked.iter().any(|old| has_same_words(&old.name, &one.name)))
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

fn quotes(lines: &[Line], name: &str, texts: &[String]) -> Vec<String> {
    let is_theirs = |line: &Line| has_same_words(&line.from, name);
    let is_ask = |line: &Line| {
        let is_text = |text: &String| !text.is_empty() && has_same_words(text, &line.text);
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

fn has_same_words(one: &str, other: &str) -> bool {
    one.split_whitespace().eq(other.split_whitespace())
}

fn off_script(wanted: &str) -> CoreError {
    let detail = format!("the module did not answer with {wanted}");
    CoreError::new(ErrorCode::RunPanicked, detail)
}

fn work(want: &Want) -> Option<Work> {
    match want {
        Want::Budgets { .. } | Want::SignIn => None,
        Want::Session => Some(Work::Check),
        Want::IsInvited { .. } | Want::IsMessaged { .. } | Want::Inbox | Want::Thread { .. } => {
            Some(Work::Look)
        }
        Want::Companies { .. } | Want::People { .. } => Some(Work::Spend(Meter::Searches)),
        Want::Invite { .. } => Some(Work::Spend(Meter::Invites)),
        Want::Message { .. } => Some(Work::Spend(Meter::Messages)),
    }
}

async fn asked(run: &OpCtx, want: Want, ask: Option<&Ask>) -> Result<Found, CoreError> {
    if let Some(work) = work(&want) {
        allowed(&run.core, work).await?;
    }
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
        Fault::WrongChat { wanted }
        | Fault::PageChanged { wanted }
        | Fault::TimedOut { wanted } => (ErrorCode::SiteChanged, wanted.as_str()),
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
            let met = ask.map_or(Meter::Searches, |ask| meter(ask.kind));
            shown(db, Signal::Limit, Some(met), *for_ms, false, now)?;
            if let Some(ask) = ask.filter(|ask| ask.state == AskState::Queued) {
                store::put_back(db, &ask.id, now)?;
            }
        }
        Fault::PersonGone => {
            if let Some(ask) = ask
                && !is_out(ask)?
            {
                store::not_sent(db, &ask.id, NotAsked::PersonGone, now)?;
            }
        }
        Fault::WrongChat { .. } => {
            if let Some(ask) = ask
                && !is_out(ask)?
            {
                let why = NotAsked::WrongChat;
                if ask.why == Some(why) {
                    store::not_sent(db, &ask.id, why, now)?;
                } else {
                    store::put_off(db, &ask.id, now + DAY_MS, Some(why))?;
                }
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
                    store::put_off(db, &ask.id, now + DAY_MS, None)?;
                }
            }
        }
        Fault::Cancelled => {
            if let Some(ask) = ask
                && !is_out(ask)?
            {
                store::put_off(db, &ask.id, now + DAY_MS, None)?;
            }
        }
    }
    if let Some(ask) = ask
        && ask.state == AskState::Queued
        && is_out(ask)?
    {
        site::rest(db, LONGEST_REST_MS, now)?;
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

fn shown(
    db: &Connection,
    signal: Signal,
    meter: Option<Meter>,
    for_ms: Option<u64>,
    is_final: bool,
    now: i64,
) -> Result<(), StoreError> {
    let shown = Shown {
        signal,
        meter,
        for_ms,
        is_final,
    };
    let (before, spends) = (store::pauses(db)?, store::spends(db, now)?);
    let back_off = store::account(db)?.back_off;
    let pause = limits::pause(shown, &before, &spends, back_off, now);
    store::pause(db, &pause)
}

pub(super) fn input<T: Serialize>(input: T) -> Value {
    serde_json::json!(input)
}
