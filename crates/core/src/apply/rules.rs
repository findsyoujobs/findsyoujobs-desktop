//! The answers that need no model: which question a field is, and what the candidate's own data says
//! to it. A fact that is not there is never made up.

use std::path::PathBuf;

use findsyoujobs_docs::About;
use findsyoujobs_store::applicant;
use findsyoujobs_store::apply::Source;
use serde_json::json;

use super::form::{Control, Field, FieldKey, Offer};
use super::words::{Level, Said, Span, Want, When, month_name};
use crate::applicant::{Facts, Notice, RightToWork, day};
use crate::countries::{COUNTRIES, Country};
use crate::places::Located;

mod gate;
mod reader;
mod resume;
#[cfg(test)]
mod rules_test;

pub(super) use gate::{Gated, Offered, Replies};
pub(super) use reader::is_fact;
use reader::{COUNTRY, DOLLARS, NUMBERS, Names, Permit, Question, Read, TOWN, asked};
pub(super) use resume::{Passage, is_no, proven};
use resume::{firms, worked_for};

/// The words that a question holds 1 of each, the classes that all its words are in, what the app says
/// then, and the proof of that.
type Rule<'a> = (
    &'a [&'a [&'a str]],
    &'a [&'a str],
    bool,
    fn(Read, Fill) -> Gated,
);

/// Everything the app may say about the candidate and the job.
pub(super) struct Me {
    pub facts: Facts,
    pub about: About,
    /// Where the job is, or where the candidate lives when the posting names no place.
    pub place: Option<Located>,
    /// The country of each place that the posting names, or `None` for one that leaves a doubt.
    pub countries: Vec<Option<&'static Country>>,
    /// The place in the posting's own words.
    pub posted: String,
    /// The id of the application.
    pub application: String,
    /// The least pay a year the candidate looks for, with its currency.
    pub floor: Option<(u32, String)>,
    /// The candidate's own answers to earlier forms.
    pub learned: Replies,
    pub company: String,
    /// The title of the job.
    pub title: String,
    /// Every word of the resume.
    pub words: Said,
    /// The employers the candidate applied to before.
    pub applied_to: Vec<String>,
    /// The year, the month and the day where the candidate is.
    pub today: [u32; 3],
    pub resume: PathBuf,
    /// The form asks for the country code of the phone in a field of its own.
    pub has_code_apart: bool,
}

/// A part of the resume that a form asks for entry by entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Jobs,
    Degrees,
}

impl Part {
    pub fn named(heading: &Said) -> Option<Self> {
        if heading.has_any(&["education", "academic", "school", "degree"]) {
            return Some(Self::Degrees);
        }
        let is_job = !heading.has_any(&["equal employment", "equal opportunity"])
            && heading.has_any(&[
                "work experience",
                "employment",
                "work history",
                "employment history",
                "professional experience",
            ]);
        is_job.then_some(Self::Jobs)
    }

    /// The part that a field is about, and which entry of it, counted from 0.
    pub fn of(key: &FieldKey) -> Option<(Self, usize)> {
        let part = Self::named(&Said::new(&format!("{} {}", key.section, key.within)))?;
        let number = |text: &String| text.split_whitespace().next_back()?.parse::<usize>().ok();
        let number = number(&key.within).or_else(|| number(&key.section));
        Some((
            part,
            number.map_or(key.nth, |number| number.saturating_sub(1)),
        ))
    }
}

/// What goes in a field.
#[derive(Clone, Debug)]
pub(super) enum Fill {
    Text(String),
    Pick(Vec<Offered>),
    Tick(bool),
    File(PathBuf),
}

/// What a rule says of a field.
#[derive(Clone, Debug)]
pub(super) enum Decision {
    Fill(Gated),
    /// It is a list that shows no option before the app types this.
    Look(String),
    /// It stays as it is.
    Leave,
    /// No rule knows the answer, and a model may.
    AskModel,
    /// The candidate alone knows the answer.
    AskCandidate,
    /// The form wants a file that the app does not have.
    NeedsFile,
}

/// An answer in the form that a field takes.
enum Fitted {
    Fill(Fill),
    /// What to type in a list that shows no option before that.
    Look(String),
}

/// What a rule answers, before it fits the kind of field.
enum Answer {
    /// The text for a text field, and what to choose in a list.
    Say(String, Want),
    Number(u32),
    When(When),
    Day([u32; 3]),
}

const SECRETS: [&str; 34] = [
    "social security",
    "ssn",
    "passport",
    "pan",
    "aadhaar",
    "aadhar",
    "date of birth",
    "birth date",
    "dob",
    "national id",
    "national identity",
    "tax id",
    "licence number",
    "license number",
    "driving licence",
    "driver s license",
    "marital status",
    "nationality",
    "citizenship",
    "religion",
    "father s name",
    "mother s name",
    "convicted",
    "criminal",
    "felony",
    "misdemeanor",
    "non compete",
    "noncompete",
    "non solicitation",
    "restrictive covenant",
    "debarred",
    "security clearance",
    "reason for leaving",
    "terminated",
];
const SELF_ID: [&str; 17] = [
    "gender",
    "sex",
    "race",
    "ethnicity",
    "ethnic",
    "hispanic",
    "latino",
    "hispanic latino",
    "veteran",
    "disability",
    "disabilities",
    "sexual orientation",
    "transgender",
    "lgbtq",
    "pronouns",
    "protected veteran",
    "age range",
];
/// A question about health that says so in its options alone.
const HEALTH: &str = "have a disability";
const PAY: [&str; 8] = [
    "salary",
    "ctc",
    "compensation",
    "pay",
    "remuneration",
    "package",
    "salaries",
    "wage",
];
const AGREE: &[&str] = &[
    "agree",
    "acknowledge",
    "consent",
    "accept",
    "confirm",
    "yes",
];
const ADULT: [&str; 4] = ["years", "age", "older", "over 18"];
const PAST: [&str; 15] = [
    "previously",
    "ever",
    "currently",
    "current",
    "former",
    "formerly",
    "past",
    "before",
    "last",
    "previous",
    "earlier",
    "prior",
    "presently",
    "now",
    "been",
];
const NOW: [&str; 4] = ["currently", "current", "presently", "now"];
const BEFORE: [&str; 10] = [
    "previously",
    "previous",
    "ever",
    "former",
    "formerly",
    "past",
    "before",
    "last",
    "earlier",
    "prior",
];
const US: [&str; 5] = ["us", "here", "this company", "subsidiary", "affiliate"];
/// Words that make a question about 1 employer, so the reply is no reply to another one.
const OF_EMPLOYER: [&str; 7] = [
    "this company",
    "this role",
    "here",
    "us",
    "our",
    "referred",
    "referral",
];
const NEWS: [&str; 10] = [
    "told",
    "informed",
    "receive",
    "notified",
    "like to hear",
    "text messages",
    "sms",
    "newsletter",
    "job alerts",
    "talent pool",
];
const REACH: [&str; 5] = ["contact", "reach", "message", "call", "text"];
const WILLING: [&str; 14] = [
    "willing",
    "open",
    "comfortable",
    "happy",
    "prepared",
    "okay",
    "flexible",
    "commutable",
    "relocate",
    "would you consider",
    "would you take",
    "would you work",
    "would you travel",
    "would you commute",
];
/// What says when or how the candidate works, and not where.
const DAYS: [&str; 24] = [
    "office",
    "onsite",
    "hybrid",
    "weekend",
    "weekends",
    "monday",
    "mondays",
    "tuesday",
    "tuesdays",
    "wednesday",
    "wednesdays",
    "thursday",
    "thursdays",
    "friday",
    "fridays",
    "night",
    "nights",
    "shift",
    "shifts",
    "overtime",
    "schedule",
    "timezone",
    "essential",
    "week",
];
/// The first word of a question that takes a yes or a no.
const ASKS_YES: [&str; 11] = [
    "are", "can", "could", "did", "do", "has", "have", "is", "were", "will", "would",
];
const SOURCES: &[&str] = &[
    "company website",
    "careers website",
    "company career site",
    "career site",
    "careers site",
    "career page",
    "careers page",
    "company careers page",
    "corporate website",
    "website",
    "company site",
    "careers",
    "job board",
    "online",
    "internet",
    "other",
];
/// The app applies on the employer's own site, so that is where the candidate heard of the job.
const SOURCE: Want = Want::FirstOf(SOURCES);
const CAREERS_PAGE: &str = "Company careers page";

impl Me {
    /// What the candidate's data says to a field that offers `options`: their own reply, their right to
    /// work, then a rule that knows every word of the question. The candidate gets every other question,
    /// unless it is about their work, which a model reads out of the resume.
    pub fn decide(&self, key: &FieldKey, field: &Field, offer: &Offer) -> Decision {
        match self.decision(key, field, offer) {
            Decision::Look(_) if !offer.typed.is_empty() => missing(field),
            decision => decision,
        }
    }

    fn decision(&self, key: &FieldKey, field: &Field, offer: &Offer) -> Decision {
        if field.trap {
            return Decision::Leave;
        }
        if field.control == Control::File {
            return self.file(field, &Said::new(&field.label));
        }
        let question = self.read(field, offer);
        if let Some(reply) = self.learned.to(&self.question(field, offer)) {
            let text = reply.text().to_owned();
            let want = match question.right_said(&text, &self.names()) {
                Some(true) => Want::Yes,
                Some(false) => Want::No,
                None => Want::Exactly(text.clone()),
            };
            let fitted = fitted(field, &offer.options, Answer::Say(text, want));
            return given(field, fitted, |fill| Gated::reply(&reply, fill));
        }
        let head = self.head(key);
        let found = self.right(&question).or_else(|| match field.control {
            Control::Checkbox => self.tick(&question, head),
            _ => {
                let of_entry = head.and_then(|head| self.entry(head, &question));
                of_entry.or_else(|| self.known(&question, Part::of(key).is_some()))
            }
        });
        let is_past_place = || {
            let is_place = head.is_some() && question.label.is("location");
            is_place && question.read_around(&["entry"]).is_some()
        };
        let is_work = question.is_about_work(&self.words) || is_past_place();
        found.unwrap_or_else(|| match is_work {
            true if field.control != Control::Checkbox => Decision::AskModel,
            _ => missing(field),
        })
    }

    fn names(&self) -> Names<'_> {
        Names {
            company: &self.company,
            title: &self.title,
            place: self.place.as_ref(),
        }
    }

    fn read<'a>(&self, field: &'a Field, offer: &'a Offer) -> Question<'a> {
        Question::new(field, offer, &self.names())
    }

    fn file(&self, field: &Field, label: &Said) -> Decision {
        let around = format!("{} {} {}", field.section, field.within, field.about);
        let around = Said::new(&around);
        let names_no_file = label.key().is_empty()
            || label.has_any(&["upload", "attach", "drop file", "select files"]);
        let says = |words: &[&str]| label.has_any(words) || names_no_file && around.has_any(words);
        if says(&["cover letter", "covering letter", "motivation letter"]) {
            return match field.required {
                true => Decision::AskModel,
                false => Decision::Leave,
            };
        }
        if around.has("autofill") && !field.required {
            return Decision::Leave;
        }
        if says(&["resume", "cv", "curriculum vitae", "lebenslauf"]) {
            let resume = Fill::File(self.resume.clone());
            return Decision::Fill(Gated::own(resume, Source::Resume));
        }
        match field.required {
            true => Decision::NeedsFile,
            false => Decision::Leave,
        }
    }

    /// The head of the job or the degree that a field of a repeated section is about.
    pub fn head(&self, key: &FieldKey) -> Option<&String> {
        let (part, at) = Part::of(key)?;
        self.heads(part).get(at)
    }

    pub fn heads(&self, part: Part) -> &[String] {
        match part {
            Part::Jobs => &self.about.jobs,
            Part::Degrees => &self.about.degrees,
        }
    }

    /// A date or the level of a degree, read out of the resume's own line.
    fn entry(&self, head: &str, question: &Question) -> Option<Decision> {
        let Question { field, options, .. } = *question;
        let is_degree = question
            .label
            .is_any(&["degree", "degree type", "level of education"]);
        let read = match is_degree {
            true => question.read_around(&["entry", NUMBERS]),
            false => question.read(&["entry", NUMBERS]),
        }?;
        let span = Span::of(head);
        let place = Said::new(&format!("{} {}", field.within, field.label));
        let found = |answer: Option<Answer>| {
            let fitted = answer.and_then(|answer| fitted(field, options, answer));
            Some(given(field, fitted, |fill| Gated::resume(read, fill)))
        };
        if is_degree {
            let level = Level::of(head)?;
            return found(Some(Answer::Say(String::new(), Want::Level(level))))
                .filter(|_| !options.is_empty());
        }
        if place.has_any(&["start", "from", "started", "first year"]) {
            return found(span.start.and_then(|when| dated(field, &place, when)));
        }
        if place.has_any(&[
            "end",
            "to",
            "graduation",
            "ended",
            "last year",
            "graduated",
            "completion",
        ]) {
            return found(span.end.and_then(|when| dated(field, &place, when)));
        }
        None
    }

    /// A box that the candidate has to tick, or 1 that signs what they wrote.
    fn tick(&self, question: &Question, head: Option<&String>) -> Option<Decision> {
        let label = &question.label;
        if let Some(head) = head
            && label.has_any(&["currently", "current", "present"])
        {
            let goes_on = Fill::Tick(Span::of(head).is_open);
            let read = question.read(&["now"])?;
            return Some(Decision::Fill(Gated::resume(read, goes_on)));
        }
        let signs = label.has_any(&["certify", "attest", "declare", "true and complete"]);
        if !question.field.required && !signs {
            return None;
        }
        let on = Fill::Tick(true);
        let adult = || {
            let is_adult = label.has("18") && label.has_any(&ADULT);
            let read = is_adult.then(|| question.read(&["adult"]))??;
            Some(Gated::app(read, on.clone(), Source::Rule))
        };
        let agrees = || Some(Gated::will(consent(question)?, on.clone()));
        agrees().or_else(adult).map(Decision::Fill)
    }

    /// A yes or a no to a question that the app read whole.
    fn yes_or_no(&self, question: &Question) -> Option<Decision> {
        let label = &question.label;
        let is_asked = label
            .each()
            .next()
            .is_some_and(|word| ASKS_YES.contains(&word));
        if question.options.is_empty() && !is_asked {
            return None;
        }
        let name = Said::new(&self.company);
        let has_applied = self.applied_to.iter().any(|one| Said::new(one) == name);
        let since = |yes: bool| if yes { "glue" } else { "span" };
        let is_move = label.has("to atcountry") && !label.has_any(&["work", "working"]);
        let there = if is_move { COUNTRY } else { TOWN };
        let rules: [Rule; 8] = [
            (&[&["18"], &ADULT], &["adult"], true, by_app),
            (
                &[&["applied", "application"], &PAST],
                &["applied", since(has_applied), NUMBERS],
                has_applied,
                by_app,
            ),
            (
                &[&["referred", "referral", "referrer"]],
                &["referred"],
                false,
                by_app,
            ),
            (&[&NEWS], &["news"], false, Gated::will),
            (&[&["may we"], &REACH], &["contact"], true, Gated::will),
            (
                &[&WILLING],
                &["will", "when", NUMBERS, TOWN, there],
                true,
                Gated::will,
            ),
            (
                &[&["available"]],
                &["will", "when", NUMBERS],
                true,
                Gated::will,
            ),
            (
                &[&["able"], &DAYS],
                &["able", "when", NUMBERS],
                true,
                Gated::will,
            ),
        ];
        let fits = |(frames, classes, yes, proven): &Rule| {
            let is_it = frames.iter().all(|words| label.has_any(words));
            let read = is_it.then(|| question.read(classes))??;
            let fitted = yes_no(question, *yes)?;
            Some(given(question.field, Some(fitted), |fill| {
                proven(read, fill)
            }))
        };
        rules
            .iter()
            .find_map(fits)
            .or_else(|| self.worked(question))
    }

    /// Whether the candidate worked for this employer or for a firm that the question names. A model never
    /// answers that, because no date and no old name of a firm is sure to be in the resume.
    fn worked(&self, question: &Question) -> Option<Decision> {
        let label = &question.label;
        let is_past = label.has_any(&["worked", "work", "employed", "employee"])
            && (label.has("worked") || label.has_any(&PAST))
            && !label.has_any(&["can", "could", "will", "would"]);
        let own = Said::new(&self.company);
        let mut firms = is_past.then(|| firms(asked(question.field), &own))??;
        if label.has_any(&US) {
            firms.push(self.company.clone());
        }
        let is_now = label.has_any(&NOW) && !label.has_any(&BEFORE);
        let found = worked_for(&firms, &own, is_now, &self.about.jobs, &self.words);
        let settled = found.and_then(|(yes, passage)| {
            let more: &[&str] = if yes { &[] } else { &["span", "not"] };
            let names = Said::new(&firms.join(" "));
            let read = question.read_with(&[&["worked", NUMBERS], more].concat(), &names)?;
            Some(given(question.field, yes_no(question, yes), |fill| {
                Gated::worked(read, passage, fill)
            }))
        });
        let is_asked = !firms.is_empty();
        settled.or_else(|| is_asked.then(|| missing(question.field)))
    }

    /// What the candidate said of their right to work, for a question that the app read whole.
    fn right(&self, question: &Question) -> Option<Decision> {
        let permit = question.permit()?;
        let country = self.country_of(&permit).map(|country| country.code);
        let mut rights = self.facts.work_rights.iter();
        let right = rights.find(|right| country == Some(&right.country));
        let yes = right.and_then(|right| permit.answer(right.right?));
        let fitted = yes.and_then(|yes| yes_no(question, yes));
        Some(given(question.field, fitted, |fill| {
            Gated::right(permit, fill)
        }))
    }

    /// The country of the job, when the posting leaves no doubt.
    fn job_country(&self) -> Option<&'static Country> {
        let mut countries = self.countries.iter();
        let first = (*countries.next()?)?;
        let is_first = |country: &Country| country.code == first.code;
        countries
            .all(|country| country.is_some_and(is_first))
            .then_some(first)
    }

    /// The country whose right to work a question asks for. A name in the posting's place or in the
    /// employer's name may be a town or the employer, unless the posting surely names that country.
    fn country_of(&self, permit: &Permit) -> Option<&'static Country> {
        let Some(named) = permit.named else {
            return self.job_country();
        };
        let mut sure = self.countries.iter().flatten();
        let is_sure = sure.any(|country| country.code == named.code);
        let near = Said::new(&format!("{} {}", self.posted, self.company));
        let is_state = named.code == "GE";
        let is_other = is_state || near.has(Said::new(named.name).key());
        (is_sure || !is_other).then_some(named)
    }

    /// "Can you work from our Pune office?" says that the candidate may work there too.
    fn right_there(&self, question: &Question) -> Option<Decision> {
        let label = &question.label;
        let job = self.job_country()?;
        let is_there = label.has(TOWN) && label.has_any(&["able", "available"]);
        let read = question.read(&["will", "when", "able", NUMBERS, TOWN]);
        let read = read.filter(|_| is_there && !question.options.is_empty())?;
        let mut rights = self.facts.work_rights.iter();
        let is_free = rights.any(|right| {
            right.country == job.code && right.right == Some(RightToWork::Unrestricted)
        });
        let fitted = is_free.then(|| yes_no(question, true)).flatten();
        Some(given(question.field, fitted, |fill| {
            Gated::will(read, fill)
        }))
    }

    /// The rules for a question that is about no entry of the resume, or `is_entry`.
    fn known(&self, question: &Question, is_entry: bool) -> Option<Decision> {
        let Question { field, options, .. } = *question;
        let facts = &self.facts;
        let label = Said::new(asked(field)).saying(&Said::new(&self.company), "this company");
        let label = &label;
        let own = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        let give = |answer: Answer, source: Source| {
            let fitted = fitted(field, options, answer);
            Some(given(field, fitted, |fill| Gated::own(fill, source)))
        };
        let fact = |text: Option<String>| match text {
            Some(text) => give(
                Answer::Say(text.clone(), Want::Named(text)),
                Source::Applicant,
            ),
            None => Some(missing(field)),
        };

        if label.has_any(&SECRETS) {
            return Some(missing(field));
        }
        let found = self.yes_or_no(question);
        if let Some(found) = found.or_else(|| self.right_there(question)) {
            return Some(found);
        }
        if (1..=2).contains(&options.len())
            && let Some(read) = consent(question)
        {
            let agree = Answer::Say(String::new(), Want::FirstOf(AGREE));
            let options = options
                .iter()
                .filter(|option| !Said::new(option).has("not"));
            let options: Vec<String> = options.cloned().collect();
            let agree = fitted(field, &options, agree);
            return Some(given(field, agree, |fill| Gated::will(read, fill)));
        }
        if label.has_any(&PAY) {
            return Some(self.pay(question, label).unwrap_or(missing(field)));
        }
        if label.has_any(&["preferred", "prefer", "best"])
            && let Some(read) = question.read(&["contact"])
            && let Some(email) = Offered::by(&Want::FirstOf(&["email"]), options)
        {
            return Some(Decision::Fill(Gated::will(read, Fill::Pick(vec![email]))));
        }
        let start = || question.read(&["start"]).filter(|_| !is_entry);
        if label.has("notice")
            && let Some(read) = start()
        {
            return Some(match self.days_left() {
                None => missing(field),
                Some(days) => self.notice(read, field, options, days),
            });
        }
        let says_when = label.has_any(&[
            "start date",
            "available to start",
            "start work",
            "can you start",
            "could you start",
            "available from",
            "date available",
            "date of availability",
            "earliest start",
            "earliest date",
            "how soon",
        ]);
        if says_when && let Some(read) = start() {
            return Some(match self.days_left() {
                None => missing(field),
                Some(days) => {
                    let start = later(self.today, days);
                    match fitted(field, options, Answer::Day(start)) {
                        None => self.notice(read, field, options, days),
                        start => given(field, start, |fill| {
                            Gated::app(read, fill, Source::Applicant)
                        }),
                    }
                }
            });
        }
        let is_about_health = options.iter().any(|option| Said::new(option).has(HEALTH));
        if (label.has_any(&SELF_ID) || is_about_health) && !label.has("accommodation") {
            return Some(match Offered::by(&Want::Decline, options) {
                Some(option) => Decision::Fill(Gated::own(Fill::Pick(vec![option]), Source::Rule)),
                None if field.required => Decision::AskCandidate,
                None => Decision::Leave,
            });
        }
        if label.has_any(&[
            "how did you hear",
            "how did you find",
            "how did you learn",
            "where did you hear",
            "where did you find",
            "how you heard",
            "hear about us",
            "heard about",
        ]) || label.is_any(&["source", "job source"])
        {
            let say = Answer::Say(CAREERS_PAGE.to_owned(), SOURCE);
            return give(say, Source::Rule);
        }
        if label.has_any(&["ai", "chatgpt", "artificial intelligence", "llm"])
            && label.has_any(&[
                "application",
                "answers",
                "this form",
                "cover letter",
                "responses",
            ])
            && label.has_any(&["use", "used", "using", "written", "generated"])
        {
            return Some(missing(field));
        }
        if label.has_any(&[
            "relative",
            "relatives",
            "family member",
            "family members",
            "conflict of interest",
            "conflicts of interest",
        ]) {
            return Some(missing(field));
        }
        if label.is_any(&[
            "date",
            "today s date",
            "date signed",
            "signature date",
            "date of signature",
        ]) {
            let read = question.read_around(&["today"]).filter(|_| !is_entry)?;
            let today = fitted(field, options, Answer::Day(self.today));
            return Some(given(field, today, |fill| {
                Gated::app(read, fill, Source::Rule)
            }));
        }
        if options
            .iter()
            .filter(|option| has_phone_code(option))
            .count()
            * 2
            > options.len()
            || is_phone_code(field)
        {
            return Some(match self.phone_code(options) {
                Some(option) => {
                    let fill = Fill::Pick(vec![option]);
                    Decision::Fill(Gated::own(fill, Source::Applicant))
                }
                None => match self.phone_country() {
                    Some(country) if options.is_empty() => Decision::Look(country.name.to_owned()),
                    _ => missing(field),
                },
            });
        }
        if label.count() > 7 {
            return None;
        }
        let full = own(&format!("{} {}", facts.first_name, facts.last_name));
        let full = full
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        if label.is_any(&[
            "first name",
            "given name",
            "given name s",
            "forename",
            "legal first name",
            "first",
        ]) {
            return fact(own(&facts.first_name));
        }
        if label.is_any(&[
            "last name",
            "surname",
            "family name",
            "legal last name",
            "last",
        ]) {
            return fact(own(&facts.last_name));
        }
        if label.has_any(&[
            "middle name",
            "middle initial",
            "suffix",
            "prefix",
            "salutation",
        ]) {
            return (!field.required).then_some(Decision::Leave);
        }
        if label.has_any(&["preferred name", "preferred first name", "nickname"]) {
            return fact(own(&facts.preferred_name).or(own(&facts.first_name)));
        }
        if label.is_any(&[
            "name",
            "full name",
            "legal name",
            "full legal name",
            "your name",
            "your full name",
            "candidate name",
            "applicant name",
            "first and last name",
            "signature",
            "your signature",
            "electronic signature",
            "e signature",
            "type your name",
            "signature full name",
        ]) {
            return fact(full);
        }
        if label.has_any(&["email", "e mail", "email address"]) {
            return fact(own(&facts.email));
        }
        if label.has_any(&[
            "phone",
            "mobile",
            "telephone",
            "contact number",
            "cell",
            "phone number",
        ]) {
            if label.has_any(&["type", "device", "extension"]) {
                return match label.has("extension") {
                    true => Some(Decision::Leave),
                    false => give(
                        Answer::Say(
                            "Mobile".to_owned(),
                            Want::FirstOf(&["mobile", "cell", "cellular"]),
                        ),
                        Source::Rule,
                    ),
                };
            }
            let national = self.national_phone().filter(|_| self.has_code_apart);
            return fact(national.or(own(&facts.phone)));
        }
        if label.has("linkedin") || label.is_any(&["link", "links"]) {
            return fact(own(&facts.linkedin));
        }
        if label.has_any(&["github", "gitlab"]) {
            return fact(own(&facts.github));
        }
        if label.has_any(&[
            "website",
            "portfolio",
            "personal site",
            "personal website",
            "blog",
        ]) {
            return fact(own(&facts.website));
        }
        if label.has_any(&[
            "twitter",
            "facebook",
            "instagram",
            "x profile",
            "address line 2",
            "apartment",
            "suite",
        ]) {
            return Some(missing(field));
        }
        self.location(question, label, &fact).filter(|_| !is_entry)
    }

    fn location(
        &self,
        question: &Question,
        label: &Said,
        fact: &impl Fn(Option<String>) -> Option<Decision>,
    ) -> Option<Decision> {
        let Question { field, options, .. } = *question;
        let place = self.place.as_ref();
        let give = |text: Option<&String>, want: Option<Want>| {
            let read = question.read_around(&["place"])?;
            let answer = text
                .zip(want)
                .map(|(text, want)| Answer::Say(text.clone(), want));
            let fitted = answer.and_then(|answer| fitted(field, options, answer));
            Some(given(field, fitted, |fill| {
                Gated::app(read, fill, Source::Posting)
            }))
        };
        if label.is_any(&[
            "address",
            "street",
            "street address",
            "address line 1",
            "home address",
            "mailing address",
            "current address",
        ]) {
            return fact(Some(self.facts.street.clone()).filter(|street| !street.is_empty()));
        }
        if label.has_any(&[
            "postal code",
            "zip",
            "zip code",
            "postcode",
            "pin code",
            "pincode",
        ]) {
            return fact(Some(self.facts.postal_code.clone()).filter(|code| !code.is_empty()));
        }
        let country = place.map(|place| place.country);
        if label.is_any(&[
            "country",
            "country region",
            "country of residence",
            "current country",
            "which country do you live in",
            "country territory",
        ]) {
            let name = country.map(|country| country.name.to_owned());
            return give(name.as_ref(), country.map(Want::Country));
        }
        let region = place.and_then(|place| place.region.as_ref());
        if label.is_any(&[
            "state",
            "province",
            "region",
            "state province",
            "state region",
            "county",
            "state or province",
            "state province region",
        ]) {
            return give(region, region.cloned().map(Want::Named));
        }
        let is_place = label.is_any(&[
            "city",
            "town",
            "current city",
            "city of residence",
            "location",
            "location city",
            "current location",
            "your location",
            "city state",
            "city and country",
            "city country",
            "city state country",
            "city and state",
            "what is your location",
            "what is your current location",
            "where are you located",
            "where are you based",
            "where are you currently located",
            "where are you currently based",
            "where do you live",
            "where do you currently live",
        ]);
        if !is_place {
            return None;
        }
        let place = place?;
        let around: Vec<String> = [region.cloned(), Some(place.country.name.to_owned())]
            .into_iter()
            .flatten()
            .collect();
        let city = place.city.as_ref().or(region);
        let Some(city) = city else {
            let name = place.country.name.to_owned();
            return give(Some(&name), Some(Want::Country(place.country)));
        };
        let is_city =
            label.has_any(&["city", "town"]) && label.count() <= 3 && !label.has("location");
        let text = match is_city
            || matches!(
                field.control,
                Control::Combobox | Control::Prompt | Control::Typeahead
            ) {
            true => city.clone(),
            false => format!("{city}, {}", place.country.name),
        };
        give(Some(&text), Some(Want::Place(city.clone(), around)))
    }

    /// A question as the app keeps it. The reply counts in the country that the question asks about, or
    /// else in the country of the job, and in this application alone when that is in doubt. Options that
    /// came up for a typed text are no part of the question.
    pub fn question(&self, field: &Field, offer: &Offer) -> applicant::Question {
        let none = Offer::default();
        let is_shown = offer.typed.is_empty();
        let question = self.read(field, if is_shown { offer } else { &none });
        let (mut words, mut label) = question.wording();
        let permit = question.permit();
        if permit.is_none() && self.names().read(&label).0.has_any(&OF_EMPLOYER) {
            words = format!("{words} at {}", Said::new(&self.company).key());
        }
        let country = match permit {
            Some(permit) => self.country_of(&permit),
            None => self.job_country(),
        };
        let (scope, name) = match country {
            Some(country) => (country.code.to_lowercase(), country.name),
            None => (self.application.clone(), &*self.company),
        };
        if !question.lands.iter().any(|land| land.name == name) {
            label = format!("{label} ({name})");
        }
        let mut kept = applicant::Question {
            key: format!("{words} in {scope}"),
            label,
            country: country.map(|country| country.code.to_owned()),
            is_legal: question.is_legal(),
            options: json!([]),
            answer: None,
            application_ids: vec![self.application.clone()],
        };
        if field.control == Control::Checkbox {
            kept.options = json!(["Yes", "No"]);
        } else if is_shown || self.learned.to(&kept).is_some() {
            kept.options = json!(offer.options);
        }
        kept
    }

    fn days_left(&self) -> Option<u32> {
        match self.facts.notice.as_ref()? {
            Notice::Available => Some(0),
            Notice::Working { days } => days.map(u32::from),
            Notice::Serving { last_day } => {
                let left = number(day(last_day.as_ref()?)?) - number(self.today);
                Some(u32::try_from(left).unwrap_or(0))
            }
        }
    }

    fn notice(&self, read: Read, field: &Field, options: &[String], days: u32) -> Decision {
        let label = Said::new(&field.label);
        let text = match days {
            _ if field.kind == "number" || label.has_any(&["in days", "days"]) => days.to_string(),
            0 => "Available immediately".to_owned(),
            days => format!("{days} days"),
        };
        let at_once = Want::FirstOf(&["immediate", "immediately", "available now", "none"]);
        let want = match days {
            0 if at_once.among(options).is_some() => at_once,
            days => Want::Days(f64::from(days)),
        };
        let notice = fitted(field, options, Answer::Say(text, want));
        given(field, notice, |fill| {
            Gated::app(read, fill, Source::Applicant)
        })
    }

    fn pay(&self, question: &Question, label: &Said) -> Option<Decision> {
        let Question { field, options, .. } = *question;
        let is_current = label.has_any(&["current", "present", "last drawn", "existing"]);
        let is_wanted = label.has_any(&[
            "expected",
            "expectation",
            "expectations",
            "desired",
            "target",
            "requirement",
            "requirements",
            "expect",
            "looking for",
            "minimum",
            "require",
            "range",
        ]);
        let (pay, source, kind) = if is_current && !is_wanted {
            let pay = self.facts.current_pay.as_ref();
            (
                pay.map(|pay| (pay.amount, pay.currency.clone())),
                Source::Applicant,
                "earned",
            )
        } else if is_wanted {
            (self.floor.clone(), Source::Search, "wanted")
        } else {
            return None;
        };
        let (amount, currency) = pay?;
        let code = currency.to_lowercase();
        let other_name = match &*currency {
            "INR" => "lakhs",
            dollar if DOLLARS.contains(&dollar) => "dollars",
            _ => "pay",
        };
        question.read(&["pay", kind, &code, other_name])?;
        if !question.pays_in(&currency, self.job_country()) {
            return None;
        }
        let in_lakhs =
            label.has_any(&["lpa", "lakh", "lakhs", "lacs"]) || field.format.contains("LPA");
        let count = match in_lakhs {
            true => tenths(amount / 10_000),
            false => amount.to_string(),
        };
        let is_bare = field.kind == "number" || label.has("numbers only") || in_lakhs;
        let text = match is_bare {
            true => count,
            false => format!("{currency} {}", grouped(amount)),
        };
        let shown = f64::from(amount) / if in_lakhs { 100_000.0 } else { 1.0 };
        let pay = fitted(field, options, Answer::Say(text, Want::Number(shown)));
        Some(given(field, pay, |fill| Gated::own(fill, source)))
    }

    fn phone_country(&self) -> Option<&'static Country> {
        let code = &self.facts.country;
        let home = COUNTRIES
            .iter()
            .find(|country| country.code == code.as_str());
        home.or_else(|| self.place.as_ref().map(|place| place.country))
    }

    /// The code at the start of the phone number, such as `+91`, when a space ends it.
    fn dial_code(&self) -> Option<String> {
        let code = self.facts.phone.split([' ', '-', '(']).next()?;
        let is_code = code.starts_with('+') && (2..=5).contains(&code.len());
        is_code.then(|| code.to_owned())
    }

    fn phone_code(&self, options: &[String]) -> Option<Offered> {
        let phone: String = self
            .facts
            .phone
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let digits = phone.strip_prefix('+')?;
        let code = (1..=4)
            .rev()
            .filter_map(|length| digits.get(..length))
            .find(|code| {
                let ends = |option: &&String| {
                    let shown = option.rsplit('+').next().unwrap_or_default();
                    let shown: String = shown.chars().filter(char::is_ascii_digit).collect();
                    option.contains('+') && shown == **code
                };
                options.iter().any(|option| ends(&option))
            })?;
        let want = Want::PhoneCode(format!("+{code}"), self.phone_country());
        Offered::by(&want, options)
    }

    /// The phone number for a form that refuses the country code.
    pub fn phone_apart(&self) -> Option<Gated> {
        let phone = Fill::Text(self.national_phone()?);
        Some(Gated::own(phone, Source::Applicant))
    }

    /// The phone number for a form that asks the country code in a field of its own.
    fn national_phone(&self) -> Option<String> {
        let code = self.dial_code()?;
        let rest = self.facts.phone.strip_prefix(&code)?;
        Some(rest.trim_start_matches([' ', '-']).to_owned())
    }

    /// What a model reads of the candidate: no pay and no right to work, because it answers no question
    /// about them.
    pub fn sheet(&self) -> String {
        let facts = &self.facts;
        let mut sheet = vec![format!("Name: {} {}", facts.first_name, facts.last_name)];
        if let Some(days) = self.days_left() {
            sheet.push(format!("Notice: {days} days"));
        }
        if let Some(place) = &self.place {
            let city = place.city.as_deref().unwrap_or_default();
            sheet.push(format!("Location: {city}, {}", place.country.name));
        }
        sheet.join("\n")
    }
}

fn by_app(read: Read, fill: Fill) -> Gated {
    Gated::app(read, fill, Source::Rule)
}

fn yes_no(question: &Question, yes: bool) -> Option<Fitted> {
    let say = match yes {
        true => Answer::Say("Yes".to_owned(), Want::Yes),
        false => Answer::Say("No".to_owned(), Want::No),
    };
    fitted(question.field, question.options, say)
}

/// The proof that a text asks the candidate to agree, or to sign that their answers are true, and says
/// nothing else of them.
fn consent(question: &Question) -> Option<Read> {
    let label = &question.label;
    let signs = label.has_any(&["confirm", "certify", "declare", "attest"]);
    let is_true = label.has_any(&["true", "accurate", "complete", "correct"]);
    let agrees = label.has_any(&[
        "agree",
        "consent",
        "accept",
        "acknowledge",
        "acknowledged",
        "understand",
        "authorize",
        "authorise",
        "read",
    ]);
    if label.has_any(&["commute", "willing"]) && (signs || agrees) {
        return question.read(&["consent", "will", NUMBERS, TOWN]);
    }
    let there = match signs || question.says_of_self() {
        true => "glue",
        false => COUNTRY,
    };
    (agrees || signs && is_true).then(|| question.read(&["consent", there]))?
}

fn missing(field: &Field) -> Decision {
    match field.required {
        true => Decision::AskCandidate,
        false => Decision::Leave,
    }
}

/// Whether a field asks for the country code of a phone number alone.
pub(super) fn is_phone_code(field: &Field) -> bool {
    Said::new(&field.label).is_any(&[
        "country phone code",
        "phone country code",
        "country code",
        "phone code",
    ])
}

fn has_phone_code(option: &str) -> bool {
    let code = option
        .rsplit_once('+')
        .map(|(_, code)| code.trim_end_matches(')'));
    code.is_some_and(|code| {
        !code.is_empty() && code.chars().all(|c| c.is_ascii_digit() || " -".contains(c))
    })
}

/// An answer with its proof, or what the app does when the field takes none of it.
fn given(field: &Field, fitted: Option<Fitted>, proven: impl FnOnce(Fill) -> Gated) -> Decision {
    match fitted {
        Some(Fitted::Fill(fill)) => Decision::Fill(proven(fill)),
        Some(Fitted::Look(text)) => Decision::Look(text),
        None => missing(field),
    }
}

/// Puts an answer in the form that a field takes, or `None` when it takes none of it.
fn fitted(field: &Field, options: &[String], answer: Answer) -> Option<Fitted> {
    let (text, want) = match answer {
        Answer::Say(text, want) => (text, want),
        Answer::Number(number) => (number.to_string(), Want::Number(f64::from(number))),
        Answer::When(when) => return month_and_year(field, options, when),
        Answer::Day(day) => (dated_text(field, day)?, Want::Named(String::new())),
    };
    if !options.is_empty() {
        let option = Offered::by(&want, options)?;
        return Some(Fitted::Fill(Fill::Pick(vec![option])));
    }
    let fill = match field.control {
        control if control.opens() && !text.is_empty() => return Some(Fitted::Look(text)),
        Control::Text | Control::LongText if !text.is_empty() => {
            let fits = field
                .limit
                .is_none_or(|limit| text.chars().count() <= limit);
            let is_number = text.parse::<f64>().is_ok();
            (fits && (field.kind != "number" || is_number)).then_some(Fill::Text(text))
        }
        Control::Checkbox if Offered::by(&want, &["Yes".to_owned()]).is_some() => {
            Some(Fill::Tick(true))
        }
        Control::Checkbox if Offered::by(&want, &["No".to_owned()]).is_some() => {
            Some(Fill::Tick(false))
        }
        _ => None,
    };
    fill.map(Fitted::Fill)
}

/// The part of a resume's date that a field asks: the month, the year or both.
fn dated(field: &Field, place: &Said, when: When) -> Option<Answer> {
    let name = month_name(when.month.unwrap_or(1));
    if place.has("year") {
        return Some(Answer::Number(when.year));
    }
    if place.has("month") {
        let month = when.month?;
        let want = match field.kind == "number" || field.control == Control::Text {
            true => return Some(Answer::Number(month)),
            false => Want::Named(name.clone()),
        };
        return Some(Answer::Say(name, want));
    }
    Some(Answer::When(when))
}

fn month_and_year(field: &Field, options: &[String], when: When) -> Option<Fitted> {
    if !options.is_empty() {
        let year = Offered::by(&Want::Number(f64::from(when.year)), options)?;
        return Some(Fitted::Fill(Fill::Pick(vec![year])));
    }
    let format = field.format.to_uppercase();
    let (year, month) = (when.year, when.month);
    let text = match (field.kind.as_str(), format.as_str()) {
        ("month", _) => format!("{year}-{:02}", month?),
        ("date", _) => format!("{year}-{:02}-01", month?),
        ("number", _) | (_, "YYYY") => year.to_string(),
        (_, "MM/DD/YYYY") => format!("{:02}/01/{year}", month?),
        (_, "DD/MM/YYYY") => format!("01/{:02}/{year}", month?),
        (_, "MM/YYYY") => format!("{:02}/{year}", month?),
        _ => match month {
            Some(month) => format!("{} {year}", month_name(month)),
            None => year.to_string(),
        },
    };
    Some(Fitted::Fill(Fill::Text(text)))
}

fn dated_text(field: &Field, [year, month, day]: [u32; 3]) -> Option<String> {
    if !matches!(
        field.control,
        Control::Text | Control::LongText | Control::Typeahead
    ) {
        return None;
    }
    match Said::new(&field.label).key() {
        "month" => return Some(format!("{month:02}")),
        "day" => return Some(format!("{day:02}")),
        "year" => return Some(year.to_string()),
        _ => {}
    }
    let format = field.format.to_uppercase();
    let in_us = ["MM/DD/YYYY", "PICK DATE...", "SELECT DATE"].contains(&format.as_str());
    Some(match field.kind.as_str() {
        "date" => format!("{year}-{month:02}-{day:02}"),
        "month" => format!("{year}-{month:02}"),
        "number" => return None,
        _ if in_us => format!("{month:02}/{day:02}/{year}"),
        _ if format == "DD/MM/YYYY" => format!("{day:02}/{month:02}/{year}"),
        _ if format == "YYYY-MM-DD" => format!("{year}-{month:02}-{day:02}"),
        _ => format!("{day} {} {year}", month_name(month)),
    })
}

/// Tenths of a number, with no digit that says nothing: 185 is "18.5", and 180 is "18".
fn tenths(count: u32) -> String {
    match count % 10 {
        0 => (count / 10).to_string(),
        rest => format!("{}.{rest}", count / 10),
    }
}

fn grouped(amount: u32) -> String {
    let digits = amount.to_string();
    let mut grouped = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// The number of a day, counted from 1970-01-01 in the Gregorian calendar.
fn number([year, month, day]: [u32; 3]) -> i64 {
    let (year, month, day) = (i64::from(year), i64::from(month), i64::from(day));
    let year = if month <= 2 { year - 1 } else { year };
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    year * 365 + year / 4 - year / 100 + year / 400 + of_year - 719_468
}

fn later(from: [u32; 3], days: u32) -> [u32; 3] {
    let [mut year, mut month, mut day] = from;
    for _ in 0..days {
        let next = number([year, month, day]) + 1;
        let (after_year, after_month) = if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        };
        if number([after_year, after_month, 1]) == next {
            (year, month, day) = (after_year, after_month, 1);
        } else {
            day += 1;
        }
    }
    [year, month, day]
}
