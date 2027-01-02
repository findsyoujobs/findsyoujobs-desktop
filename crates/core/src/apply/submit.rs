//! The point of no return. [`settle`] is the 1 place that clicks a form's submit, and the app reads
//! what became of it (`coding-agent/docs/design/applying.md`, section 5.7). [`press_next`] clicks the button of a
//! next page, which sends a form that has no submit.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;

use findsyoujobs_store::apply::{self, End, EvidenceFrom, Status, StepKind};
use tokio::select;
use tokio::sync::oneshot;

use super::code;
use super::fill::{did, keep_picture};
use super::form::{FieldKey, Sheet, Sight, Spot, parted};
use super::refusal;
use super::run::Settling;
use super::steps::Then;
use super::unsent::refused;
use super::waits::{RunWants, Waiting};
use super::words::Said;
use crate::browser::{Answered, BrowserError, Driver, Node, PageError};
use crate::clock::Deadline;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

const LONGEST_NEWS: usize = 40;
const LONGEST_EVIDENCE: usize = 300;

const SENT: [&str; 20] = [
    "thank you for applying",
    "thanks for applying",
    "thank you for your application",
    "thanks for your application",
    "thank you for submitting your application",
    "application has been received",
    "application has been submitted",
    "application has been successfully submitted",
    "application was submitted",
    "application was successfully submitted",
    "application was received",
    "application is submitted",
    "application submitted",
    "application received",
    "application complete",
    "received your application",
    "submitted your application",
    "successfully submitted",
    "submitted successfully",
    "successfully applied",
];
const NOT_YET: [&str; 16] = [
    "not", "t", "cannot", "unable", "failed", "failure", "error", "once", "after", "when", "until",
    "before", "if", "problem", "wrong", "will",
];
const ALREADY: [&str; 7] = [
    "already applied",
    "already submitted",
    "already received",
    "already have an application",
    "previously applied",
    "applied for this job before",
    "duplicate application",
];
const REFUSED: [&str; 12] = [
    "maximum number of applications",
    "we limit applications",
    "couldn t submit",
    "could not submit",
    "unable to submit",
    "not submitted",
    "wasn t submitted",
    "not been submitted",
    "not able to submit",
    "failed to submit",
    "flagged as possible spam",
    "flagged as spam",
];
/// What a form says over its fields when it did not go out.
const INCOMPLETE: [&str; 2] = ["form needs corrections", "missing entry for required field"];
const BROKEN: [&str; 8] = [
    "error verifying",
    "something went wrong",
    "unexpected error",
    "internal server error",
    "try again later",
    "error submitting",
    "problem submitting",
    "service unavailable",
];
const CODE: [&str; 6] = [
    "verification code",
    "security code",
    "confirmation code",
    "one time code",
    "enter the code",
    "code was sent",
];
const ARRIVED: [&str; 9] = [
    "thanks",
    "thank-you",
    "thankyou",
    "thank_you",
    "applied",
    "confirmation",
    "completed",
    "submitted",
    "success",
];
const ALREADY_THERE: &str = "already-received";

/// What the page says of a form after the click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Sent(String),
    AlreadyApplied(String),
    /// The page says in words that nothing went through.
    Refused(String),
    /// The form names fields to put right, so it did not go out.
    Wrong(Vec<(FieldKey, String)>),
    /// The page wants the code that the site mailed before it takes the form. This is what it says of
    /// the code it got.
    Code(Option<String>),
    /// The page wants something else before it takes the form.
    Wants(ErrorCode, String),
    /// Nothing says whether it went out.
    Unclear(String),
}

impl Verdict {
    fn is_told(&self) -> bool {
        !matches!(self, Self::Wants(..) | Self::Unclear(_))
    }

    /// Whether it says that the form did not go out. A page can show that while it still sends the form.
    fn is_refusal(&self) -> bool {
        match self {
            Self::Refused(_) | Self::Wrong(_) | Self::Code(_) => true,
            Self::Wants(code, _) => *code != ErrorCode::CaptchaShown,
            Self::Sent(_) | Self::AlreadyApplied(_) | Self::Unclear(_) => false,
        }
    }

    /// Whether it proves that the app's click did not send the form. Either the server refused all that the page
    /// sent since `before`, or it took nothing that is still in doubt and the same form shows a new error.
    fn proves_unsent(&self, answers: Answered, before: &Shown, now: &Shown) -> bool {
        let is_news = match self {
            Self::Wrong(errors) => errors.iter().any(|(field, words)| {
                let mut old = before.marked.iter();
                !old.any(|(key, said)| key.is_same_question(field) && said == words)
            }),
            Self::Refused(_) => true,
            _ => false,
        };
        let forms = before.forms();
        let is_there = !forms.is_empty() && forms.is_subset(&now.forms());
        match answers {
            Answered::Refused => self.is_refusal(),
            Answered::NoRequest => is_news && is_there,
            Answered::Whole => is_news && is_there || matches!(self, Self::Code(_)),
            Answered::Unclear => false,
        }
    }

    /// What is left of it when the form may be out. A refusal proves nothing then. The candidate can press again
    /// after their own press, and the app can't after its own.
    fn of_a_form_that_may_be_out(self, is_apps: bool) -> Self {
        match self {
            Self::Refused(words) => Self::Unclear(words),
            Self::Wrong(errors) if is_apps => {
                let words = errors.into_iter().map(|(_, words)| words);
                Self::Unclear(words.collect::<Vec<_>>().join(" "))
            }
            Self::Code(said) if is_apps => {
                Self::Unclear(said.unwrap_or_else(|| {
                    "the page asks for the code that its site mailed".to_owned()
                }))
            }
            told => told,
        }
    }
}

/// A form that may go out now, by the app's click or by the candidate's.
pub(super) struct Submit {
    pub run: OpCtx,
    pub application_id: String,
    pub run_id: String,
    pub sheet: Arc<Sheet>,
    pub before: Shown,
    /// The candidate may have sent the form before, so only they press its submit.
    pub is_theirs: bool,
    /// What the candidate takes the page for, or has it for at a pause.
    pub wants: RunWants,
    /// Locked until the database says how the form settled.
    pub settling: Settling,
    pub folder: PathBuf,
    pub pictures: u32,
}

/// What may send the form.
pub(super) enum Press {
    Click(Node),
    /// A mailed code, which some pages take as the press once its last character is there.
    Code(String),
    /// The candidate has the page, or gets it next.
    Hands,
}

/// How a click ended, or what the candidate did in its place.
pub(super) enum Clicked {
    /// The click did not reach the button, so nothing went out.
    Not(BrowserError),
    /// The candidate asked for another answer, so the app did not press.
    Changed,
    /// The form stays open and shows what is wrong, or nobody pressed its submit.
    Open(Vec<(FieldKey, String)>),
    /// The form stays open and waits for a mailed code. This is what it says of the code it got.
    Code(Option<String>),
    /// The run ended this way, and the database says so.
    Ended(End),
}

/// What the page showed before the click, or shows now.
#[derive(Clone, Debug, Default)]
pub(super) struct Shown {
    pub sights: Vec<Sight>,
    /// The errors that came up since the app last looked for what stood there before a click.
    pub errors: Vec<(FieldKey, String)>,
    /// Each error that a field shows, old or new.
    pub marked: Vec<(FieldKey, String)>,
    pub fields: Vec<FieldKey>,
    /// Whether the button that opens the next page of the form is there.
    pub has_next: bool,
    /// Whether the button that sends the form is still there.
    pub has_submit: bool,
    /// Whether the button that sends the form can be pressed.
    pub can_submit: bool,
    /// Whether nobody but the app had the page up to now.
    pub is_apps: bool,
    /// Whether the page has boxes for a mailed code.
    pub wants_code: bool,
    /// What the page says of the code in them.
    pub code_error: Option<String>,
    /// How many requests went to an address that the page sent nothing to while the app filled the form.
    pub news: usize,
}

impl Shown {
    /// The page before a click. What it shows as wrong now is no answer to that click.
    pub async fn before(sheet: &Sheet) -> Result<Self, BrowserError> {
        sheet.remember_errors().await?;
        Self::read(sheet).await
    }

    pub async fn read(sheet: &Sheet) -> Result<Self, BrowserError> {
        let sights = sheet.sights().await?;
        let (boxes, fields) = parted(sheet.seen_fields().await?);
        let buttons = sheet.buttons().await?;
        let marked = |spot: &Spot| Some((spot.key.clone(), spot.field.error.clone()?.words));
        Ok(Self {
            marked: fields.iter().filter_map(marked).collect(),
            fields: fields.iter().map(|spot| spot.key.clone()).collect(),
            has_next: buttons.iter().any(|(_, one)| one.moves_on()),
            is_apps: sheet.tab.page().driver() == Driver::App,
            sights,
            errors: fields.into_iter().filter_map(wrong).collect(),
            has_submit: buttons.iter().any(|(_, one)| one.sends()),
            can_submit: buttons.iter().any(|(_, one)| one.sends() && !one.off),
            wants_code: !boxes.is_empty(),
            code_error: boxes.into_iter().find_map(wrong).map(|(_, words)| words),
            news: sheet.tab.page().news(),
        })
    }

    /// Where the button under the page leads.
    pub fn then(&self) -> Then {
        match (self.has_submit, self.has_next) {
            (true, _) => Then::Submit,
            (false, true) => Then::NextPage,
            (false, false) => Then::Unknown,
        }
    }

    pub fn url(&self) -> &str {
        let own = self.sights.iter().find(|sight| sight.top);
        own.map(|sight| sight.url.as_str()).unwrap_or_default()
    }

    /// Whether the form shows that something in it is wrong, also if it did so before.
    fn is_refusing(&self) -> bool {
        let mut lines = self.sights.iter().flat_map(|sight| &sight.lines);
        !self.marked.is_empty() || lines.any(|line| is_incomplete(line))
    }

    /// The documents that hold a form.
    fn forms(&self) -> BTreeSet<&str> {
        let forms = self.sights.iter().filter(|sight| sight.fields > 0);
        forms.map(Sight::document).collect()
    }

    /// Whether a press of the candidate since `own`, the page before they had it, may have sent the form. A
    /// document takes what it heard with it, so another form says nothing of the press that brought it.
    fn may_be_sent_since(&self, own: &Self) -> bool {
        let heard = |now: &Sight| {
            let mut known = own.sights.iter();
            let known = known.find(|one| one.document() == now.document());
            now.sends() > known.map_or(0, Sight::sends)
        };
        !own.is_apps || self.forms() != own.forms() || self.sights.iter().any(heard)
    }

    /// Whether it is another page of the form that `before` shows. A page that only asks more is the same one.
    fn is_page_after(&self, before: &Self) -> bool {
        let is_gone = |then: &FieldKey| !self.fields.iter().any(|now| now.is_same_question(then));
        let is_other = match before.fields.is_empty() {
            true => !self.fields.is_empty(),
            false => before.fields.iter().any(is_gone),
        };
        (self.has_submit || self.has_next) && is_other
    }

    fn marks(&self) -> Vec<String> {
        self.sights.iter().map(|sight| sight.mark.clone()).collect()
    }
}

fn is_incomplete(line: &str) -> bool {
    Said::new(line).has_any(&INCOMPLETE)
}

fn wrong(spot: Spot) -> Option<(FieldKey, String)> {
    let error = spot.field.error.filter(|error| error.is_new)?;
    Some((spot.key, error.words))
}

/// The parts of a URL's path and of its hash that are whole words of an arrival page.
fn arrivals(url: &str) -> Vec<String> {
    let path = url.split_once("://").map_or(url, |(_, rest)| rest);
    let parts = path.split(['/', '?', '#', '&']).skip(1);
    let parts = parts.map(|part| part.split('.').next().unwrap_or_default().to_lowercase());
    let is_arrival = |part: &String| ARRIVED.contains(&part.as_str()) || part == ALREADY_THERE;
    parts.filter(is_arrival).collect()
}

/// Whether a mark stands inside a mail address, as the dots of `asha.raman@example.com` do.
fn is_in_address((before, after): (&str, &str)) -> bool {
    let start = before.rsplit(char::is_whitespace).next();
    let rest = after.split(char::is_whitespace).next().unwrap_or_default();
    rest.len() > 1 && (rest.contains('@') || start.is_some_and(|start| start.contains('@')))
}

fn sentences(line: &str) -> Vec<&str> {
    let (mut all, mut from) = (Vec::new(), 0);
    for (at, _) in line.match_indices(['.', '!', '?']) {
        if !is_in_address(line.split_at(at)) {
            all.push(&line[from..=at]);
            from = at + 1;
        }
    }
    all.extend((from < line.len()).then(|| &line[from..]));
    all
}

fn evidence<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    let words = lines.collect::<Vec<_>>().join(" ");
    (!words.is_empty()).then(|| words.chars().take(LONGEST_EVIDENCE).collect())
}

fn new_lines<'a>(before: &'a Shown, now: &'a Shown) -> impl Iterator<Item = &'a str> {
    let lines = |shown: &'a Shown| shown.sights.iter().flat_map(|sight| &sight.lines);
    let old: Vec<&String> = lines(before).collect();
    let new = lines(now).filter(move |line| !old.contains(line));
    new.map(String::as_str)
}

/// Reads what became of a form from what the page shows that it did not show before the click.
/// `None` says that nothing tells yet.
pub(super) fn judge(before: &Shown, now: &Shown) -> Option<Verdict> {
    if now.wants_code && (!before.wants_code || now.code_error.is_some()) {
        return Some(Verdict::Code(now.code_error.clone()));
    }
    let news: Vec<(&str, Said)> = new_lines(before, now)
        .flat_map(sentences)
        .map(|sentence| (sentence.trim(), Said::new(sentence)))
        .filter(|(_, said)| said.count() <= LONGEST_NEWS)
        .collect();
    let saying = |phrases: &[&str]| {
        let lines = news.iter().filter(|(_, said)| said.has_any(phrases));
        evidence(lines.map(|(line, _)| *line))
    };
    if let Some(line) = saying(&ALREADY) {
        return Some(Verdict::AlreadyApplied(line));
    }
    if let Some(line) = saying(&REFUSED) {
        return Some(Verdict::Refused(line));
    }
    let good = news.iter().find(|(_, said)| {
        said.has_any(&SENT) && !said.has_any(&NOT_YET)
            || !now.has_submit && said.is_any(&["success", "submitted", "thank you"])
    });
    if let Some((line, _)) = good {
        return Some(Verdict::Sent(line.chars().take(LONGEST_EVIDENCE).collect()));
    }
    let was = arrivals(before.url());
    let has_moved = now.url() != before.url();
    let came = arrivals(now.url());
    let is_there = !news.is_empty() && now.sights.iter().all(|sight| !sight.top || sight.ready);
    if has_moved && is_there && !now.has_submit && came.iter().any(|part| !was.contains(part)) {
        return Some(match came.iter().any(|part| part == ALREADY_THERE) {
            true => Verdict::AlreadyApplied(now.url().to_owned()),
            false => Verdict::Sent(now.url().to_owned()),
        });
    }
    let challenged = |shown: &Shown| shown.sights.iter().any(|sight| sight.challenge);
    if challenged(now) && !challenged(before) {
        let words = "the page shows a CAPTCHA".to_owned();
        return Some(Verdict::Wants(ErrorCode::CaptchaShown, words));
    }
    if let Some(line) = saying(&CODE) {
        return Some(Verdict::Wants(ErrorCode::EmailCodeNeeded, line));
    }
    if let Some(line) = saying(&BROKEN) {
        return Some(Verdict::Unclear(line));
    }
    if !now.can_submit {
        return None;
    }
    match now.errors.is_empty() {
        true => saying(&INCOMPLETE).map(Verdict::Refused),
        false => Some(Verdict::Wrong(now.errors.clone())),
    }
}

/// What the page says after a hand back. An error on a form that nobody sent answers no click. A form
/// that waits for a mailed code still wants it while its submit is off.
fn judge_back(before: &Shown, now: &Shown) -> Option<Verdict> {
    let told = judge(before, now);
    let is_over = matches!(&told, Some(one) if one.is_told() && !matches!(one, Verdict::Wrong(_)));
    if is_over || now.forms().is_empty() {
        return told;
    }
    Some(match now.wants_code && !now.can_submit {
        true => Verdict::Code(None),
        false => Verdict::Wrong(Vec::new()),
    })
}

/// What the page says once the candidate may have sent the form. They can put right what it still shows as
/// wrong, also when it showed the same before. A form that only sent something is theirs to look at.
fn judge_by_hand(sign: Sign, before: &Shown, now: &Shown) -> Option<Verdict> {
    let can_go = now.can_submit || now.has_next;
    let is_theirs = can_go && (now.is_refusing() || sign == Sign::Heard);
    match judge(before, now) {
        Some(Verdict::Refused(words)) if !is_incomplete(&words) => Some(Verdict::Refused(words)),
        None | Some(Verdict::Refused(_)) if is_theirs => Some(Verdict::Wrong(now.errors.clone())),
        told => told,
    }
}

fn ended(verdict: Verdict, url: String, failed: Option<&BrowserError>) -> Clicked {
    let end = |status, code: Option<ErrorCode>, detail: String, evidence: String| End {
        status,
        code: code.map(|code| code.to_string()),
        detail,
        final_url: url,
        evidence_from: (!evidence.is_empty()).then_some(EvidenceFrom::Page),
        evidence,
    };
    let nothing = String::new();
    Clicked::Ended(match verdict {
        Verdict::Sent(words) => end(Status::Submitted, None, nothing, words),
        Verdict::AlreadyApplied(words) => end(Status::AlreadyApplied, None, nothing, words),
        Verdict::Refused(words) => end(
            Status::NotSubmitted,
            Some(ErrorCode::SubmitRefused),
            words.clone(),
            words,
        ),
        Verdict::Wants(_, words) | Verdict::Unclear(words) => end(
            Status::Unconfirmed,
            Some(ErrorCode::SubmitUnconfirmed),
            match failed {
                Some(error) => format!("{words}, and the click ended with {error}"),
                None => words,
            },
            nothing,
        ),
        Verdict::Wrong(fields) => return Clicked::Open(fields),
        Verdict::Code(refused) => return Clicked::Code(refused),
    })
}

/// What the page shows after a press on the button of its next page.
pub(super) struct Next {
    pub is_new: bool,
    pub errors: Vec<(FieldKey, String)>,
    /// What the page says, when that press may have sent the form.
    pub may_be_out: Option<String>,
}

/// Clicks the button of a form's next page. Once the page sent something, only another page of the form or a proof
/// says that the form itself is not out.
pub(super) async fn press_next(
    sheet: &Sheet,
    before: &Shown,
    button: &Node,
) -> Result<Next, BrowserError> {
    let page = sheet.tab.page();
    sheet.listen().await?;
    sheet.click(button).await?;
    let changed = sheet.changed(&before.marks(), Deadline::FORM_SHOWS).await?;
    let is_kept = |now: &Shown| {
        let wrong = Verdict::Wrong(now.errors.clone());
        page.news() == before.news
            || now.is_page_after(before)
            || wrong.proves_unsent(page.answers(), before, now)
    };
    let mut now = Shown::read(sheet).await?;
    if !is_kept(&now) {
        sheet.rests(Deadline::SUBMIT_ANSWER).await?;
        now = Shown::read(sheet).await?;
    }
    let says = || evidence(new_lines(before, &now)).unwrap_or_default();
    Ok(Next {
        is_new: changed.is_some(),
        may_be_out: (!is_kept(&now)).then(says),
        errors: now.errors.clone(),
    })
}

/// Whether an error of the click proves that nothing was pressed. Every other error leaves it open.
pub(super) fn proves_no_press(error: &BrowserError) -> bool {
    matches!(
        error,
        BrowserError::Page(
            PageError::ClickBlocked { .. }
                | PageError::TargetDisabled
                | PageError::TargetHidden
                | PageError::WrongField { .. }
                | PageError::SelectorMissing { .. }
                | PageError::TakenOver
        )
    )
}

/// What the app read of a form that may be out.
struct Read {
    verdict: Verdict,
    /// The last address the page showed. A page that waits for its server may answer nothing more.
    url: String,
    /// The page proves that the app's click did not send the form.
    is_unsent: bool,
}

/// Reads the page until it says what became of the form, or the deadline passes. A refusal counts only
/// when the page still shows it after its last answer. `own` becomes the page as it last was before the
/// candidate took it.
async fn read(form: &Submit, is_clicked: bool, sign: Sign, own: &mut Shown) -> Read {
    let (sheet, before, clock) = (&form.sheet, &form.before, &form.run.core.clock);
    let mut url = before.url().to_owned();
    let (mut shown, mut is_unsent) = (None, false);
    let read = async {
        let mut known = Vec::new();
        if is_clicked || sign > Sign::Nothing {
            form.run.progress(0.9, "sending");
        }
        if is_clicked {
            known = before.marks();
        }
        let mut refusal = None;
        loop {
            match sheet.changed(&known, Deadline::SUBMIT_ANSWER).await {
                Ok(Some(_)) => {}
                Ok(None) => return None,
                Err(error) => return Some(Verdict::Unclear(error.to_string())),
            }
            match Shown::read(sheet).await {
                Ok(now) => {
                    now.url().clone_into(&mut url);
                    shown = evidence(new_lines(before, &now));
                    if now.is_apps {
                        own.clone_from(&now);
                    }
                    let says = match (is_clicked, sign) {
                        (true, Sign::Nothing) => judge(before, &now),
                        (false, Sign::Nothing) => judge_back(before, &now),
                        (_, sign) => judge_by_hand(sign, before, &now),
                    };
                    match says {
                        Some(verdict) if verdict.is_refusal() => {
                            let page = sheet.tab.page();
                            let sent = page.requests();
                            if refusal.replace(sent) == Some(sent) {
                                is_unsent = verdict.proves_unsent(page.answers(), before, &now);
                                return Some(verdict);
                            }
                            match sheet.rests(Deadline::SUBMIT_ANSWER).await {
                                Ok(true) => {}
                                Ok(false) => return None,
                                Err(error) => return Some(Verdict::Unclear(error.to_string())),
                            }
                        }
                        Some(verdict) => return Some(verdict),
                        None => known.extend(now.marks()),
                    }
                }
                Err(BrowserError::Page(PageError::NodeGone { .. })) => {}
                Err(error) => return Some(Verdict::Unclear(error.to_string())),
            }
        }
    };
    let verdict = match clock.within(Deadline::SUBMIT_ANSWER, read).await {
        Ok(Some(verdict)) => verdict,
        Ok(None) | Err(_) => Verdict::Unclear(match shown {
            Some(words) => format!("the page did not say whether it sent the form: {words}"),
            None => "the page said nothing in time".to_owned(),
        }),
    };
    Read {
        verdict,
        url,
        is_unsent,
    }
}

/// What says that the form may have gone out while it was not the app's click that sends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sign {
    Nothing,
    /// The page sent data to an address of its own for it.
    Heard,
    /// The candidate pressed what sends a form.
    Pressed,
}

/// What the candidate did with the page.
struct Back {
    /// They gave it back, or sent the form. Otherwise they stopped the run, or the page ended.
    goes_on: bool,
    sign: Sign,
}

/// Whether the page sent what may be the form since it was as in `own`. It may do so a moment after the last key.
async fn hears(sheet: &Sheet, own: &Shown) -> bool {
    let page = sheet.tab.page();
    if page.news() == own.news
        && let Err(error) = sheet.rests(Deadline::PAGE_RETRIES).await
    {
        eprintln!("the page ended before it rested: {error}");
    }
    page.news() > own.news
}

/// Keeps a step of a form that may be out. A store that can't keep it ends no such run, because the run
/// still has to read what became of the form.
async fn keep(form: &Submit, kind: StepKind) {
    if let Err(error) = did(&form.run, &form.run_id, kind).await {
        eprintln!("the record of a run lacks the step {kind}: {error}");
    }
}

/// Ends once the candidate has the page. They take it by themselves, or the form waits for what it `wants` from them.
async fn taken(form: &Submit, wants: RunWants) -> Result<(), PageError> {
    let page = form.sheet.tab.page();
    let _waits = (page.driver() == Driver::App)
        .then(|| Waiting::begin(&form.run.core, &form.application_id, wants));
    page.taken().await
}

/// Whether the wait for the candidate ended with the run and its page still there.
async fn goes_on(form: &Submit, wait: impl Future<Output = Result<(), PageError>>) -> bool {
    select! {
        biased;
        () = form.run.cancel.cancelled() => false,
        waited = wait => waited
            .inspect_err(|error| eprintln!("the page ended in the candidate's hands: {error}"))
            .is_ok(),
    }
}

/// Waits until the candidate gave the page back. At a pause it also ends once the page says that the employer has the
/// form. They may have sent it since `own`, and the store says so from their first press on.
async fn handed_back(form: &Submit, own: &Shown) -> Result<Back, CoreError> {
    let page = form.sheet.tab.page();
    let pressed = async {
        taken(form, RunWants::Captcha).await?;
        keep(form, StepKind::Taken).await;
        page.pressed_or_back().await
    };
    let back = async {
        page.handed_back().await?;
        keep(form, StepKind::HandedBack).await;
        Ok(())
    };
    let keeps_a_press = async || {
        if !page.has_candidates_press() {
            return Ok(false);
        }
        let (id, now) = (form.run_id.clone(), form.run.core.clock.now());
        let press = move |db: &_| apply::submitting(db, &id, now, false);
        let kept = form.run.core.store.write(press).await;
        kept.inspect(|_| form.run.core.live.changed())
    };
    let has_page = goes_on(form, pressed).await;
    keeps_a_press().await?;
    let is_pressed = page.has_candidates_press();
    let over = async {
        select! {
            back = back => back,
            Ok(_) = told(form), if is_pressed && form.wants == RunWants::Look => Ok(()),
        }
    };
    let goes_on = has_page && goes_on(form, over).await;
    keeps_a_press().await?;
    let sign = if !page.has_candidates_press() {
        Sign::Nothing
    } else if Shown::read(&form.sheet)
        .await
        .map_or(true, |now| now.may_be_sent_since(own))
    {
        Sign::Pressed
    } else if hears(&form.sheet, own).await {
        Sign::Heard
    } else {
        Sign::Nothing
    };
    Ok(Back { goes_on, sign })
}

/// Reads what became of the form, after a click of the app or else once there is a `sign` of another press. It
/// gives the last such sign too. A CAPTCHA is the candidate's to solve, and while they have the page only its own
/// word ends the wait. What the page sends after a click of the app is the answer to that click.
async fn settled(
    form: &Submit,
    is_clicked: bool,
    mut sign: Sign,
) -> Result<(Read, Sign), CoreError> {
    let (mut own, mut is_last) = (form.before.clone(), false);
    loop {
        let read = read(form, is_clicked, sign, &mut own).await;
        let is_puzzle = matches!(read.verdict, Verdict::Wants(ErrorCode::CaptchaShown, _));
        let is_taken = form.sheet.tab.page().driver() != Driver::App;
        if is_last || read.verdict.is_told() || !is_puzzle && !is_taken {
            return Ok((read, sign));
        }
        if is_puzzle {
            form.run.progress(0.9, "captcha");
            keep(form, StepKind::Puzzle).await;
        }
        let back = handed_back(form, &own).await?;
        is_last = !back.goes_on;
        if !is_clicked || back.sign == Sign::Pressed {
            sign = sign.max(back.sign);
        }
    }
}

/// Ends once the page says that the employer has the form, which the candidate may have sent.
async fn told(form: &Submit) -> Result<Clicked, BrowserError> {
    let mut known = Vec::new();
    loop {
        let changed = form.sheet.changed(&known, Deadline::SUBMIT_ANSWER).await?;
        if changed.is_some()
            && let Ok(now) = Shown::read(&form.sheet).await
        {
            known = now.marks();
            if let Some(verdict @ (Verdict::Sent(_) | Verdict::AlreadyApplied(_))) =
                judge(&form.before, &now)
            {
                return Ok(ended(verdict, now.url().to_owned(), None));
            }
        }
    }
}

/// Ends once the candidate says that the form did not go out.
async fn said_unsent(form: &Submit) -> Result<(), CoreError> {
    let ctx = &form.run.core;
    loop {
        let told = ctx.told.notified();
        let mut told = pin!(told);
        told.as_mut().enable();
        let id = form.run_id.clone();
        let run = ctx.store.read(move |db| apply::get(db, &id)).await?;
        if run.is_none_or(|run| run.submitted_at.is_none()) {
            return Ok(());
        }
        told.await;
    }
}

/// Makes the `press` and settles what became of it. This is the point of no return: the database says
/// that the form may be out before the mouse moves, and it refuses each click until a proof or the word of
/// the candidate takes that back.
///
/// The work goes on in a task of its own, so a cancel or a dropped run never loses its end.
pub(super) async fn settle(form: Submit, press: Press) -> Result<Clicked, CoreError> {
    let settling = Arc::clone(&form.settling).lock_owned().await;
    let (sender, receiver) = oneshot::channel();
    tokio::spawn(async move {
        let _settling = settling;
        let clicked = clicked(&form, &press).await;
        let Err(unheard) = sender.send(clicked) else {
            return;
        };
        if !matches!(unheard, Ok(Clicked::Ended(_)))
            && let Err(error) = keep_end(&form.run.core, &form.run_id, &End::cancelled()).await
        {
            eprintln!("the end of a cancelled run was not kept: {error}");
        }
        form.run.ended_late();
    });
    let lost = |_| CoreError::new(ErrorCode::RunPanicked, "the submit ended with no word");
    receiver.await.map_err(lost)?
}

/// Keeps how a run ended, and gives the end that the database took for it.
pub(super) async fn keep_end(ctx: &Ctx, run_id: &str, end: &End) -> Result<End, CoreError> {
    let (id, end, now) = (run_id.to_owned(), end.clone(), ctx.clock.now());
    Ok(ctx
        .store
        .write(move |db| apply::end(db, &id, &end, now))
        .await?)
}

/// What the database says to a press of the app.
pub(super) enum Passed {
    /// The form may be out from now on. This is the time of an earlier press that may have sent it.
    Goes(Option<i64>),
    /// The candidate asked for another answer, so the app goes back to the form.
    Changed,
}

/// Keeps in the database that the form may be out from `now` on, for a click of the app on its submit or for another
/// press of the app. Fails if the form may not go out.
pub(super) async fn passes(
    run: &OpCtx,
    run_id: &str,
    now: i64,
    is_clicked: bool,
) -> Result<Passed, CoreError> {
    let id = run_id.to_owned();
    let pass = move |db: &_| {
        if let Some(unsent) = refused(db)? {
            return Ok(Err(unsent));
        }
        let run = apply::get(db, &id)?;
        let pressed_at = run.as_ref().and_then(|run| run.submitted_at);
        if apply::submitting(db, &id, now, is_clicked)? {
            return Ok(Ok(Passed::Goes(pressed_at)));
        }
        if is_clicked && !apply::open_changes(db, &id)?.is_empty() {
            return Ok(Ok(Passed::Changed));
        }
        let refused = run.map_or(Ok(None), |run| refusal(db, &run.application_id))?;
        Ok(Err(refused.unwrap_or((ErrorCode::AlreadySent, id))))
    };
    let passed = run.core.store.write(pass).await?;
    passed.map_err(|(code, detail)| CoreError::new(code, detail))
}

async fn clicked(form: &Submit, press: &Press) -> Result<Clicked, CoreError> {
    let (ctx, run_id) = (&form.run.core, &form.run_id);
    let (is_clicked, is_by_hand) = (
        matches!(press, Press::Click(_)),
        matches!(press, Press::Hands),
    );
    if is_by_hand {
        select! {
            taken = taken(form, form.wants) => taken.map_err(BrowserError::from)?,
            () = form.run.cancel.cancelled() => return Ok(Clicked::Open(Vec::new())),
            said = said_unsent(form), if form.is_theirs => {
                return said.map(|()| Clicked::Open(Vec::new()));
            }
            clicked = told(form), if form.is_theirs => {
                let clicked = clicked?;
                if let Clicked::Ended(end) = &clicked {
                    keep_end(ctx, run_id, end).await?;
                }
                return Ok(clicked);
            }
        }
    }
    form.sheet.listen().await?;
    let (id, now) = (run_id.clone(), ctx.clock.now());
    let pressed_at = if is_by_hand {
        let run = ctx.store.read(move |db| apply::get(db, &id)).await?;
        run.and_then(|run| run.submitted_at)
    } else {
        match passes(&form.run, run_id, now, is_clicked).await? {
            Passed::Goes(pressed_at) => pressed_at,
            Passed::Changed => return Ok(Clicked::Changed),
        }
    };
    let go_back = async |pressed_at| {
        let id = run_id.to_owned();
        let back = move |db: &_| apply::go_back(db, &id, pressed_at);
        ctx.store.write(back).await
    };
    let take_back = async || {
        let id = run_id.to_owned();
        let undo = move |db: &_| match is_clicked {
            true => apply::never_pressed(db, &id),
            false => apply::go_back(db, &id, pressed_at),
        };
        ctx.store.write(undo).await
    };
    if !is_by_hand && form.run.cancel.is_cancelled() {
        take_back().await?;
        return Err(CoreError::new(
            ErrorCode::Cancelled,
            "the run was cancelled",
        ));
    }
    let (failed, sign) = match press {
        Press::Click(button) => (form.sheet.click(button).await.err(), Sign::Nothing),
        Press::Hands => {
            let _waits = (form.wants == RunWants::Look)
                .then(|| Waiting::begin(ctx, &form.application_id, RunWants::Look));
            let back = handed_back(form, &form.before).await?;
            if !back.goes_on && back.sign == Sign::Nothing {
                go_back(pressed_at).await?;
                return Ok(Clicked::Open(Vec::new()));
            }
            (None, back.sign)
        }
        Press::Code(code) => {
            let failed = code::type_in(&form.sheet, code).await.err();
            if failed.is_none() {
                keep(form, StepKind::CodeTyped).await;
            }
            if !hears(&form.sheet, &form.before).await {
                take_back().await?;
                return Ok(failed.map_or(Clicked::Open(Vec::new()), Clicked::Not));
            }
            (failed, Sign::Heard)
        }
    };
    let failed = match failed {
        Some(error) if is_clicked && proves_no_press(&error) => {
            take_back().await?;
            return Ok(Clicked::Not(error));
        }
        failed => failed,
    };
    let (read, sign) = settled(form, is_clicked, sign).await?;
    let answers = form.sheet.tab.page().statuses();
    let failed_ones = answers.iter().filter(|status| **status == Some(0)).count();
    eprintln!("the press got the answers {answers:?}, and {failed_ones} requests failed");
    let is_apps = is_clicked && sign == Sign::Nothing;
    let may_be_out = match sign {
        Sign::Pressed => true,
        _ if is_by_hand => sign == Sign::Heard,
        _ => !read.is_unsent,
    };
    let pressed_at = may_be_out.then_some(now).or(pressed_at);
    let verdict = match (pressed_at, read.verdict) {
        (Some(_), verdict) => verdict.of_a_form_that_may_be_out(is_apps),
        (None, Verdict::Unclear(_) | Verdict::Wants(..)) if is_by_hand => {
            Verdict::Wrong(Vec::new())
        }
        (None, verdict) => verdict,
    };
    let clicked = ended(verdict, read.url, failed.as_ref());
    if let Clicked::Ended(end) = &clicked {
        if end.status == Status::NotSubmitted {
            go_back(None).await?;
        }
        keep_end(ctx, run_id, end).await?;
        if end.status == Status::Unconfirmed {
            let (folder, number) = (form.folder.clone(), form.pictures + 1);
            let kept = keep_picture(ctx, &form.sheet, folder, run_id, number).await;
            if let Err(error) = kept {
                eprintln!("the run has no picture of the page after its click: {error}");
            }
        }
        return Ok(clicked);
    }
    go_back(pressed_at).await?;
    Ok(clicked)
}

#[cfg(test)]
mod hand_test;

#[cfg(test)]
#[cfg(unix)]
pub(super) mod press_test;

#[cfg(test)]
mod tests {
    use super::*;

    const FORM: &str = "https://jobs.example/kelpie/1/apply";

    fn shown(url: &str, lines: &[&str], has_submit: bool) -> Shown {
        Shown {
            sights: vec![Sight {
                url: url.to_owned(),
                lines: lines.iter().map(|&line| line.to_owned()).collect(),
                top: true,
                ready: true,
                ..Sight::default()
            }],
            errors: Vec::new(),
            marked: Vec::new(),
            fields: Vec::new(),
            has_next: false,
            has_submit,
            can_submit: has_submit,
            is_apps: true,
            wants_code: false,
            code_error: None,
            news: 0,
        }
    }

    #[test]
    fn a_page_says_what_became_of_a_form_in_its_own_words() {
        let before = shown(FORM, &["Thank you for your interest in applying"], true);
        let words = |text: &str| text.to_owned();
        for (url, line, has_submit, wanted) in [
            (
                FORM,
                "Thank you for applying.",
                false,
                Some(Verdict::Sent(words("Thank you for applying."))),
            ),
            (
                FORM,
                "Success",
                false,
                Some(Verdict::Sent(words("Success"))),
            ),
            (FORM, "Success", true, None),
            (
                FORM,
                "Your application was not submitted successfully",
                true,
                Some(Verdict::Refused(words(
                    "Your application was not submitted successfully",
                ))),
            ),
            (
                FORM,
                "Once your application has been submitted we will write to you",
                true,
                None,
            ),
            (
                FORM,
                "You have already applied to this job.",
                true,
                Some(Verdict::AlreadyApplied(words(
                    "You have already applied to this job.",
                ))),
            ),
            (
                FORM,
                "Something went wrong. Please try again.",
                true,
                Some(Verdict::Unclear(words("Something went wrong."))),
            ),
            (
                "https://jobs.example/kelpie/1/thanks",
                "Kelpie",
                false,
                Some(Verdict::Sent(words("https://jobs.example/kelpie/1/thanks"))),
            ),
            ("https://jobs.example/thanksgiving", "Kelpie", false, None),
            (FORM, "Submitting...", true, None),
        ] {
            let now = shown(
                url,
                &["Thank you for your interest in applying", line],
                has_submit,
            );
            assert_eq!(judge(&before, &now), wanted, "{url} {line}");
        }
    }

    #[test]
    fn r11_16_an_unclear_end_names_the_error_of_its_click() {
        let detail = |failed: Option<&BrowserError>| {
            let silence = Verdict::Unclear("the page said nothing in time".to_owned());
            match ended(silence, FORM.to_owned(), failed) {
                Clicked::Ended(end) => Some(end.detail),
                _ => None,
            }
        };
        let missed = BrowserError::Page(PageError::ClickNotReceived);
        let both = "the page said nothing in time, and the click ended with click_not_received";
        assert_eq!(detail(Some(&missed)), Some(both.to_owned()));
        let silence = "the page said nothing in time";
        assert_eq!(detail(None), Some(silence.to_owned()));
    }

    #[test]
    fn r11_16_a_sentence_of_the_page_keeps_its_whole_mail_address() {
        let before = shown(FORM, &["Email"], true);
        let asks = "A verification code was sent to asha.raman@example.com.";
        let now = shown(
            FORM,
            &["Email", &format!("{asks} To submit, enter it.")],
            true,
        );
        let end = Verdict::Wants(ErrorCode::EmailCodeNeeded, asks.to_owned());
        assert_eq!(judge(&before, &now), Some(end));
        let glued = shown(
            FORM,
            &["Thank you for applying.We will write to you."],
            false,
        );
        let sent = Verdict::Sent("Thank you for applying.".to_owned());
        assert_eq!(judge(&before, &glued), Some(sent));
    }

    #[test]
    fn a_form_is_wrong_only_when_it_can_be_sent_again() {
        let before = shown(FORM, &["Phone"], true);
        let key = FieldKey {
            section: String::new(),
            within: String::new(),
            label: "Phone".to_owned(),
            nth: 0,
        };
        let errors = vec![(key, "Enter a valid phone number.".to_owned())];
        let now = Shown {
            errors: errors.clone(),
            ..before.clone()
        };
        assert_eq!(judge(&before, &now), Some(Verdict::Wrong(errors)));
        let still_sending = Shown {
            can_submit: false,
            ..now
        };
        assert_eq!(judge(&before, &still_sending), None);
    }

    #[test]
    fn boxes_for_a_mailed_code_ask_for_it_and_a_new_error_on_them_asks_again() {
        let form = shown(FORM, &["Email"], true);
        let wanted = Shown {
            wants_code: true,
            can_submit: false,
            ..shown(FORM, &["Email", "Une ligne", "Code"], true)
        };
        assert_eq!(judge(&form, &wanted), Some(Verdict::Code(None)));
        assert_eq!(
            judge(&wanted, &wanted.clone()),
            None,
            "the page still sends"
        );
        let words = "That code is not right.".to_owned();
        let refused = Shown {
            code_error: Some(words.clone()),
            ..wanted.clone()
        };
        let again = Some(Verdict::Code(Some(words)));
        assert_eq!(judge(&wanted, &refused), again);
        assert_eq!(judge(&refused, &refused.clone()), again, "a third code");
        let thanks = shown(FORM, &["Thank you for applying."], false);
        assert!(matches!(judge(&wanted, &thanks), Some(Verdict::Sent(_))));
    }

    #[test]
    fn a_code_that_the_app_finds_no_boxes_for_ends_the_run_by_name() {
        let form = shown(FORM, &["Email"], true);
        let line = "Enter the code that we sent you";
        let now = shown(FORM, &["Email", line], true);
        let end = Verdict::Wants(ErrorCode::EmailCodeNeeded, line.to_owned());
        assert_eq!(judge(&form, &now), Some(end));
    }

    #[test]
    fn an_address_alone_proves_nothing_until_its_page_is_there() {
        let before = shown(FORM, &["Phone"], true);
        let thanks = "https://jobs.example/kelpie/1/thanks";
        let empty = shown(thanks, &[], false);
        assert_eq!(judge(&before, &empty), None);
        let mut loading = shown(thanks, &["Kelpie"], false);
        loading.sights[0].ready = false;
        assert_eq!(judge(&before, &loading), None);
    }

    #[test]
    fn words_the_page_showed_before_the_click_prove_nothing() {
        let before = shown(FORM, &["Application received"], true);
        assert_eq!(judge(&before, &before.clone()), None);
    }
}
