//! What the app does next for the referrals, and when (`coding-agent/specs/12-linkedin-plugin.md`,
//! R12.7, R12.11, R12.14 to R12.16 and R12.22). Each look reads everything from the store, so a crash
//! loses nothing.

use std::collections::{HashMap, HashSet};

use findsyoujobs_people::{Budget, Meter};
use findsyoujobs_store::applications::Stage;
use findsyoujobs_store::ops::{self, State};
use findsyoujobs_store::people::{
    self as store, Account, AccountState, Answer, Ask, AskKind, AskState, Company, Employer, Pause,
    Person, Referral, Reply, Spend, Try,
};
use findsyoujobs_store::{Connection, StoreError};
use serde::{Deserialize, Serialize};

use super::{CHECK, FIND, PITCH, READ, REPLY, SEND, SIGN_IN, employer, limits, words};
use crate::error::ErrorCode;

const MINUTE_MS: i64 = 60 * 1_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

/// How often the app reads the replies while asks are out.
const READ_EVERY_MS: i64 = 6 * HOUR_MS;
/// How long an ask that may have gone out waits for each look at it.
pub(super) const LOOK_AGAIN_MS: i64 = 10 * MINUTE_MS;
/// A person who did not accept for this long is put away.
const STALE_MS: i64 = 60 * DAY_MS;
/// How long an application that does not wait gives the app to pick who it asks.
const PICKS_WITHIN_MS: i64 = HOUR_MS;
/// The usual time between 2 asks, for the times on the screen. Each real one is drawn.
const USUAL_GAP_MS: i64 = 5 * MINUTE_MS;

/// Why nothing went to a person, when a message can still reach them.
pub(super) const ALREADY_CONNECTED: &str = "already_connected";

/// Everything the plan looks at.
pub(super) struct Desk {
    pub account: Account,
    pub pauses: Vec<Pause>,
    pub spends: Vec<Spend>,
    /// The best-scored job first.
    pub referrals: Vec<Referral>,
    pub people: Vec<Person>,
    /// The oldest first.
    pub asks: Vec<Ask>,
    pub replies: Vec<Reply>,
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

/// 1 thing to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Read whether the site works again after a pause.
    Check,
    /// Look for an ask that may have gone out.
    Settle(String),
    Send(String),
    /// Read who accepted and who replied.
    Read,
    Find(String),
    Pitch(String),
    /// Read what the replies say.
    Label(Vec<String>),
    /// The wait of an application is over.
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

    /// Whether the candidate lets the app ask people.
    pub fn asks_people(&self) -> bool {
        self.account.asks_first && self.account.state != AccountState::Off
    }

    /// Whether the site takes work now.
    pub fn is_site_open(&self) -> bool {
        self.account.state == AccountState::Connected && limits::stops_all(&self.pauses).is_none()
    }

    /// Whether the app looks for people for an application now.
    pub fn is_searching(&self, application: &str) -> bool {
        self.finds.get(application).is_some_and(is_going)
    }

    /// The companies that the employer of an application can be, while the candidate has to say which.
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

    /// Every ask to a person, the oldest first.
    pub fn asks_to(&self, contact: &str) -> impl Iterator<Item = &Ask> {
        self.asks
            .iter()
            .filter(move |ask| ask.contact_id == contact)
    }

    pub fn replies_of(&self, contact: &str) -> impl DoubleEndedIterator<Item = &Reply> {
        let of = move |reply: &&Reply| reply.contact_id == contact;
        self.replies.iter().filter(of)
    }

    /// The application of an ask, while asks for it still make sense.
    fn asked_for(&self, ask: &Ask) -> Option<(usize, &Referral)> {
        let mut referrals = self.referrals.iter().enumerate();
        referrals.find(|(_, one)| one.application_id == ask.application_id && takes_asks(one))
    }

    /// Whether a person said no.
    pub fn declined(&self, contact: &str) -> bool {
        let last = self.replies_of(contact).next_back();
        last.is_some_and(|reply| reply.answer == Some(Answer::No))
    }

    /// Whether the app may still ask this person, and nobody asked them yet.
    fn is_askable(&self, person: &Person) -> bool {
        let is_free = person.never_at.is_none() && person.archived_at.is_none();
        let is_invited = person.is_invited && person.accepted_at.is_none();
        let mut asks = self.asks_to(&person.contact_id);
        is_free
            && !is_invited
            && asks.all(|ask| {
                ask.state == AskState::NotSent && ask.why.as_deref() == Some(ALREADY_CONNECTED)
            })
    }

    /// The people an application can still ask, the first one first: the nearest to the candidate, then
    /// by what they do at the company.
    fn askable(&self, application: &str) -> Vec<&Person> {
        let mut people: Vec<_> = self
            .people_of(application)
            .filter(|person| self.is_askable(person))
            .collect();
        people.sort_by_key(|person| (person.degree.unwrap_or(4), person.role));
        people
    }

    /// How many people an application waits for.
    fn waits_for(&self, application: &str) -> usize {
        let asks = self.asks.iter().filter(|ask| {
            ask.application_id == application && is_alive(ask) && !self.declined(&ask.contact_id)
        });
        let of_people = asks.map(|ask| ask.contact_id.as_str());
        of_people.collect::<HashSet<_>>().len()
    }

    /// Whether the app has picked everybody that it asks for this application now.
    fn has_picked(&self, referral: &Referral) -> bool {
        let is_full = self.waits_for(&referral.application_id) >= self.most_people();
        let is_searched = referral.searched_at.is_some();
        is_full || (is_searched && self.askable(&referral.application_id).is_empty())
    }

    fn most_people(&self) -> usize {
        usize::from(self.account.people_per_job)
    }

    /// When an application that waits goes out, and why then.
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

    /// When an application that waits goes out if its asks go out at the times in `goes`.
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

    /// When an ask can go out, by its budgets and pauses alone.
    fn may_send_at(&self, ask: &Ask, budgets: &[Budget], now: i64) -> Option<i64> {
        let meter = meter(ask.kind);
        let mut at = limits::free_at(meter, budgets, &self.spends, now)?;
        if let Some(pause) = limits::stops_send(&self.pauses, meter) {
            at = at.max(pause.until_at?);
        }
        Some(at.max(ask.due_at).max(self.account.next_send_at))
    }

    /// The ask that goes out next. A message to a person who accepted goes before an invite.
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

    /// About when each queued ask goes out, if nothing changes.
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

    /// The queued invites whose note carries the ask, in the order they go out.
    fn noted(&self, goes: &HashMap<String, i64>) -> Vec<&Ask> {
        let queued = self.asks.iter().filter(|ask| {
            ask.state == AskState::Queued && ask.kind == AskKind::Invite && !ask.text.is_empty()
        });
        let mut queued: Vec<_> = queued.collect();
        queued.sort_by_key(|ask| goes.get(&ask.id).copied().unwrap_or(i64::MAX));
        queued
    }

    /// The queued invite that takes the last note of the month, and how many notes the month has.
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

    /// Everything there is to do, now or later. The site takes 1 thing at a time.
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

    /// In the order the site gets them when more than 1 is due.
    fn dues_of_the_site(&self, budgets: &[Budget], now: i64) -> Vec<Due> {
        let mut dues = Vec::new();
        let not_before =
            |last: Option<i64>, at: i64| last.map_or(at, |last| at.max(last + HOUR_MS));
        let open = self
            .pauses
            .iter()
            .filter(|pause| pause.cleared_at.is_none());
        if let Some(until) = open.filter_map(|pause| pause.until_at).min() {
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
        if self.asks_people()
            && let Some(free_at) = limits::free_at(Meter::Searches, budgets, &self.spends, now)
        {
            let open = self.referrals.iter().filter(|one| waits(one));
            let open = open.filter(|one| one.searched_at.is_none());
            for referral in open.filter(|one| self.asks_which(one).is_empty()) {
                let tried = self.finds.get(&referral.application_id);
                let tried = tried.filter(|one| one.state != State::Succeeded);
                if let Some(at) = try_at(tried, now) {
                    let step = Step::Find(referral.application_id.clone());
                    let at = at.max(free_at);
                    dues.push(Due { step, at });
                }
            }
        }
        dues
    }

    /// Whether the person of an ask that went out can still accept or reply.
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

/// Whether the application still waits for a referral.
pub(super) fn waits(referral: &Referral) -> bool {
    referral.ended_at.is_none() && referral.stage == Stage::SeekingReferral && takes_asks(referral)
}

/// Whether a referral still helps the application.
fn takes_asks(referral: &Referral) -> bool {
    let is_early = matches!(
        referral.stage,
        Stage::Queued | Stage::SeekingReferral | Stage::Applied
    );
    is_early && !referral.is_archived && !referral.is_closed
}

/// When work that may have failed is due again, or `None` while it goes on.
fn try_at(last: Option<&Try>, now: i64) -> Option<i64> {
    let Some(last) = last else {
        return Some(now);
    };
    if is_going(last) {
        return None;
    }
    let lasts = [
        ErrorCode::GateFailed,
        ErrorCode::SiteChanged,
        ErrorCode::BrowserTimedOut,
    ];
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

/// Brings the rows in line with what is so now: it picks the people to ask, writes the message that
/// follows an accept, and stops what makes no sense any more. It returns whether it changed 1.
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

/// Queues the asks of an application until it waits for as many people as the candidate chose.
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
        queued += usize::from(store::queue(db, id, &person.contact_id, kind, &text, now)?);
    }
    Ok(queued)
}

/// Queues the message to each person who accepted an invite and has not written.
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
        queued += usize::from(store::queue(db, id, contact, kind, &text, now)?);
    }
    Ok(queued)
}

/// Takes the note off each queued invite that finds none left.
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
