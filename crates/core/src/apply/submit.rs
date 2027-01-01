//! The point of no return. [`settle`] is the 1 place that clicks a form's submit, and the app reads
//! what became of it (`coding-agent/docs/design/applying.md`, section 5.7).

use std::path::PathBuf;
use std::sync::Arc;

use findsyoujobs_store::apply::{self, End, EvidenceFrom, Status};
use tokio::select;
use tokio::sync::oneshot;

use super::fill::keep_picture;
use super::form::{FieldKey, SENDS, Sheet, Sight, Spot, parted};
use super::refusal;
use super::run::Settling;
use super::unsent::refused;
use super::words::Said;
use crate::browser::{BrowserError, Driver, Node, PageError};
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
}

/// A form that may go out now, by the app's click or by the candidate's.
pub(super) struct Submit {
    pub run: OpCtx,
    pub run_id: String,
    pub sheet: Arc<Sheet>,
    pub before: Shown,
    /// Locked until the database says how the form settled.
    pub settling: Settling,
    pub folder: PathBuf,
    /// How many pictures of the page the folder holds.
    pub pictures: u32,
}

/// How a click ended, or what the candidate did in its place.
pub(super) enum Clicked {
    /// The click did not reach the button, so nothing went out.
    Not(BrowserError),
    /// The form stays open, and may show what is wrong.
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
    pub errors: Vec<(FieldKey, String)>,
    /// Whether the button that sends the form is still there.
    pub has_submit: bool,
    /// Whether that button can be pressed.
    pub can_submit: bool,
    /// Whether the page has boxes for a mailed code.
    pub wants_code: bool,
    /// What the page says of the code in them.
    pub code_error: Option<String>,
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
        Ok(Self {
            sights,
            errors: fields.into_iter().filter_map(wrong).collect(),
            has_submit: buttons.iter().any(|(_, one)| one.sends()),
            can_submit: buttons.iter().any(|(_, one)| one.sends() && !one.off),
            wants_code: !boxes.is_empty(),
            code_error: boxes.into_iter().find_map(wrong).map(|(_, words)| words),
        })
    }

    pub fn url(&self) -> &str {
        let own = self.sights.iter().find(|sight| sight.top);
        own.map(|sight| sight.url.as_str()).unwrap_or_default()
    }

    /// Whether the form still waits for its click, once the candidate had the page.
    fn is_open_since(&self, before: &Self) -> bool {
        let sends = |text: &&String| Said::new(text).is_any(&SENDS);
        let sent = |shown: &Self| {
            let presses = shown.sights.iter().flat_map(|sight| &sight.presses);
            presses.filter(sends).count()
        };
        let document = |sight: &Sight| sight.mark.split(' ').next().map(str::to_owned);
        let here: Vec<_> = self.sights.iter().map(document).collect();
        let mut forms = before.sights.iter().filter(|sight| sight.fields > 0);
        sent(self) <= sent(before)
            && self.sights.iter().any(|sight| sight.fields > 0)
            && (!before.has_submit || forms.all(|form| here.contains(&document(form))))
    }

    fn marks(&self) -> Vec<String> {
        self.sights.iter().map(|sight| sight.mark.clone()).collect()
    }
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

/// The first words of `lines`, or `None` when there are none.
fn evidence<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    let words = lines.collect::<Vec<_>>().join(" ");
    (!words.is_empty()).then(|| words.chars().take(LONGEST_EVIDENCE).collect())
}

/// The lines that the page did not show before the click.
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
    if is_over || !now.is_open_since(before) {
        return told;
    }
    Some(match now.wants_code && !now.can_submit {
        true => Verdict::Code(None),
        false => Verdict::Wrong(Vec::new()),
    })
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
        Verdict::Wants(code, words) => end(Status::Blocked, Some(code), words, nothing),
        Verdict::Unclear(words) => end(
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

/// Whether an error of the click proves that nothing was pressed. Every other error leaves it open.
fn proves_no_press(error: &BrowserError) -> bool {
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

/// Reads the page until it says what became of the form, or the deadline passes. A refusal counts only
/// when the page still shows it after its last answer. It gives the last address the page showed too,
/// because a page that waits for its server may answer nothing more.
async fn read(form: &Submit, is_clicked: bool) -> (Verdict, String) {
    let (sheet, before, clock) = (&form.sheet, &form.before, &form.run.core.clock);
    let mut url = before.url().to_owned();
    let mut shown = None;
    let read = async {
        let mut known = Vec::new();
        if is_clicked {
            form.run.progress(0.9, "sending");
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
                    let judge = if is_clicked { judge } else { judge_back };
                    match judge(before, &now) {
                        Some(verdict) if verdict.is_refusal() => {
                            let sent = sheet.tab.page().requests();
                            if refusal.replace(sent) == Some(sent) {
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
    (verdict, url)
}

/// `false` says that the candidate stopped the run, or that the page ended.
async fn handed_back(form: &Submit) -> bool {
    select! {
        biased;
        () = form.run.cancel.cancelled() => false,
        back = form.sheet.tab.page().handed_back() => back
            .inspect_err(|error| eprintln!("the page ended in the candidate's hands: {error}"))
            .is_ok(),
    }
}

/// A CAPTCHA is the candidate's to solve, and while they have the page only its own word ends the wait.
async fn settled(form: &Submit, is_clicked: bool) -> (Verdict, String) {
    let mut is_last = false;
    loop {
        let (verdict, url) = read(form, is_clicked).await;
        let is_puzzle = matches!(verdict, Verdict::Wants(ErrorCode::CaptchaShown, _));
        if is_last && is_puzzle {
            return (Verdict::Wrong(Vec::new()), url);
        }
        let is_taken = form.sheet.tab.page().driver() != Driver::App;
        if is_last || verdict.is_told() || !is_puzzle && !is_taken {
            return (verdict, url);
        }
        if is_puzzle {
            form.run.progress(0.9, "captcha");
        }
        is_last = !handed_back(form).await;
    }
}

/// Clicks `button` and settles what became of it. This is the point of no return: the database says
/// that the form may be out before the mouse moves, and it refuses a second click by itself. With no
/// button, the candidate has the page, or gets it next.
///
/// The work goes on in a task of its own, so a cancel or a dropped run never loses its end.
pub(super) async fn settle(form: Submit, button: Option<Node>) -> Result<Clicked, CoreError> {
    let settling = Arc::clone(&form.settling).lock_owned().await;
    let (sender, receiver) = oneshot::channel();
    tokio::spawn(async move {
        let _settling = settling;
        let clicked = clicked(&form, button.as_ref()).await;
        let Err(unheard) = sender.send(clicked) else {
            return;
        };
        if !matches!(unheard, Ok(Clicked::Ended(_))) {
            let end = End {
                status: Status::Cancelled,
                code: Some(ErrorCode::Cancelled.to_string()),
                detail: String::new(),
                final_url: String::new(),
                evidence_from: None,
                evidence: String::new(),
            };
            if let Err(error) = keep_end(&form.run.core, &form.run_id, &end).await {
                eprintln!("the end of a cancelled run was not kept: {error}");
            }
        }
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

async fn clicked(form: &Submit, button: Option<&Node>) -> Result<Clicked, CoreError> {
    let (ctx, run_id) = (&form.run.core, &form.run_id);
    if button.is_none() {
        select! {
            taken = form.sheet.tab.page().taken() => taken.map_err(BrowserError::from)?,
            () = form.run.cancel.cancelled() => return Ok(Clicked::Open(Vec::new())),
        }
    }
    let buttons = match button {
        Some(_) => Vec::new(),
        None => form.sheet.buttons().await?,
    };
    let sender = buttons.iter().find(|(_, one)| one.sends());
    let sender = button.or(sender.map(|(node, _)| node));
    form.sheet.listen(sender).await?;
    let (id, now, is_clicked) = (run_id.clone(), ctx.clock.now(), button.is_some());
    let pass = move |db: &_| {
        if is_clicked && let Some(unsent) = refused(db)? {
            return Ok(Err(unsent));
        }
        let run = apply::get(db, &id)?;
        let pressed_at = run.as_ref().and_then(|run| run.submitted_at);
        if apply::submitting(db, &id, now, is_clicked)? {
            return Ok(Ok(pressed_at));
        }
        let refused = run.map_or(Ok(None), |run| refusal(db, &run.application_id))?;
        Ok(Err(refused.unwrap_or((ErrorCode::AlreadySent, id))))
    };
    let passed = ctx.store.write(pass).await?;
    let pressed_at = passed.map_err(|(code, detail)| CoreError::new(code, detail))?;
    let back = async |pressed_at| {
        let id = run_id.to_owned();
        let back = move |db: &_| apply::go_back(db, &id, pressed_at);
        ctx.store.write(back).await
    };
    if is_clicked && form.run.cancel.is_cancelled() {
        back(pressed_at).await?;
        return Err(CoreError::new(
            ErrorCode::Cancelled,
            "the run was cancelled",
        ));
    }
    let clicked = match button {
        Some(button) => form.sheet.click(button).await.map(|_| true),
        None => Ok(handed_back(form).await),
    };
    let failed = match clicked {
        Err(error) if proves_no_press(&error) => {
            back(pressed_at).await?;
            return Ok(Clicked::Not(error));
        }
        clicked => clicked.err(),
    };
    let (verdict, url) = settled(form, is_clicked).await;
    let clicked = ended(verdict, url, failed.as_ref());
    match &clicked {
        Clicked::Ended(end) => {
            keep_end(ctx, run_id, end).await?;
            if end.status == Status::Unconfirmed {
                let (folder, number) = (form.folder.clone(), form.pictures + 1);
                let kept = keep_picture(ctx, &form.sheet, folder, run_id, number).await;
                if let Err(error) = kept {
                    eprintln!("the run has no picture of the page after its click: {error}");
                }
            }
        }
        Clicked::Code(_) => back(None).await?,
        _ if form.sheet.tab.page().requests() == 0 => back(pressed_at).await?,
        _ => back(Some(now)).await?,
    }
    Ok(clicked)
}

#[cfg(test)]
mod hand_test;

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
            has_submit,
            can_submit: has_submit,
            wants_code: false,
            code_error: None,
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
            (
                FORM,
                "Your form needs corrections",
                true,
                Some(Verdict::Refused(words("Your form needs corrections"))),
            ),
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

    /// What Ashby's forms of UiPath and BJAK showed after a press in the lab on 2026-11-04.
    const NEEDS: &str = "Your form needs corrections";
    const AT_UIPATH: &str = "Missing entry for required field: Resume";
    const AT_BJAK: &str = "Missing entry for required field:";

    #[test]
    fn r11_16_a_form_that_needs_corrections_did_not_go_out() {
        let before = shown(FORM, &["Resume"], true);
        let refusing = |line: &str| shown(FORM, &["Resume", NEEDS, line], true);
        for line in [AT_UIPATH, AT_BJAK] {
            let refused = Verdict::Refused(format!("{NEEDS} {line}"));
            assert_eq!(judge(&before, &refusing(line)), Some(refused));
        }
        let now = refusing(AT_UIPATH);
        let still_sending = Shown {
            can_submit: false,
            ..now.clone()
        };
        assert_eq!(judge(&before, &still_sending), None);
        let resume = FieldKey {
            section: String::new(),
            within: String::new(),
            label: "Resume".to_owned(),
            nth: 0,
        };
        let errors = vec![(resume, AT_UIPATH.to_owned())];
        let named = Shown {
            errors: errors.clone(),
            ..now
        };
        assert_eq!(judge(&before, &named), Some(Verdict::Wrong(errors)));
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
