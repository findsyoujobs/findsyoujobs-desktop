//! The `apply` operation, from a queued application to a settled one.

use std::mem;
use std::sync::Arc;

use findsyoujobs_docs::about;
use findsyoujobs_store::applicant::Question;
use findsyoujobs_store::apply::{self, End, EvidenceFrom, Source, Status, StepKind};
use findsyoujobs_store::jobs::{self, Job};
use findsyoujobs_store::people::{self, Referrer};
use findsyoujobs_store::{applicant, applications, documents, resume};
use tokio::select;
use tokio::sync::Mutex;
use tokio::sync::broadcast::error::RecvError;

use super::ask::Material;
use super::captcha::{self, at_captcha};
use super::code;
use super::fill::{Filler, Stop, did};
use super::form::{Button, Sheet};
use super::rules::Me;
use super::steps::Then;
use super::submit::{
    Clicked, Press, Shown, Submit, keep_end, passes, press_next, proves_no_press, settle,
};
use super::unsent::{self, refused};
use super::waits::RunWants;
use super::words::Said;
use super::{ApplyTo, folder_of, refusal};
use crate::app::{NoInput, NoOutput};
use crate::applicant::{Facts, saved};
use crate::browser::{BrowserError, Node, PageError, Watched};
use crate::clock::Deadline;
use crate::countries::{COUNTRIES, Country};
use crate::documents as writing;
use crate::error::{CoreError, ErrorCode};
use crate::places::{Index, Located, index};
use crate::prefs;
use crate::runner::kinds::OpCtx;

/// From a posting to its form, or through its pages.
const MOST_PAGES: usize = 20;
/// A press that changes nothing, this often in a row, ends the run.
const MOST_IDLE: u8 = 3;
/// The first click, and 2 more after the form itself named what to put right.
const MOST_CLICKS: u8 = 3;
/// Fewer fields than this, with no email and no file among them, are a search or a sign-up.
const FEWEST_FIELDS: usize = 4;

const CLOSED: [&str; 19] = [
    "you are looking for doesn t exist",
    "no longer open",
    "no longer accepting",
    "no longer available",
    "no longer active",
    "not accepting applications",
    "position has been filled",
    "job has been filled",
    "job not found",
    "page not found",
    "posting not found",
    "job has expired",
    "posting has expired",
    "position is closed",
    "job is closed",
    "posting is closed",
    "might have closed",
    "may have closed",
    "has been removed",
];

/// What the store holds for 1 application.
struct Found {
    job: Job,
    link: String,
    document_id: String,
    tailored: String,
    /// The candidate's own resume, which the tailored one is a choice of.
    own: String,
    facts: Facts,
    learned: Vec<Question>,
    applied_to: Vec<String>,
    referrer: Option<Referrer>,
}

/// Locked while a form of the run settles.
pub(super) type Settling = Arc<Mutex<()>>;

pub(crate) async fn run(run: OpCtx, input: ApplyTo) -> Result<NoOutput, CoreError> {
    let settling = Settling::default();
    let (cancel, core, id) = (run.cancel.clone(), run.core.clone(), run.id.clone());
    let ended = select! {
        biased;
        () = cancel.cancelled() => None,
        ended = whole(run, input, &settling) => Some(ended),
    };
    if let Some(ended) = ended {
        return ended;
    }
    drop(settling.lock().await);
    let now = core.clock.now();
    let cut_off = move |db: &_| apply::cut_off(db, &id, now);
    core.store.write(cut_off).await?;
    Err(CoreError::new(
        ErrorCode::Cancelled,
        "the run was cancelled",
    ))
}

async fn whole(run: OpCtx, input: ApplyTo, settling: &Settling) -> Result<NoOutput, CoreError> {
    let id = input.application_id;
    run.progress(0.0, "chrome");
    let found = found(&run, &id).await?;
    let ctx = run.core.clone();
    let (application, operation, now) = (id.clone(), run.id.clone(), ctx.clock.now());
    let (document, link) = (found.document_id.clone(), found.link.clone());
    let sends = input.sends;
    let start =
        move |db: &_| apply::start(db, &application, &operation, &document, &link, sends, now);
    let pressed = || CoreError::new(ErrorCode::AlreadySent, "an earlier run has pressed Submit");
    let stops = ctx.store.read(refused).await?.is_some();
    let run_id = ctx.store.write(start).await?.ok_or_else(pressed)?;
    let sent = async {
        let mut filler = opened(run, &run_id, id, found).await?;
        let end = through(&mut filler, sends, stops, settling).await;
        filler.keep_held_back().await?;
        end
    };
    let end = match sent.await {
        Ok(end) => end,
        Err(stop) => {
            let end = End {
                status: stop.status,
                code: Some(stop.code.to_string()),
                evidence_from: (stop.status == Status::NotSubmitted).then_some(EvidenceFrom::Page),
                evidence: String::new(),
                detail: stop.detail,
                final_url: String::new(),
            };
            keep_end(&ctx, &run_id, &end).await?
        }
    };
    match end.code {
        None => Ok(NoOutput {}),
        Some(code) => Err(CoreError::new(
            crate::settings::known("code", &code)?,
            run_id,
        )),
    }
}

/// Reads all that the form may ask, once nothing writes the application's resume any more.
async fn found(run: &OpCtx, id: &str) -> Result<Found, CoreError> {
    let ctx = &run.core;
    let written = async {
        loop {
            let mut events = ctx.events.subscribe();
            let id = id.to_owned();
            let is_written = ctx.store.read(move |db| {
                let last = documents::last_run(db, &id, writing::KIND)?;
                Ok(!last.as_ref().is_some_and(writing::is_going))
            });
            if is_written.await? {
                return Ok::<_, CoreError>(());
            }
            if let Err(error @ RecvError::Closed) = events.recv().await {
                return Err(CoreError::new(
                    ErrorCode::ResumeNotWritten,
                    error.to_string(),
                ));
            }
        }
    };
    let written = ctx.clock.within(Deadline::RESUME_WRITTEN, written).await;
    let late = |_| {
        CoreError::new(
            ErrorCode::ResumeNotWritten,
            "the resume is not ready in time",
        )
    };
    written.map_err(late)??;
    let id = id.to_owned();
    let read = move |db: &_| {
        if let Some(refused) = refusal(db, &id)? {
            return Ok(Err(refused));
        }
        let missing = |what: &str| Ok(Err((ErrorCode::UnknownApplication, what.to_owned())));
        let Some((application, _)) = applications::get(db, &id)? else {
            return missing("the application is gone");
        };
        let (Some((job, _)), Some(document), Some(own), Some(link)) = (
            jobs::get(db, &application.job_id)?,
            documents::newest(db, &id)?,
            resume::get(db)?,
            application.url,
        ) else {
            return missing("its job, its resume or its link is gone");
        };
        Ok(Ok((
            (job, document, own, link),
            (
                applicant::questions(db)?,
                apply::applied_to(db, &id)?,
                people::referred_by(db, &id)?,
            ),
            applicant::facts(db)?,
        )))
    };
    let ((job, document, own, link), (learned, applied_to, referrer), facts) = ctx
        .store
        .read(read)
        .await?
        .map_err(|(code, detail)| CoreError::new(code, detail))?;
    Ok(Found {
        job,
        link,
        document_id: document.id,
        tailored: document.written.markdown,
        own: own.source.markdown,
        facts: saved(facts)?,
        learned,
        applied_to,
        referrer,
    })
}

/// Where a form's location field says the candidate is, and who says so: the posting, or the candidate
/// when they live in the country or the region that it names. No one does for a place that the app can't tell. Then the
/// country that the posting names.
fn place_of(
    job: &Job,
    facts: &Facts,
    places: &Index,
) -> (Option<Located>, Source, Option<&'static Country>) {
    let home = COUNTRIES
        .iter()
        .find(|country| country.code == facts.country);
    let own = |text: &String| (!text.is_empty()).then(|| text.clone());
    let home = home.map(|country| Located {
        city: own(&facts.city),
        region: own(&facts.region),
        country,
    });
    let text = &job.location_text;
    if places.is_unclear(text) {
        return (None, Source::Posting, None);
    }
    let is_around = |home: &Located| places.names_only_around(text, home);
    let posted = places.locate(text);
    let job_in = posted.as_ref().map(|posted| posted.country);
    match posted.filter(|_| !home.as_ref().is_some_and(is_around)) {
        Some(posted) => (Some(posted), Source::Posting, job_in),
        None => (home, Source::Applicant, job_in),
    }
}

async fn opened(run: OpCtx, run_id: &str, id: String, found: Found) -> Result<Filler, Stop> {
    let ctx = run.core.clone();
    unsent::start_chrome(&ctx).await?;
    run.progress(0.0, "resume");
    let folder = folder_of(&ctx, run_id);
    let person = about(&found.own);
    let places = index().await?;
    let facts = found.facts.or(Facts::of_resume(&person, places));
    let (place, place_from, job_in) = place_of(&found.job, &facts, places);
    let pdf = writing::printed(&ctx, &found.tailored, "Resume").await?;
    let name = format!("{} {} Resume", facts.first_name, facts.last_name);
    let resume = writing::keep(folder.clone(), &name, "pdf", pdf).await?;
    let prefs = prefs::get(ctx.clone(), NoInput {}).await?;
    let mut me = Me {
        place,
        place_from,
        job_in,
        places,
        facts,
        about: person,
        job_types: prefs.narrowed_types(),
        floor: prefs.pay_floor.map(|floor| (floor.amount, floor.currency)),
        learned: found.learned,
        company: found.job.company.clone(),
        job_text: found.job.location_text.clone(),
        applied_to: found.applied_to,
        referrer: found.referrer,
        today: [1970, 1, 1],
        resume,
        has_code_apart: false,
        asked_on_earlier_pages: Vec::new(),
    };
    let sheet = Sheet::new(ctx.clone(), unsent::tab_for_a_form(&ctx).await?);
    match sheet.load(&found.link).await {
        Err(BrowserError::Page(PageError::HttpStatus {
            status: 404 | 410,
            url,
        })) => {
            return Err(Stop::new(Status::Failed, ErrorCode::PostingClosed, url));
        }
        loaded => loaded?,
    }
    let live = ctx.live.watch(Some(id.clone()), sheet.tab.page());
    run.progress(0.1, "opening");
    let sheet = Arc::new(to_the_form(sheet, &live).await?);
    me.today = sheet.today().await?;
    let material = Material {
        facts: me.sheet(),
        own: me.own_contacts(),
        resume: found.own,
        posting: format!(
            "Title: {}\nCompany: {}\nLocation: {}\n\n{}",
            found.job.title.trim(),
            found.job.company.trim(),
            found.job.location_text.trim(),
            found.job.description.trim()
        ),
    };
    did(&run, run_id, StepKind::Opened).await?;
    let ids = (run_id.to_owned(), id);
    Ok(Filler::new(run, ids, folder, sheet, me, material, live))
}

/// What stops the app on a page, whatever fields it has.
async fn stopped(sheet: &Sheet, has_solved: bool) -> Result<Vec<String>, Stop> {
    let sights = sheet.sights().await?;
    if sights.iter().any(|sight| sight.passwords > 0) {
        let detail = "the form is behind an account";
        return Err(Stop::new(Status::Blocked, ErrorCode::AccountNeeded, detail));
    }
    if !has_solved && sights.iter().any(|sight| sight.challenge) {
        let detail = "the page shows a CAPTCHA";
        return Err(Stop::new(Status::Blocked, ErrorCode::CaptchaShown, detail));
    }
    Ok(sights.into_iter().map(|sight| sight.mark).collect())
}

/// Goes from the posting to the page with its form, which may be another tab.
async fn to_the_form(mut sheet: Sheet, live: &Watched) -> Result<Sheet, Stop> {
    let not_found = |detail: &str| Err(Stop::new(Status::Failed, ErrorCode::FormNotFound, detail));
    for _ in 0..MOST_PAGES {
        sheet.end_banner().await?;
        let marks = stopped(&sheet, true).await?;
        let spots = sheet.seen_fields().await?;
        let asks_contact = spots.iter().any(|spot| {
            let label = Said::new(&spot.field.label);
            spot.field.control == super::form::Control::File || label.has_any(&["email", "e mail"])
        });
        if !spots.is_empty() && asks_contact || spots.len() >= FEWEST_FIELDS {
            return Ok(sheet);
        }
        stopped(&sheet, false).await?;
        let sights = sheet.sights().await?;
        let lines = sights
            .iter()
            .flat_map(|sight| sight.lines.iter().chain([&sight.title]));
        for line in lines {
            if Said::new(line).has_any(&CLOSED) {
                return Err(Stop::new(
                    Status::Failed,
                    ErrorCode::PostingClosed,
                    line.clone(),
                ));
            }
        }
        let buttons = sheet.buttons().await?;
        let opens = buttons
            .into_iter()
            .filter_map(|(node, one)| Some((one.opens_form()?, node)));
        let opens = opens.min_by_key(|(at, _)| *at);
        if let Some((_, node)) = opens
            && sheet.click(&node).await?.opened
        {
            sheet = sheet.opened().await?;
            live.moved_to(sheet.tab.page()).await;
            continue;
        }
        if sheet.changed(&marks, Deadline::FORM_SHOWS).await?.is_none() {
            return not_found("the page shows no form and no way to one");
        }
    }
    not_found("the posting leads from page to page")
}

/// The button that sends the form, or else the one that opens its next page.
fn onward(buttons: Vec<(Node, Button)>) -> Option<(Node, Button)> {
    let rank = |one: &Button| match (one.sends(), one.moves_on()) {
        (true, _) if one.submits => Some(0),
        (true, _) => Some(1),
        (_, true) => Some(2),
        _ => None,
    };
    let ranked = buttons
        .into_iter()
        .filter_map(|both| Some((rank(&both.1)?, both)));
    ranked.min_by_key(|(rank, _)| *rank).map(|(_, both)| both)
}

fn stuck(detail: &str) -> Stop {
    Stop::new(Status::Failed, ErrorCode::FormStuck, detail)
}

#[derive(Default)]
struct Tries {
    clicks: u8,
    idle: u8,
    /// A CAPTCHA that the candidate solved can stay on the page.
    has_solved: bool,
    before: Shown,
    /// The candidate may have sent the form, so the app fills it and never presses its submit.
    is_theirs: bool,
    /// Before the press that may have made the site mail a code.
    pressed_at: i64,
    /// Before a press on the button of the next page, until the page proves that it did not send the form.
    next_at: Option<i64>,
}

/// Fills page after page up to the button that sends the form. When the run does not `sends`, it stops
/// there. When it `stops`, Chrome holds back each request with data.
async fn to_the_button(
    filler: &mut Filler,
    sends: bool,
    stops: bool,
    tries: &mut Tries,
) -> Result<Node, Stop> {
    let sheet = Arc::clone(&filler.sheet);
    for _ in 0..MOST_PAGES {
        filler.run.progress(0.3, "filling");
        sheet.learn().await?;
        tries.before = Shown::before(&sheet).await?;
        filler.then = tries.before.then();
        filler.fill_page().await?;
        filler.gives_way().await?;
        stopped(&sheet, tries.has_solved).await?;
        let Some((node, button)) = onward(sheet.buttons().await?) else {
            return Err(stuck("the form has no button to send it or to go on"));
        };
        filler.leads(match button.sends() {
            true => Then::Submit,
            false => Then::NextPage,
        });
        if button.off {
            return Err(stuck(&format!("the button \"{}\" is off", button.text)));
        }
        if !button.sends() && !tries.is_theirs {
            filler.picture().await?;
            tries.before = Shown::before(&sheet).await?;
            sheet.tab.begins(&button.text);
            if !stops {
                let now = filler.run.core.clock.now();
                tries.next_at = Some(now);
                passes(&filler.run, &filler.run_id, now, false).await?;
            }
            let next = press_next(&sheet, &tries.before, &node).await;
            let is_kept = match &next {
                Ok(next) => next.may_be_out.is_none(),
                Err(error) => proves_no_press(error),
            } || stops;
            if is_kept && tries.next_at.take().is_some() {
                let id = filler.run_id.clone();
                let back = move |db: &_| apply::go_back(db, &id, None);
                filler.run.core.store.write(back).await?;
            }
            let next = next?;
            let errors = next.errors;
            if errors.is_empty() && next.is_new && is_kept {
                (tries.idle, tries.has_solved) = (0, false);
                filler.turn();
                continue;
            }
            if errors.is_empty() && filler.is_held_back(&button.text) {
                let detail = format!(
                    "\"{}\" needs a request that a test run holds back",
                    button.text
                );
                return Err(Stop::new(
                    Status::Failed,
                    ErrorCode::RequestHeldBack,
                    detail,
                ));
            }
            if let Some(says) = next.may_be_out.filter(|_| !is_kept) {
                filler.picture().await?;
                let detail = format!("\"{}\" may have sent the form. {says}", button.text);
                return Err(Stop::new(
                    Status::Unconfirmed,
                    ErrorCode::SubmitUnconfirmed,
                    detail.trim_end(),
                ));
            }
            tries.idle += 1;
            if tries.idle > MOST_IDLE || tries.idle == MOST_IDLE && errors.is_empty() {
                return Err(stuck(&format!("\"{}\" opens no next page", button.text)));
            }
            filler.put_right(errors, tries.idle == MOST_IDLE);
            continue;
        }
        let refused = sheet.refusals().await?;
        if tries.clicks == MOST_CLICKS {
            let detail = format!("the form still refuses after {MOST_CLICKS} tries");
            return Err(Stop::new(
                Status::NotSubmitted,
                ErrorCode::SubmitRefused,
                detail,
            ));
        }
        if !refused.is_empty() {
            tries.clicks += 1;
            filler.put_right(refused, tries.clicks == MOST_CLICKS);
            continue;
        }
        filler.picture().await?;
        if let Some(stop) = filler.stop_for_held_back_fields() {
            return Err(stop);
        }
        if !sends {
            let detail = "the form is filled up to the button that sends it";
            return Err(Stop::new(Status::Cancelled, ErrorCode::NoSending, detail));
        }
        tries.before = Shown::before(&sheet).await?;
        return Ok(node);
    }
    Err(stuck("the form has too many pages"))
}

/// Fills each page, sends the form once, and settles it. The candidate can take the page meanwhile.
async fn through(
    filler: &mut Filler,
    sends: bool,
    stops: bool,
    settling: &Settling,
) -> Result<End, Stop> {
    let (mut tries, mut blocked, mut code) = (Tries::default(), 0, None);
    let (page, run) = (filler.sheet.tab.page().clone(), filler.run.clone());
    loop {
        let next = async {
            run.works().await?;
            match code.take() {
                Some(code) => Ok(Press::Code(code)),
                None => to_the_button(filler, sends, stops, &mut tries)
                    .await
                    .map(Press::Click),
            }
        };
        let mut found = select! {
            biased;
            taken = page.taken() => taken.map(|()| Press::Hands).map_err(|gone| BrowserError::from(gone).into()),
            press = next => press,
        };
        if let Some(pressed_at) = tries.next_at.take() {
            let id = filler.run_id.clone();
            let keep = move |db: &_| {
                apply::submitting(db, &id, pressed_at, false)?;
                apply::go_back(db, &id, Some(pressed_at))
            };
            filler.run.core.store.write(keep).await?;
        }
        let is_puzzle = matches!(&found, Err(stop) if stop.code == ErrorCode::CaptchaShown);
        if is_puzzle {
            filler.did(StepKind::Puzzle).await?;
        }
        let is_left =
            is_puzzle && !stops && at_captcha(&filler.run.core).await? == captcha::Next::Candidate;
        let is_apps = !is_puzzle && !matches!(found, Ok(Press::Hands | Press::Code(_)));
        if is_left || tries.is_theirs && is_apps {
            let step = if is_left { "captcha" } else { "yours" };
            filler.run.progress(0.3, step);
            found = Ok(Press::Hands);
        }
        let mut press = found?;
        let is_paused =
            matches!(press, Press::Click(_) | Press::Code(_)) && filler.pauses().await?;
        let mut held = match is_paused.then(|| mem::replace(&mut press, Press::Hands)) {
            Some(Press::Code(code)) => Some(code),
            _ => code.take(),
        };
        let is_clicked = matches!(press, Press::Click(_));
        let is_by_hand = matches!(press, Press::Hands);
        if is_by_hand {
            filler.lets_go();
        }
        if is_clicked || is_by_hand && !tries.before.wants_code {
            tries.pressed_at = filler.run.core.clock.now();
        }
        let form = Submit {
            run: filler.run.clone(),
            application_id: filler.application_id.clone(),
            run_id: filler.run_id.clone(),
            sheet: Arc::clone(&filler.sheet),
            before: tries.before.clone(),
            is_theirs: tries.is_theirs,
            wants: if is_puzzle {
                RunWants::Captcha
            } else if is_paused {
                RunWants::Look
            } else {
                RunWants::Submit
            },
            settling: Arc::clone(settling),
            folder: filler.folder.clone(),
            pictures: filler.pictures,
        };
        let clicked = settle(form, press).await?;
        if matches!(clicked, Clicked::Open(_) | Clicked::Code(_)) {
            tries.before = Shown::before(&filler.sheet).await?;
            let id = filler.run_id.clone();
            let run = filler.run.core.store.read(move |db| apply::get(db, &id));
            let is_theirs = run.await?.is_some_and(|run| run.submitted_at.is_some());
            held = held.filter(|_| is_theirs == tries.is_theirs);
            tries.is_theirs = is_theirs;
            if is_by_hand {
                tries.has_solved |= is_left;
                filler.adopt().await?;
            }
        }
        match clicked {
            Clicked::Ended(end) => return Ok(end),
            Clicked::Open(fields) => {
                if is_clicked {
                    tries.clicks += 1;
                    filler.did(StepKind::Refused).await?;
                }
                filler.put_right(fields, tries.clicks == MOST_CLICKS);
                code = held;
            }
            Clicked::Code(None) if held.is_some() => code = held,
            Clicked::Code(refused) => {
                filler.did(StepKind::CodeAsked).await?;
                select! {
                    biased;
                    taken = page.taken() => {
                        taken.map_err(BrowserError::from)?;
                        filler.run.progress(0.3, "filling");
                    }
                    got = code::got(filler, refused, tries.pressed_at) => code = Some(got?),
                }
            }
            Clicked::Not(BrowserError::Page(PageError::TakenOver)) => {}
            Clicked::Not(error) => {
                blocked += 1;
                if blocked == MOST_IDLE {
                    return Err(stuck(&error.to_string()));
                }
            }
        }
    }
}
