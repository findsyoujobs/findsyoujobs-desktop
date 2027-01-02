use std::collections::{HashMap, HashSet};

use findsyoujobs_people::{Budget, Meter};
use findsyoujobs_store::applications::Stage;
use findsyoujobs_store::ops::{self, RequestedBy, State};
use findsyoujobs_store::people::{
    self as store, Account, AccountState, Answer, Ask, AskKind, AskState, Company, Employer,
    NotAsked, Pause, Person, Referral, Reply, Spend, Try,
};
use findsyoujobs_store::{Connection, StoreError};
use serde::{Deserialize, Serialize};

use super::{CHECK, FIND, PITCH, READ, REPLY, SEND, SIGN_IN, employer, limits, words};
use crate::error::{CoreError, ErrorCode};

const MINUTE_MS: i64 = 60 * 1_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

const READ_EVERY_MS: i64 = 6 * HOUR_MS;
pub(super) const LOOK_AGAIN_MS: i64 = 10 * MINUTE_MS;
const STALE_MS: i64 = 60 * DAY_MS;
const PICKS_WITHIN_MS: i64 = HOUR_MS;
const USUAL_GAP_MS: i64 = 5 * MINUTE_MS;

pub(super) struct Desk {
    pub account: Account,
    pub pauses: Vec<Pause>,
    pub spends: Vec<Spend>,
    pub referrals: Vec<Referral>,
    pub people: Vec<Person>,
    pub asks: Vec<Ask>,
    pub replies: Vec<Reply>,
    pub signing_in: Option<String>,
    pub is_reading: bool,
    employers: Vec<Employer>,
    finds: HashMap<String, Try>,
    pitches: HashMap<String, Try>,
    applies: HashMap<String, Try>,
    is_site_busy: bool,
    is_reply_read: bool,
    checked_at: Option<i64>,
    read_at: Option<i64>,
    labelled_at: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Work {
    Check,
    Look,
    Spend(Meter),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Check,
    Settle(String),
    Send(String),
    Read,
    Find {
        application: String,
        repeats: Option<String>,
    },
    Pitch(String),
    Label(Vec<String>),
    Apply(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Due {
    pub step: Step,
    pub at: i64,
}

/// Why an application goes out when it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum WaitEnd {
    /// The days that the candidate chose are over.
    DaysOver,
    /// Somebody answered.
    Reply,
    /// Nobody is left to ask or to wait for.
    NobodyLeft,
    /// The candidate chose not to wait.
    NoWait,
}

fn open_run(db: &Connection, kind: &str) -> Result<Option<String>, StoreError> {
    let filter = ops::Filter {
        kind: Some(kind.to_owned()),
        states: Some(vec![State::Queued, State::Running, State::Waiting]),
    };
    let (_, open) = ops::list(db, &filter, 0, 1)?;
    Ok(open.into_iter().next().map(|operation| operation.id))
}

impl Desk {
    pub fn read(db: &Connection, now: i64) -> Result<Self, StoreError> {
        let tries = |kind| -> Result<HashMap<_, _>, StoreError> {
            let tries = store::tries(db, kind)?.into_iter();
            Ok(tries.map(|one| (one.application_id.clone(), one)).collect())
        };
        let last_end = |kind| Ok::<_, StoreError>(ops::last_end(db, kind)?.map(|(_, at)| at));
        let mut is_site_busy = false;
        for kind in [CHECK, SIGN_IN, FIND, SEND, READ] {
            is_site_busy |= ops::is_open(db, kind)?;
        }
        Ok(Self {
            account: store::account(db)?,
            pauses: store::pauses(db)?,
            spends: store::spends(db, now)?,
            referrals: store::referrals(db)?,
            people: store::people(db)?,
            asks: store::asks(db)?,
            replies: store::replies(db)?,
            signing_in: open_run(db, SIGN_IN)?,
            is_reading: ops::is_open(db, CHECK)? || ops::is_open(db, READ)?,
            employers: store::employers(db)?,
            finds: tries(FIND)?,
            pitches: tries(PITCH)?,
            applies: tries(crate::apply::KIND)?,
            is_site_busy,
            is_reply_read: ops::is_open(db, REPLY)?,
            checked_at: last_end(CHECK)?,
            read_at: last_end(READ)?,
            labelled_at: last_end(REPLY)?,
        })
    }

    pub fn asks_people(&self) -> bool {
        self.account.asks_people()
    }

    pub fn is_site_open(&self) -> bool {
        self.account.state == AccountState::Connected && limits::stops_all(&self.pauses).is_none()
    }

    pub fn allows(&self, work: Work, budgets: &[Budget], now: i64) -> Result<(), CoreError> {
        let stop = limits::stops_all(&self.pauses);
        let is_stopped = match work {
            Work::Check => stop.is_some_and(|pause| !limits::is_over(pause, now)),
            Work::Look => stop.is_some(),
            Work::Spend(meter) => self.free_at(meter, budgets, now) != Some(now),
        };
        let (code, detail) = match self.account.state {
            AccountState::Off => (ErrorCode::PeopleOff, "no account is connected"),
            AccountState::SignedOut => (ErrorCode::PeopleSignedOut, "the site asks for a sign-in"),
            AccountState::Checkpoint | AccountState::ToContinue => (
                ErrorCode::PeopleCheckpoint,
                "the site asks who the candidate is",
            ),
            AccountState::Connected if is_stopped => {
                (ErrorCode::PeoplePaused, "a limit stops this work now")
            }
            AccountState::Connected => return Ok(()),
        };
        Err(CoreError::new(code, detail))
    }

    pub fn is_searching(&self, application: &str) -> bool {
        self.finds.get(application).is_some_and(is_going)
    }

    pub fn asks_which(&self, referral: &Referral) -> &[Company] {
        let key = employer::key(referral);
        let mut open = self.employers.iter().filter(|one| one.picked_at.is_none());
        let asked = open.find(|one| one.key == key);
        asked.map_or(&[], |one| one.companies.as_slice())
    }

    pub fn people_of(&self, application: &str) -> impl Iterator<Item = &Person> {
        let of = move |person: &&Person| person.application_id == application;
        self.people.iter().filter(of)
    }

    pub fn asks_to(&self, contact: &str) -> impl Iterator<Item = &Ask> {
        self.asks
            .iter()
            .filter(move |ask| ask.contact_id == contact)
    }

    pub fn replies_of(&self, contact: &str) -> impl DoubleEndedIterator<Item = &Reply> {
        let of = move |reply: &&Reply| reply.contact_id == contact;
        self.replies.iter().filter(of)
    }

    fn asked_for(&self, ask: &Ask) -> Option<(usize, &Referral)> {
        let mut referrals = self.referrals.iter().enumerate();
        referrals.find(|(_, one)| one.application_id == ask.application_id && takes_asks(one))
    }

    pub fn declined(&self, contact: &str) -> bool {
        let last = self.replies_of(contact).next_back();
        last.is_some_and(|reply| reply.answer == Some(Answer::No))
    }

    fn is_askable(&self, person: &Person) -> bool {
        let is_free = person.never_at.is_none() && person.archived_at.is_none();
        let is_invited = person.is_invited && person.accepted_at.is_none();
        let mut asks = self.asks_to(&person.contact_id);
        is_free
            && !is_invited
            && asks.all(|ask| {
                ask.state == AskState::NotSent && ask.why == Some(NotAsked::AlreadyConnected)
            })
    }

    fn askable(&self, application: &str) -> Vec<&Person> {
        let mut people: Vec<_> = self
            .people_of(application)
            .filter(|person| self.is_askable(person))
            .collect();
        people.sort_by_key(|person| (person.degree.unwrap_or(4), person.role));
        people
    }

    fn waits_for(&self, application: &str) -> usize {
        let asks = self.asks.iter().filter(|ask| {
            ask.application_id == application && is_alive(ask) && !self.declined(&ask.contact_id)
        });
        let of_people = asks.map(|ask| ask.contact_id.as_str());
        of_people.collect::<HashSet<_>>().len()
    }

    fn has_picked(&self, referral: &Referral) -> bool {
        let is_full = self.waits_for(&referral.application_id) >= self.most_people();
        let is_searched = referral.searched_at.is_some();
        is_full || (is_searched && self.askable(&referral.application_id).is_empty())
    }

    fn most_people(&self) -> usize {
        usize::from(self.account.people_per_job)
    }

    pub fn applies_at(&self, referral: &Referral, now: i64) -> (i64, WaitEnd) {
        let id = &referral.application_id;
        let asks = || self.asks.iter().filter(|ask| &ask.application_id == id);
        let answers = asks().flat_map(|ask| {
            let since = ask.sent_at.unwrap_or(i64::MAX);
            let replies = self.replies_of(&ask.contact_id);
            replies.filter(move |reply| reply.read_at >= since)
        });
        let answers =
            answers.filter(|reply| matches!(reply.answer, Some(Answer::Yes | Answer::Other)));
        if let Some(first) = answers.map(|reply| reply.read_at).min() {
            return (first, WaitEnd::Reply);
        }
        if self.account.wait_days == 0 {
            let at = if self.has_picked(referral) || !self.is_site_open() {
                now
            } else {
                referral.wanted_at + PICKS_WITHIN_MS
            };
            return (at, WaitEnd::NoWait);
        }
        if self.asks_people() && self.has_picked(referral) && self.waits_for(id) == 0 {
            return (now, WaitEnd::NobodyLeft);
        }
        let sent = asks().filter_map(|ask| ask.sent_at).min();
        let at = sent.unwrap_or(referral.wanted_at) + self.wait_ms();
        (at, WaitEnd::DaysOver)
    }

    fn wait_ms(&self) -> i64 {
        i64::from(self.account.wait_days) * DAY_MS
    }

    pub fn expects(
        &self,
        referral: &Referral,
        goes: &HashMap<String, i64>,
        now: i64,
    ) -> (i64, WaitEnd) {
        let (at, because) = self.applies_at(referral, now);
        let id = &referral.application_id;
        let asks = || self.asks.iter().filter(|ask| &ask.application_id == id);
        let first = asks().filter_map(|ask| goes.get(&ask.id)).min();
        let is_asked = asks().any(|ask| ask.sent_at.is_some());
        match first.filter(|first| **first < at) {
            Some(first) if because == WaitEnd::DaysOver && !is_asked => {
                (first + self.wait_ms(), because)
            }
            _ => (at, because),
        }
    }

    pub fn stops(&self, meter: Meter) -> impl Iterator<Item = &Pause> {
        let of_all = limits::stops_all(&self.pauses).into_iter();
        of_all.chain(limits::stops_meter(&self.pauses, meter))
    }

    pub fn free_at(&self, meter: Meter, budgets: &[Budget], now: i64) -> Option<i64> {
        let at = limits::free_at(meter, budgets, &self.spends, now)?;
        self.stops(meter).try_fold(at, |at, pause| {
            let until = pause.until_at.filter(|until| *until > now)?;
            Some(at.max(until))
        })
    }

    fn may_send_at(&self, ask: &Ask, budgets: &[Budget], now: i64) -> Option<i64> {
        let at = self.free_at(meter(ask.kind), budgets, now)?;
        Some(at.max(ask.due_at).max(self.account.next_send_at))
    }

    fn next_send(&self, budgets: &[Budget], now: i64) -> Option<(&Ask, i64)> {
        let queued = self.asks.iter().filter(|ask| ask.state == AskState::Queued);
        let sends = queued.filter_map(|ask| {
            let (rank, _) = self.asked_for(ask)?;
            let at = self.may_send_at(ask, budgets, now)?;
            Some((ask, at, (at, ask.kind == AskKind::Invite, rank)))
        });
        let next = sends.min_by_key(|(_, _, order)| *order);
        next.map(|(ask, at, _)| (ask, at))
    }

    pub fn forecast(&mut self, budgets: &[Budget], now: i64) -> HashMap<String, i64> {
        let mut times = HashMap::new();
        let (spends, next_send_at) = (self.spends.clone(), self.account.next_send_at);
        while let Some((ask, at)) = self.next_send(budgets, now) {
            let (id, meter) = (ask.id.clone(), meter(ask.kind));
            self.spends.push(Spend {
                meter: meter.name().to_owned(),
                spent_at: at,
            });
            self.account.next_send_at = at + USUAL_GAP_MS;
            for ask in self.asks.iter_mut().filter(|ask| ask.id == id) {
                ask.state = AskState::Sending;
            }
            times.insert(id, at);
        }
        for ask in self
            .asks
            .iter_mut()
            .filter(|ask| times.contains_key(&ask.id))
        {
            ask.state = AskState::Queued;
        }
        self.spends = spends;
        self.account.next_send_at = next_send_at;
        times
    }

    fn noted(&self, goes: &HashMap<String, i64>) -> Vec<&Ask> {
        let queued = self.asks.iter().filter(|ask| {
            ask.state == AskState::Queued && ask.kind == AskKind::Invite && !ask.text.is_empty()
        });
        let mut queued: Vec<_> = queued.collect();
        queued.sort_by_key(|ask| goes.get(&ask.id).copied().unwrap_or(i64::MAX));
        queued
    }

    pub fn last_note(
        &self,
        budgets: &[Budget],
        goes: &HashMap<String, i64>,
        now: i64,
    ) -> Option<(String, u32)> {
        let (most, left) = limits::notes_left(budgets, &self.spends, now)?;
        let last = (left as usize).checked_sub(1)?;
        self.noted(goes).get(last).map(|ask| (ask.id.clone(), most))
    }

    pub fn dues(&self, budgets: &[Budget], now: i64) -> Vec<Due> {
        let mut dues = self.dues_of_the_app(now);
        if self.account.state == AccountState::Connected && !self.is_site_busy {
            let next = self.dues_of_the_site(budgets, now);
            dues.extend(next.into_iter().min_by_key(|due| due.at.max(now)));
        }
        dues
    }

    fn dues_of_the_app(&self, now: i64) -> Vec<Due> {
        let mut dues = Vec::new();
        let open = self.referrals.iter().filter(|one| waits(one));
        for referral in open {
            let id = &referral.application_id;
            if !self.applies.get(id).is_some_and(is_going) {
                let (at, _) = self.applies_at(referral, now);
                let step = Step::Apply(id.clone());
                dues.push(Due { step, at });
            }
            let has_people = self.people_of(id).next().is_some();
            if self.asks_people()
                && referral.pitch.is_none()
                && has_people
                && let Some(at) = try_at(self.pitches.get(id), now)
            {
                let step = Step::Pitch(id.clone());
                dues.push(Due { step, at });
            }
        }
        let unread = self.replies.iter().filter(|reply| reply.answer.is_none());
        let unread: Vec<_> = unread.collect();
        if !self.is_reply_read
            && let Some(newest) = unread.iter().map(|reply| reply.read_at).max()
        {
            let tried = self.labelled_at.filter(|at| *at >= newest);
            let step = Step::Label(unread.iter().map(|reply| reply.id.clone()).collect());
            let at = tried.map_or(now, |at| at + HOUR_MS);
            dues.push(Due { step, at });
        }
        dues
    }

    fn dues_of_the_site(&self, budgets: &[Budget], now: i64) -> Vec<Due> {
        let mut dues = Vec::new();
        let not_before =
            |last: Option<i64>, at: i64| last.map_or(at, |last| at.max(last + HOUR_MS));
        let over_at = match limits::stops_all(&self.pauses) {
            Some(pause) => pause.until_at,
            None => limits::limits(&self.pauses)
                .filter_map(|(_, pause)| pause.until_at)
                .min(),
        };
        if let Some(until) = over_at {
            let tried = self.checked_at.filter(|at| *at >= until);
            let at = not_before(tried, until);
            dues.push(Due {
                step: Step::Check,
                at,
            });
        }
        if limits::stops_all(&self.pauses).is_some() {
            return dues;
        }
        let sending = self
            .asks
            .iter()
            .filter(|ask| ask.state == AskState::Sending);
        for ask in sending {
            let sent_at = ask.sent_at.unwrap_or(ask.due_at);
            let at = ask.due_at.max(sent_at + LOOK_AGAIN_MS);
            dues.push(Due {
                step: Step::Settle(ask.id.clone()),
                at,
            });
        }
        if self.asks_people()
            && let Some((ask, at)) = self.next_send(budgets, now)
        {
            dues.push(Due {
                step: Step::Send(ask.id.clone()),
                at,
            });
        }
        let out = self.asks.iter().filter(|ask| self.waits_for_word(ask));
        if let Some(first) = out.filter_map(|ask| ask.sent_at).min() {
            let since = self.account.read_at.map_or(first, |at| at.max(first));
            let tried = self.read_at.filter(|at| *at > since);
            let at = not_before(tried, since + READ_EVERY_MS);
            dues.push(Due {
                step: Step::Read,
                at,
            });
        }
        if let Some(free_at) = self.free_at(Meter::Searches, budgets, now) {
            let open = self
                .referrals
                .iter()
                .filter(|one| self.asks_which(one).is_empty());
            for due in open.filter_map(|referral| self.next_find(referral, now)) {
                let at = due.at.max(free_at);
                dues.push(Due { at, ..due });
            }
        }
        dues
    }

    fn next_find(&self, referral: &Referral, now: i64) -> Option<Due> {
        let application = referral.application_id.clone();
        let last = self.finds.get(&application);
        let is_wanted = self.asks_people() && waits(referral);
        if let Some(last) = last.filter(|last| runs_again(last)) {
            let is_by_hand = last.requested_by != RequestedBy::App;
            let goes_on = is_wanted || is_by_hand && !referral.is_archived;
            return goes_on.then(|| Due {
                step: Step::Find {
                    application,
                    repeats: Some(last.id.clone()),
                },
                at: last.ended_at.unwrap_or(now),
            });
        }
        if !is_wanted || referral.searched_at.is_some() {
            return None;
        }
        let at = try_at(last.filter(|last| last.state != State::Succeeded), now)?;
        let step = Step::Find {
            application,
            repeats: None,
        };
        Some(Due { step, at })
    }

    fn waits_for_word(&self, ask: &Ask) -> bool {
        let is_out = matches!(
            ask.state,
            AskState::Sending | AskState::Sent | AskState::Unconfirmed
        );
        let mut people = self.people.iter();
        let person = people.find(|person| person.contact_id == ask.contact_id);
        is_out && person.is_some_and(|person| person.archived_at.is_none())
    }
}

pub(super) fn meter(kind: AskKind) -> Meter {
    match kind {
        AskKind::Invite => Meter::Invites,
        AskKind::Message => Meter::Messages,
    }
}

fn is_alive(ask: &Ask) -> bool {
    !matches!(ask.state, AskState::NotSent | AskState::Cancelled)
}

fn is_going(one: &Try) -> bool {
    matches!(one.state, State::Queued | State::Running | State::Waiting)
}

fn runs_again(last: &Try) -> bool {
    let by_site = [
        ErrorCode::PeoplePaused,
        ErrorCode::PeopleSignedOut,
        ErrorCode::PeopleCheckpoint,
    ];
    let code = last.error_code.as_deref();
    match last.state {
        State::Failed => by_site.iter().any(|one| code == Some(&one.to_string())),
        State::Interrupted => last.repeats == Some(State::Failed),
        _ => false,
    }
}

pub(super) fn search_to_repeat(
    db: &Connection,
    id: &str,
) -> Result<Option<(String, State)>, StoreError> {
    let mut finds = store::tries(db, FIND)?.into_iter();
    let last = finds.find(|last| last.id == id && runs_again(last));
    Ok(last.map(|last| (last.id, last.state)))
}

pub(super) fn waits(referral: &Referral) -> bool {
    referral.ended_at.is_none() && referral.stage == Stage::SeekingReferral && takes_asks(referral)
}

fn takes_asks(referral: &Referral) -> bool {
    let is_early = matches!(
        referral.stage,
        Stage::Queued | Stage::SeekingReferral | Stage::Applied
    );
    is_early && !referral.is_archived && !referral.is_closed
}

fn try_at(last: Option<&Try>, now: i64) -> Option<i64> {
    let Some(last) = last else {
        return Some(now);
    };
    if is_going(last) {
        return None;
    }
    let lasts = [ErrorCode::GateFailed, ErrorCode::SiteChanged];
    let code = last.error_code.as_deref();
    let lasts = lasts
        .iter()
        .any(|lasting| code == Some(&lasting.to_string()));
    let wait = match last.state {
        State::Cancelled => DAY_MS,
        _ if lasts => DAY_MS,
        State::Interrupted => 0,
        _ => HOUR_MS,
    };
    Some(last.ended_at.map_or(now, |at| at + wait))
}

pub(super) fn tidy(db: &Connection, budgets: &[Budget], now: i64) -> Result<bool, StoreError> {
    let mut changed = store::archive_stale(db, now - STALE_MS, now)?;
    let desk = Desk::read(db, now)?;
    for referral in &desk.referrals {
        let id = &referral.application_id;
        if !takes_asks(referral) {
            changed += store::stop_all(db, id, now)?;
        }
        if referral.ended_at.is_none() && !waits(referral) {
            store::end(db, id, now)?;
            changed += 1;
        }
    }
    if desk.asks_people() {
        for referral in desk.referrals.iter().filter(|one| waits(one)) {
            changed += pick(db, &desk, referral, now)?;
        }
        changed += follow_up(db, &desk, now)?;
        changed += spare_notes(db, budgets, now)?;
    }
    Ok(changed > 0)
}

fn pick(db: &Connection, desk: &Desk, referral: &Referral, now: i64) -> Result<usize, StoreError> {
    let Some(pitch) = &referral.pitch else {
        return Ok(0);
    };
    let id = &referral.application_id;
    let room = desk.most_people().saturating_sub(desk.waits_for(id));
    let mut queued = 0;
    for person in desk.askable(id) {
        if queued == room {
            break;
        }
        let about = words::About {
            name: &person.name,
            title: &referral.title,
            company: &referral.company,
            pitch,
        };
        let is_connected = person.degree == Some(1)
            || person.accepted_at.is_some()
            || desk.asks_to(&person.contact_id).next().is_some();
        let (kind, text) = if is_connected {
            let text = words::message(about, words::draw(), false);
            (AskKind::Message, text)
        } else if desk.account.note_asks {
            (AskKind::Invite, words::note(about, words::draw()))
        } else {
            (AskKind::Invite, String::new())
        };
        let text = words::one_line(&text);
        queued += usize::from(store::queue(db, id, &person.contact_id, kind, &text, now)?);
    }
    Ok(queued)
}

fn follow_up(db: &Connection, desk: &Desk, now: i64) -> Result<usize, StoreError> {
    let mut queued = 0;
    for ask in &desk.asks {
        let contact = &ask.contact_id;
        let mut people = desk.people_of(&ask.application_id);
        let person = people.find(|person| &person.contact_id == contact);
        let is_out = is_alive(ask) && ask.sent_at.is_some() && ask.kind == AskKind::Invite;
        let mut asks = desk.asks_to(contact);
        let has_message = asks.any(|ask| ask.kind == AskKind::Message);
        let has_written = desk.replies_of(contact).next().is_some();
        let (Some(person), Some((_, referral))) = (person, desk.asked_for(ask)) else {
            continue;
        };
        let (Some(pitch), Some(_)) = (&referral.pitch, person.accepted_at) else {
            continue;
        };
        if !is_out || has_message || has_written {
            continue;
        }
        let about = words::About {
            name: &person.name,
            title: &referral.title,
            company: &referral.company,
            pitch,
        };
        let text = if ask.text.is_empty() {
            words::message(about, words::draw(), true)
        } else {
            words::more(about, words::draw())
        };
        let (id, kind) = (&referral.application_id, AskKind::Message);
        let text = words::one_line(&text);
        queued += usize::from(store::queue(db, id, contact, kind, &text, now)?);
    }
    Ok(queued)
}

fn spare_notes(db: &Connection, budgets: &[Budget], now: i64) -> Result<usize, StoreError> {
    let mut desk = Desk::read(db, now)?;
    let Some((most, left)) = limits::notes_left(budgets, &desk.spends, now) else {
        return Ok(0);
    };
    let goes = desk.forecast(budgets, now);
    let queued = desk.noted(&goes);
    let bare = queued.iter().skip(left as usize);
    for ask in bare.clone() {
        store::make_bare(db, &ask.id)?;
        if most > 0 {
            store::spent_notes(db, &ask.id, most)?;
        }
    }
    Ok(bare.count())
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use findsyoujobs_store::Store;
    use findsyoujobs_store::people::Signal;
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;

    const NOW: i64 = 1_000 * HOUR_MS;

    fn stopped_search(by: RequestedBy) -> Try {
        Try {
            id: "first".to_owned(),
            application_id: "application".to_owned(),
            requested_by: by,
            state: State::Failed,
            ended_at: Some(NOW - MINUTE_MS),
            error_code: Some(ErrorCode::PeoplePaused.to_string()),
            repeats: None,
        }
    }

    fn referral() -> Referral {
        Referral {
            application_id: "application".to_owned(),
            job_id: "job".to_owned(),
            title: "Backend Engineer".to_owned(),
            company: "Lumen Health".to_owned(),
            board_url: None,
            place: String::new(),
            score: None,
            stage: Stage::SeekingReferral,
            wanted_at: NOW,
            next_page: 1,
            searched_at: None,
            pitch: None,
            ended_at: None,
            is_archived: false,
            is_closed: false,
        }
    }

    fn a_desk(db: &Connection) -> Result<Desk, StoreError> {
        let mut account = store::account(db)?;
        account.state = AccountState::Connected;
        store::set_account(db, &account)?;
        let mut desk = Desk::read(db, NOW)?;
        desk.referrals.push(referral());
        Ok(desk)
    }

    fn next_search(desk: &Desk) -> Option<(Option<String>, i64)> {
        let mut dues = desk.dues(&[], NOW).into_iter();
        dues.find_map(|due| match due.step {
            Step::Find { repeats, .. } => Some((repeats, due.at)),
            _ => None,
        })
    }

    type Change = fn(&mut Desk, &mut Try);

    #[tokio::test]
    async fn r12_7_a_search_that_the_site_stopped_runs_again_only_while_it_is_wanted()
    -> Result<(), Box<dyn Error>> {
        let again = Some((Some("first".to_owned()), NOW));
        let by_hand: [(&str, Change, Option<_>); 8] = [
            ("nothing changed", |_, _| (), again.clone()),
            (
                "a sign-in",
                |_, last| last.error_code = Some("people_signed_out".to_owned()),
                again.clone(),
            ),
            (
                "asking is off",
                |desk, _| desk.account.asks_first = false,
                again.clone(),
            ),
            (
                "the posting closed",
                |desk, _| desk.referrals[0].is_closed = true,
                again.clone(),
            ),
            (
                "the application is archived",
                |desk, _| desk.referrals[0].is_archived = true,
                None,
            ),
            (
                "the candidate cancelled it",
                |_, last| last.state = State::Cancelled,
                None,
            ),
            (
                "the app could not read it",
                |_, last| last.error_code = Some("site_changed".to_owned()),
                None,
            ),
            (
                "a quit cut it short",
                |_, last| last.state = State::Interrupted,
                None,
            ),
        ];
        let by_the_app: [(&str, Change, Option<_>); 5] = [
            ("nothing changed", |_, _| (), again.clone()),
            (
                "asking is off",
                |desk, _| desk.account.asks_first = false,
                None,
            ),
            (
                "the application is archived",
                |desk, _| desk.referrals[0].is_archived = true,
                None,
            ),
            (
                "the posting closed",
                |desk, _| desk.referrals[0].is_closed = true,
                None,
            ),
            (
                "the candidate cancelled it",
                |_, last| last.state = State::Cancelled,
                Some((None, NOW - MINUTE_MS + DAY_MS)),
            ),
        ];
        let folder = TempDir::new()?;
        let store = Store::open(folder.path())?;
        for (by, searched_at, cases) in [
            (RequestedBy::User, Some(NOW - HOUR_MS), by_hand.as_slice()),
            (RequestedBy::Agent, None, &by_hand[..3]),
            (RequestedBy::App, None, &by_the_app),
        ] {
            for (name, change, expected) in cases {
                let mut desk = store.write(a_desk).await?;
                let mut last = stopped_search(by);
                desk.referrals[0].searched_at = searched_at;
                change(&mut desk, &mut last);
                desk.finds.insert(last.application_id.clone(), last);
                assert_eq!(next_search(&desk), *expected, "{by}: {name}");
            }
        }
        Ok(())
    }

    #[tokio::test]
    async fn r12_7_a_repeat_that_a_quit_cut_short_runs_1_more_time() -> Result<(), Box<dyn Error>> {
        let runs = |db: &Connection| {
            let mut next = Vec::new();
            for (id, repeats) in [
                ("first", None),
                ("second", Some("first")),
                ("third", Some("second")),
            ] {
                let new = ops::New {
                    id: id.to_owned(),
                    kind: FIND.to_owned(),
                    requested_by: RequestedBy::User,
                    subject: ops::Subject {
                        application_id: Some("application".to_owned()),
                        ..ops::Subject::default()
                    },
                    input: json!({}),
                    retry_of: repeats.map(str::to_owned),
                    batch_id: None,
                    parent_id: None,
                    created_at: NOW,
                };
                ops::enqueue(db, &new)?;
                ops::claim(db, id, NOW)?;
                if id == "first" {
                    let end = ops::End::Failed {
                        code: ErrorCode::PeoplePaused.to_string(),
                        detail: String::new(),
                    };
                    ops::end(db, id, State::Running, &end, NOW, 0)?;
                } else {
                    ops::recover(db, NOW, 0)?;
                }
                let mut desk = a_desk(db)?;
                desk.referrals[0].searched_at = Some(NOW);
                next.push(next_search(&desk).and_then(|(repeats, _)| repeats));
            }
            Ok(next)
        };
        let folder = TempDir::new()?;
        let next = Store::open(folder.path())?.write(runs).await?;
        let of = |id: &str| Some(id.to_owned());
        assert_eq!(next, [of("first"), of("second"), None]);
        Ok(())
    }

    fn stop(signal: Signal, wait_ms: Option<i64>) -> Pause {
        Pause {
            signal,
            meter: (signal == Signal::Limit).then(|| Meter::Searches.name().to_owned()),
            counted: json!([]),
            wait_ms: wait_ms.unwrap_or_default(),
            started_at: NOW,
            until_at: wait_ms.map(|wait| NOW + wait),
            cleared_at: None,
        }
    }

    #[tokio::test]
    async fn r12_7_the_next_search_waits_for_the_last_of_the_pauses() -> Result<(), Box<dyn Error>>
    {
        let (limit, all) = (Signal::Limit, Signal::Throttled);
        let folder = TempDir::new()?;
        let store = Store::open(folder.path())?;
        for (pauses, hours) in [
            (vec![], Some(0)),
            (vec![stop(all, Some(HOUR_MS))], Some(1)),
            (
                vec![stop(limit, Some(3 * HOUR_MS)), stop(all, Some(HOUR_MS))],
                Some(3),
            ),
            (
                vec![stop(limit, Some(HOUR_MS)), stop(all, Some(3 * HOUR_MS))],
                Some(3),
            ),
            (
                vec![stop(limit, Some(3 * HOUR_MS)), stop(limit, Some(HOUR_MS))],
                Some(3),
            ),
            (
                vec![stop(limit, Some(HOUR_MS)), stop(Signal::Restricted, None)],
                None,
            ),
        ] {
            let mut desk = store.write(a_desk).await?;
            desk.pauses = pauses;
            let expected = hours.map(|hours| NOW + hours * HOUR_MS);
            assert_eq!(
                desk.free_at(Meter::Searches, &[], NOW),
                expected,
                "{:?}",
                desk.pauses
            );
        }
        Ok(())
    }

    #[tokio::test]
    async fn r12_7_after_2_pauses_the_app_reads_the_session_when_the_later_one_ends()
    -> Result<(), Box<dyn Error>> {
        let folder = TempDir::new()?;
        let plan = |db: &Connection| {
            let mut account = store::account(db)?;
            account.state = AccountState::Connected;
            store::set_account(db, &account)?;
            for wait_ms in [HOUR_MS, 3 * HOUR_MS] {
                let pause = Pause {
                    signal: Signal::Throttled,
                    meter: None,
                    counted: json!([]),
                    wait_ms,
                    started_at: NOW,
                    until_at: Some(NOW + wait_ms),
                    cleared_at: None,
                };
                store::pause(db, &pause)?;
            }
            Ok(Desk::read(db, NOW)?.dues(&[], NOW))
        };
        let dues = Store::open(folder.path())?.write(plan).await?;
        let check = Due {
            step: Step::Check,
            at: NOW + 3 * HOUR_MS,
        };
        assert_eq!(dues, [check]);
        Ok(())
    }
}
