//! The answers that need no model: which question a field is, and what the candidate's own data says
//! to it. A fact that is not there is never made up.

use std::collections::HashMap;
use std::path::PathBuf;

use findsyoujobs_docs::About;
use findsyoujobs_sources::posting::JobType;
use findsyoujobs_store::apply::Source;

use super::form::{Choice, Control, Field, FieldKey};
use super::words::{Level, Said, Span, Want, When, month_name};
use crate::applicant::{Facts, Notice, RightToWork, day};
use crate::countries::{COUNTRIES, Country};
use crate::places::Located;

/// Everything the app may say about the candidate and the job.
pub(super) struct Me {
    pub facts: Facts,
    pub about: About,
    /// Where the job is, or where the candidate lives when the posting names no place.
    pub place: Option<Located>,
    /// The least pay a year the candidate looks for, with its currency.
    pub floor: Option<(u32, String)>,
    /// The kinds of work the candidate looks for, or none while their search takes every kind.
    pub job_types: Vec<JobType>,
    /// The candidate's own answers to earlier forms, by the question's words.
    pub learned: HashMap<String, String>,
    pub company: String,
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
    /// The options to choose, in the form's own words.
    Pick(Vec<String>),
    /// What to type in a list that has no options before that, and which one to take.
    Search(String, Want),
    Tick(bool),
    File(PathBuf),
}

/// What a rule says of a field.
#[derive(Clone, Debug)]
pub(super) enum Decision {
    Fill(Fill, Source),
    /// It stays as it is.
    Leave,
    /// No rule knows the answer, and a model may.
    AskModel,
    /// The candidate alone knows the answer.
    AskCandidate,
    /// The form wants a file that the app does not have.
    NeedsFile,
    /// The form wants a signature, and the app does not know the candidate's name.
    NeedsName,
}

/// What a rule answers, before it fits the kind of field.
enum Answer {
    /// The text for a text field, and what to choose in a list.
    Say(String, Want),
    Number(u32),
    When(When),
    Day([u32; 3]),
}

const SECRETS: [&str; 38] = [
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
    "marital status",
    "nationality",
    "citizenship",
    "religion",
    "father s name",
    "mother s name",
    "convicted",
    "conviction",
    "convictions",
    "arrested",
    "been investigated",
    "excluded from",
    "criminal",
    "felony",
    "misdemeanor",
    "non compete",
    "noncompete",
    "non solicitation",
    "restrictive covenant",
    "debarred",
    "clearance",
    "medical certificate",
    "reason for leaving",
    "terminated",
];
/// What an employer has checked of a candidate.
const CHECKS: [&str; 11] = [
    "background check",
    "background checks",
    "background screening",
    "background verification",
    "background investigation",
    "drug test",
    "drug tests",
    "drug screen",
    "drug screening",
    "police check",
    "credit check",
];
const LICENCES: [&str; 6] = [
    "license", "licence", "licenses", "licences", "licensed", "licenced",
];
const DRIVES: [&str; 6] = ["to drive", "driver", "drivers", "driving", "car", "vehicle"];
/// Questions on the right to drive that name no licence.
const MAY_DRIVE: [&str; 10] = [
    "driving record",
    "driving permit",
    "driver s permit",
    "legally drive",
    "allowed to drive",
    "drive a car",
    "drive a vehicle",
    "drive a company vehicle",
    "drive a van",
    "cdl",
];
/// Words that ask the candidate to accept a check, and not whether they would pass it.
const ACCEPT: [&str; 6] = [
    "agree",
    "consent",
    "acknowledge",
    "understand",
    "authorize",
    "authorise",
];
/// Words of a question about work the candidate had, which their resume answers.
const PAST: [&str; 5] = ["previous", "previously", "past", "ever", "experience"];
/// Words of a question about work the candidate looks for, which their search answers.
const WANTED: [&str; 17] = [
    "looking",
    "look for",
    "interested",
    "interest",
    "desired",
    "desire",
    "seeking",
    "seek",
    "prefer",
    "preferred",
    "preference",
    "want",
    "wanted",
    "wish",
    "open to",
    "available for",
    "applying for",
];
/// Words that ask whether the candidate needs a visa from the employer.
const SPONSOR: [&str; 10] = [
    "sponsorship",
    "sponsor",
    "sponsored",
    "visa support",
    "need a visa",
    "need visa",
    "need a work visa",
    "require a visa",
    "require visa",
    "require a work visa",
];
/// Words that ask whether the candidate may work in a country now.
const RIGHT: [&str; 20] = [
    "authorized to work",
    "authorised to work",
    "legally authorized",
    "legally authorised",
    "right to work",
    "eligible to work",
    "entitled to work",
    "permitted to work",
    "legally able to work",
    "legally work",
    "allowed to work",
    "work authorization",
    "work authorisation",
    "authorization to work",
    "authorisation to work",
    "eligibility to work",
    "work permit",
    "able to work in the us",
    "able to work in the usa",
    "able to work in the uk",
];
/// Words about a status that Applicant details do not hold.
const STATUS: [&str; 8] = [
    "visa",
    "immigration",
    "residence permit",
    "residency permit",
    "green card",
    "permanent resident",
    "citizen",
    "citizens",
];
const SELF_ID: [&str; 19] = [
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
    "vaccinated",
    "vaccination",
];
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
const CONSENT: [&str; 14] = [
    "agree",
    "consent",
    "acknowledge",
    "certify",
    "confirm",
    "accept",
    "terms",
    "privacy",
    "i have read",
    "attest",
    "declare",
    "understand",
    "authorize",
    "true and complete",
];
const MARKETING: [&str; 11] = [
    "marketing",
    "newsletter",
    "talent pool",
    "talent community",
    "job alerts",
    "future opportunities",
    "future openings",
    "sms",
    "text messages",
    "promotional",
    "keep me informed",
];
const AGREE: &[&str] = &[
    "agree",
    "acknowledge",
    "consent",
    "accept",
    "confirm",
    "yes",
];
/// Words of a question about what the candidate can do, which only their resume answers.
const SKILL: &[&str] = &[
    "experience",
    "years",
    "proficient",
    "proficiency",
    "familiar",
    "knowledge",
    "skilled",
    "fluent",
    "worked with",
    "hands on",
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
const DATE_SIGNED: [&str; 5] = [
    "date",
    "today s date",
    "date signed",
    "signature date",
    "date of signature",
];
const SIGNATURE: [&str; 7] = [
    "signature",
    "your signature",
    "electronic signature",
    "e signature",
    "type your name",
    "signature full name",
    "name signature field",
];
/// Words that ask a candidate to sign by their own name.
const TYPE_NAME: [&str; 4] = [
    "enter your full name",
    "enter your full legal",
    "typing your full name",
    "typing your full legal",
];
/// The app applies on the employer's own site, so that is where the candidate heard of the job.
pub(super) const SOURCE: Want = Want::FirstOf(SOURCES);
const CAREERS_PAGE: &str = "Company careers page";

/// What a line to sign, or the date beside one, asks for.
#[derive(Clone, Copy)]
enum ToSign {
    Name { is_dated: bool },
    Date,
}

impl ToSign {
    /// The words of the label ask for it, or the help text under a label that states something does.
    fn of(field: &Field, label: &Said) -> Option<Self> {
        if is_private(label) {
            return None;
        }
        if label.is_any(&DATE_SIGNED) {
            return Some(Self::Date);
        }
        let help = Said::new(&field.about);
        let line = match label.is_any(&SIGNATURE) || label.has_any(&TYPE_NAME) {
            true => label,
            false if label.has_any(&CONSENT) && help.has_any(&TYPE_NAME) => &help,
            false => return None,
        };
        Some(Self::Name {
            is_dated: line.has("today s date"),
        })
    }
}

impl Me {
    /// What the candidate's data says to a field that offers `options`. The first rule that knows the
    /// question decides.
    pub fn decide(&self, key: &FieldKey, field: &Field, options: &[String]) -> Decision {
        if field.trap {
            return Decision::Leave;
        }
        let label = Said::new(&field.label);
        if field.control == Control::File {
            return self.file(field, &label);
        }
        let is_part = label.is_any(&["month", "day", "year"]) && !field.within.is_empty();
        let asked = match is_part {
            true => Said::new(&field.within),
            false => label.saying(&Said::new(&self.company), "this company"),
        };
        let head = self.head(key);
        let line = head.is_none().then(|| ToSign::of(field, &asked)).flatten();
        if let Some(signed) = line.and_then(|line| self.signed(field, line)) {
            return signed;
        }
        if let Some(answer) = self.learned.get(&self.question(&field.label).0) {
            let want = match answer.to_lowercase().as_str() {
                "yes" => Want::Yes,
                "no" => Want::No,
                _ => Want::Named(answer.clone()),
            };
            let say = Answer::Say(answer.clone(), want);
            if let Some(fill) = fitted(field, options, say) {
                return Decision::Fill(fill, Source::Candidate);
            }
            return missing(field);
        }
        if let Some(permit) = self.permit(field, &label, options) {
            return permit;
        }
        if field.control == Control::Checkbox {
            let goes_on = head.map(|head| Span::of(head).is_open);
            return match goes_on {
                Some(goes_on) if label.has_any(&["currently", "current", "present"]) => {
                    Decision::Fill(Fill::Tick(goes_on), Source::Resume)
                }
                _ => tick(field, &label),
            };
        }
        if label.key().is_empty() {
            return match field.required {
                true => Decision::AskModel,
                false => Decision::Leave,
            };
        }
        let known = match head {
            Some(head) => self.entry(head, field, &label, options),
            None => self.known(field, &asked, options),
        };
        known.unwrap_or(Decision::AskModel)
    }

    fn full_name(&self) -> Option<String> {
        let name = format!("{} {}", self.facts.first_name, self.facts.last_name);
        Some(name.trim().to_owned()).filter(|name| !name.is_empty())
    }

    /// What goes on a line to sign or in the date beside one, or `None` when the field takes no text.
    fn signed(&self, field: &Field, line: ToSign) -> Option<Decision> {
        let day = dated_text(field, self.today)?;
        let ToSign::Name { is_dated } = line else {
            return Some(Decision::Fill(Fill::Text(day), Source::Rule));
        };
        let text = match (self.full_name(), is_dated) {
            (Some(name), true) => format!("{name}, {day}"),
            (Some(name), false) => name,
            (None, _) if field.required => return Some(Decision::NeedsName),
            (None, _) => return Some(Decision::Leave),
        };
        Some(Decision::Fill(Fill::Text(text), Source::Applicant))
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
            return Decision::Fill(Fill::File(self.resume.clone()), Source::Resume);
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
    fn entry(
        &self,
        head: &str,
        field: &Field,
        label: &Said,
        options: &[String],
    ) -> Option<Decision> {
        let span = Span::of(head);
        let place = Said::new(&format!("{} {}", field.within, field.label));
        let found = |answer: Option<Answer>| {
            let fill = answer.and_then(|answer| fitted(field, options, answer));
            Some(match fill {
                Some(fill) => Decision::Fill(fill, Source::Resume),
                None if field.required => Decision::AskCandidate,
                None => Decision::Leave,
            })
        };
        if label.is_any(&["degree", "degree type", "level of education"]) {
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

    fn known(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
        let facts = &self.facts;
        let is_choice = !options.is_empty();
        let own = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        let give = |answer: Answer, source: Source| {
            Some(match fitted(field, options, answer) {
                Some(fill) => Decision::Fill(fill, source),
                None => Decision::AskModel,
            })
        };
        let fact = |text: Option<String>| match text {
            Some(text) => give(
                Answer::Say(text.clone(), Want::Named(text)),
                Source::Applicant,
            ),
            None => Some(missing(field)),
        };
        let yes_or_no = |yes: bool, source: Source| {
            let say = match yes {
                true => Answer::Say("Yes".to_owned(), Want::Yes),
                false => Answer::Say("No".to_owned(), Want::No),
            };
            Some(match fitted(field, options, say) {
                Some(fill) => Decision::Fill(fill, source),
                None if field.required => Decision::AskModel,
                None => Decision::Leave,
            })
        };

        if is_private(label) {
            return Some(missing(field));
        }
        if label.has("preferred full name") {
            return fact(own(&facts.preferred_name));
        }
        let is_wanted = label.has_any(&WANTED);
        let kinds = kinds(options, if is_wanted { 2 } else { 3 });
        let is_hours = |kind: &JobType| [JobType::FullTime, JobType::PartTime].contains(kind);
        let has_hours = kinds.iter().flatten().any(|(_, kind)| is_hours(kind));
        let asks_now = has_hours || label.has("employment status");
        if (asks_now || is_wanted && kinds.is_some()) && !label.has_any(&PAST) {
            return Some(match kinds.filter(|_| is_wanted) {
                Some(kinds) => self.kind_of_work(field, &kinds),
                None => missing(field),
            });
        }
        if label.has_any(&PAY) {
            return self.pay(field, label, options);
        }
        if label.has_any(&["notice period", "notice", "days notice"]) {
            return Some(match self.days_left() {
                None => missing(field),
                Some(days) => self.notice(field, options, days),
            });
        }
        if label.has_any(&[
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
        ]) {
            return Some(match self.days_left() {
                None => missing(field),
                Some(days) => {
                    let start = later(self.today, days);
                    match fitted(field, options, Answer::Day(start)) {
                        Some(fill) => Decision::Fill(fill, Source::Applicant),
                        None => self.notice(field, options, days),
                    }
                }
            });
        }
        let is_about_health = options
            .iter()
            .any(|option| Said::new(option).has("have a disability"));
        if (label.has_any(&SELF_ID) || is_about_health) && !label.has("accommodation") {
            let decline = Want::Decline.among(options).map(|at| options[at].clone());
            return Some(match decline {
                Some(option) => Decision::Fill(Fill::Pick(vec![option]), Source::Rule),
                None if field.required => Decision::AskCandidate,
                None => Decision::Leave,
            });
        }
        if label.has_any(&["referred", "referral", "referrer", "who referred you"])
            && !label.has_any(&["how did you hear", "hear about"])
        {
            return yes_or_no(false, Source::Rule);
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
        if label.has_any(&["applied", "application"])
            && label.has_any(&["before", "previously", "in the past", "ever"])
            && (is_choice || field.control == Control::Buttons)
        {
            let name = Said::new(&self.company);
            let before = self.applied_to.iter().any(|one| Said::new(one) == name);
            return yes_or_no(before, Source::Rule);
        }
        if label.has_any(&["worked", "employed", "employee", "work for"])
            && label.has_any(&[
                "previously",
                "ever",
                "currently",
                "former",
                "formerly",
                "past",
                "before",
            ])
            && label.has_any(&[
                "us",
                "our company",
                "here",
                "subsidiary",
                "affiliate",
                "this company",
            ])
        {
            let name = Said::new(&self.company);
            let was = self
                .about
                .jobs
                .iter()
                .any(|job| Said::new(job).has(name.key()));
            return yes_or_no(was, Source::Resume);
        }
        if label.has_any(&[
            "18 years",
            "over 18",
            "at least 18",
            "legal working age",
            "legal age",
        ]) {
            return yes_or_no(true, Source::Rule);
        }
        let offers = |want: &Want| want.among(options).is_some();
        if is_choice && offers(&Want::Yes) && offers(&Want::No) {
            let is_flexible = label.has_any(&[
                "willing",
                "comfortable",
                "able",
                "open",
                "okay",
                "relocate",
                "commute",
                "travel",
                "onsite",
                "on site",
                "hybrid",
            ]);
            if is_flexible && !label.has_any(SKILL) {
                return yes_or_no(true, Source::Rule);
            }
        }
        if is_choice && label.has_any(&MARKETING) && offers(&Want::No) {
            return yes_or_no(false, Source::Rule);
        }
        if options.len() <= 2 && is_choice && label.has_any(&CONSENT) && !label.has("sponsorship") {
            let say = Answer::Say(String::new(), Want::FirstOf(AGREE));
            return give(say, Source::Rule);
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
                Some(option) => Decision::Fill(Fill::Pick(vec![option]), Source::Applicant),
                None if options.is_empty() => {
                    let name = self.phone_country().map(|country| country.name.to_owned());
                    match (name, self.dial_code()) {
                        (Some(name), Some(code)) => {
                            let want = Want::PhoneCode(code, self.phone_country());
                            Decision::Fill(Fill::Search(name, want), Source::Applicant)
                        }
                        _ => missing(field),
                    }
                }
                None => missing(field),
            });
        }
        if label.count() > 7 {
            return None;
        }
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
        ]) {
            return fact(self.full_name());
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
        if label.has("linkedin") {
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
        self.location(field, label, options, &fact)
    }

    fn location(
        &self,
        field: &Field,
        label: &Said,
        options: &[String],
        fact: &impl Fn(Option<String>) -> Option<Decision>,
    ) -> Option<Decision> {
        let place = self.place.as_ref();
        let give = |text: Option<&String>, want: Option<Want>| {
            let Some((text, want)) = text.zip(want) else {
                return Some(missing(field));
            };
            let fill = fitted(field, options, Answer::Say(text.clone(), want));
            Some(fill.map_or(missing(field), |fill| Decision::Fill(fill, Source::Posting)))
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
        ]) || label.has_any(&[
            "where are you located",
            "where are you based",
            "where do you live",
            "where are you currently",
            "currently located",
            "currently based",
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

    /// The key and the words that the app keeps a question under. A question about the right to work
    /// that names no country has 1 answer for each country.
    pub fn question(&self, label: &str) -> (String, String) {
        let said = Said::new(label);
        let place = self.place.as_ref();
        match place.filter(|_| asks_permit(&said) && country_in(&said).is_none()) {
            Some(Located { country, .. }) => (
                format!("{} in {}", said.key(), country.code.to_lowercase()),
                format!("{label} ({})", country.name),
            ),
            None => (said.key().to_owned(), label.to_owned()),
        }
    }

    /// What the candidate said of their right to work. A question that this does not answer goes to
    /// the candidate and never to a model.
    fn permit(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
        if !asks_permit(label) {
            return None;
        }
        let right = self.right_in(label);
        let yes = if label.has_any(&SPONSOR) {
            let is_alone = label.has_any(&["without", "not require", "not need"]);
            right.map(|right| (right == RightToWork::Unrestricted) == is_alone)
        } else if label.has_any(&RIGHT) || is_able(label) {
            right.map(|right| right != RightToWork::SponsorshipNow)
        } else {
            None
        };
        let fill = yes.and_then(|yes| match (field.control, yes) {
            (Control::Checkbox, false) => None,
            (_, true) => fitted(field, options, Answer::Say("Yes".to_owned(), Want::Yes)),
            (_, false) => fitted(field, options, Answer::Say("No".to_owned(), Want::No)),
        });
        Some(fill.map_or(missing(field), |fill| {
            Decision::Fill(fill, Source::Applicant)
        }))
    }

    /// Whether the candidate may work in the country that a question names, or in the job's.
    fn right_in(&self, label: &Said) -> Option<RightToWork> {
        let of_job = || self.place.as_ref().map(|place| place.country);
        let country = country_in(label).or_else(of_job)?;
        let rights = self.facts.work_rights.iter();
        let mut rights = rights.filter(|right| right.country == country.code);
        rights.next()?.right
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

    fn notice(&self, field: &Field, options: &[String], days: u32) -> Decision {
        let label = Said::new(&field.label);
        let text = match days {
            _ if field.kind == "number" || label.has_any(&["in days", "days"]) => days.to_string(),
            0 => "Available immediately".to_owned(),
            days => format!("{days} days"),
        };
        let as_months = options
            .iter()
            .any(|option| Said::new(option).has_any(&["month", "months"]));
        let days = f64::from(days);
        let amount = if as_months {
            (days / 30.0).round()
        } else {
            days
        };
        let at_once = Want::FirstOf(&["immediate", "immediately", "available now", "none"]);
        let want = match days {
            0.0 if at_once.among(options).is_some() => at_once,
            _ => Want::Number(amount),
        };
        match fitted(field, options, Answer::Say(text, want)) {
            Some(fill) => Decision::Fill(fill, Source::Applicant),
            None => Decision::AskModel,
        }
    }

    fn pay(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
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
        let (pay, source) = if is_current && !is_wanted {
            let pay = self.facts.current_pay.as_ref();
            (
                pay.map(|pay| (pay.amount, pay.currency.clone())),
                Source::Applicant,
            )
        } else if is_wanted {
            (self.floor.clone(), Source::Search)
        } else {
            return None;
        };
        let Some((amount, currency)) = pay else {
            return Some(missing(field));
        };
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
        let fill = fitted(field, options, Answer::Say(text, Want::Number(shown)));
        Some(fill.map_or(Decision::AskModel, |fill| Decision::Fill(fill, source)))
    }

    /// The kinds of work the candidate looks for. A field that takes 1 and offers 2 of them is theirs.
    fn kind_of_work(&self, field: &Field, kinds: &[(&String, JobType)]) -> Decision {
        let wanted = kinds
            .iter()
            .filter(|(_, kind)| self.job_types.contains(kind));
        let wanted: Vec<String> = wanted.map(|(option, _)| (*option).clone()).collect();
        match wanted.len() {
            0 => missing(field),
            1 => Decision::Fill(Fill::Pick(wanted), Source::Search),
            _ if field.multiple => Decision::Fill(Fill::Pick(wanted), Source::Search),
            _ => missing(field),
        }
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

    fn phone_code(&self, options: &[String]) -> Option<String> {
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
        want.among(options).map(|at| options[at].clone())
    }

    /// The phone number for a form that asks the country code in a field of its own.
    pub fn national_phone(&self) -> Option<String> {
        let code = self.dial_code()?;
        let rest = self.facts.phone.strip_prefix(&code)?;
        Some(rest.trim_start_matches([' ', '-']).to_owned())
    }

    /// All the app may say of the candidate, for a model to read.
    pub fn sheet(&self) -> String {
        let facts = &self.facts;
        let mut sheet = vec![format!("Name: {} {}", facts.first_name, facts.last_name)];
        for right in &facts.work_rights {
            let says = match right.right {
                None => continue,
                Some(RightToWork::Unrestricted) => "may work there with no visa from an employer",
                Some(RightToWork::SponsorshipLater) => "may work there now and needs a visa later",
                Some(RightToWork::SponsorshipNow) => "needs a visa from the employer to start",
            };
            sheet.push(format!("Right to work in {}: {says}", right.country));
        }
        if let Some(days) = self.days_left() {
            sheet.push(format!("Notice: {days} days"));
        }
        if let Some((amount, currency)) = &self.floor {
            sheet.push(format!(
                "Expected pay a year: {currency} {}",
                grouped(*amount)
            ));
        }
        if let Some(place) = &self.place {
            let city = place.city.as_deref().unwrap_or_default();
            sheet.push(format!("Location: {city}, {}", place.country.name));
        }
        sheet.join("\n")
    }
}

/// The country that a question names.
fn country_in(label: &Said) -> Option<&'static Country> {
    let named = COUNTRIES
        .iter()
        .find(|country| label.has(Said::new(country.name).key()));
    named.or_else(|| {
        let is_us = label.has_any(&["the us", "the u s", "usa", "in us"]);
        let code = if is_us {
            "US"
        } else if label.has("the uk") {
            "GB"
        } else {
            ""
        };
        COUNTRIES.iter().find(|country| country.code == code)
    })
}

/// Whether a question asks if the candidate is able to work in a country, and not in an office.
fn is_able(label: &Said) -> bool {
    country_in(label).is_some_and(|country| {
        let name = Said::new(country.name);
        let name = name.key();
        let ways = ["able to work in", "able to work in the"];
        ways.iter().any(|way| label.has(&format!("{way} {name}")))
    })
}

fn asks_permit(label: &Said) -> bool {
    label.has_any(&SPONSOR)
        || label.has_any(&RIGHT)
        || is_able(label)
        || label.has_any(&STATUS) && !label.has_any(SKILL)
}

/// Whether a question asks if the candidate may drive, or if they would pass a check.
fn asks_record(label: &Said) -> bool {
    let may_drive = label.has_any(&DRIVES) && label.has_any(&LICENCES)
        || label.has_any(&MAY_DRIVE)
        || label.is_any(&["do you drive", "can you drive", "are you able to drive"]);
    let accepts = label.has_any(&ACCEPT) || label.has("willing") && !label.has("pass");
    may_drive || label.has_any(&CHECKS) && !accepts && !label.has("experience")
}

/// Whether only the candidate may answer a question, because it asks for a secret or their record.
fn is_private(label: &Said) -> bool {
    (label.has_any(&SECRETS) || asks_record(label)) && !asks_of_job(label)
}

/// Whether a question asks what the job needs, and nothing of the candidate.
fn asks_of_job(label: &Said) -> bool {
    let is_question = ["does", "is", "will"].iter().any(|word| label.starts(word));
    let needs = label.has_any(&[
        "require", "required", "need", "needed", "involve", "part of",
    ]);
    let is_job = label.has_any(&[
        "this job",
        "this role",
        "this position",
        "the job",
        "the role",
        "the position",
    ]);
    let is_theirs = label.has_any(&["you", "your", "i", "my", "applicant", "candidate"]);
    is_question && needs && is_job && !is_theirs
}

/// The options that name 1 kind of work in at most `most` words, when 2 or more do.
fn kinds(options: &[String], most: usize) -> Option<Vec<(&String, JobType)>> {
    let kind = |option: &String| match Said::new(option) {
        said if said.is("ft") => Some(JobType::FullTime),
        said if said.is("pt") => Some(JobType::PartTime),
        said if said.count() > most => None,
        _ => JobType::from_text(option).first().copied(),
    };
    let named = options
        .iter()
        .filter_map(|option| Some((option, kind(option)?)));
    let named: Vec<(&String, JobType)> = named.collect();
    (named.len() > 1).then_some(named)
}

fn missing(field: &Field) -> Decision {
    match field.required {
        true => Decision::AskCandidate,
        false => Decision::Leave,
    }
}

fn tick(field: &Field, label: &Said) -> Decision {
    if field.required {
        return Decision::Fill(Fill::Tick(true), Source::Rule);
    }
    if label.has_any(&MARKETING) || !label.has_any(&CONSENT) {
        return Decision::Leave;
    }
    match label.has_any(&["certify", "attest", "declare", "true and complete"]) {
        true => Decision::Fill(Fill::Tick(true), Source::Rule),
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

/// Puts an answer in the form that a field takes, or `None` when it takes none of it.
fn fitted(field: &Field, options: &[String], answer: Answer) -> Option<Fill> {
    let (text, want) = match answer {
        Answer::Say(text, want) => (text, want),
        Answer::Number(number) => (number.to_string(), Want::Number(f64::from(number))),
        Answer::When(when) => return month_and_year(field, options, when),
        Answer::Day(day) => (dated_text(field, day)?, Want::Named(String::new())),
    };
    if !options.is_empty() {
        let at = want.among(options)?;
        return Some(Fill::Pick(vec![options[at].clone()]));
    }
    match field.control {
        Control::Combobox | Control::Prompt | Control::Typeahead | Control::Menu
            if !text.is_empty() =>
        {
            Some(Fill::Search(text, want))
        }
        Control::Text | Control::LongText if !text.is_empty() => {
            let fits = field
                .limit
                .is_none_or(|limit| text.chars().count() <= limit);
            let is_number = text.parse::<f64>().is_ok();
            (fits && (field.kind != "number" || is_number)).then_some(Fill::Text(text))
        }
        Control::Checkbox => match want {
            Want::Yes => Some(Fill::Tick(true)),
            Want::No => Some(Fill::Tick(false)),
            _ => None,
        },
        _ => None,
    }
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

fn month_and_year(field: &Field, options: &[String], when: When) -> Option<Fill> {
    if !options.is_empty() {
        let at = Want::Number(f64::from(when.year)).among(options)?;
        return Some(Fill::Pick(vec![options[at].clone()]));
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
    Some(Fill::Text(text))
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

/// The options of a field that shows them all the time.
pub(super) fn shown(choices: &[Choice]) -> Vec<String> {
    choices.iter().map(|choice| choice.label.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::applicant::WorkRight;

    const YES_NO: [&str; 2] = ["Yes", "No"];

    /// A candidate who said `right` of Germany, for a job in the country `job`.
    fn me(right: Option<RightToWork>, job: &str) -> Me {
        let facts = Facts {
            work_rights: vec![WorkRight {
                country: "DE".to_owned(),
                right,
            }],
            ..Facts::default()
        };
        let country = COUNTRIES.iter().find(|country| country.code == job);
        Me {
            facts,
            about: About::default(),
            place: country.map(|country| Located {
                city: None,
                region: None,
                country,
            }),
            floor: None,
            job_types: Vec::new(),
            learned: HashMap::new(),
            company: "Kelpie Pay".to_owned(),
            applied_to: Vec::new(),
            today: [2026, 12, 25],
            resume: PathBuf::new(),
            has_code_apart: false,
        }
    }

    fn field(label: &str, control: Control, required: bool) -> Field {
        Field {
            section: String::new(),
            within: String::new(),
            label: label.to_owned(),
            control,
            kind: String::new(),
            required,
            multiple: control == Control::Checkboxes,
            value: String::new(),
            on: false,
            limit: None,
            format: String::new(),
            trap: false,
            error: None,
            refusal: None,
            about: String::new(),
            choices: Vec::new(),
        }
    }

    /// What `me` says to a field, as 1 word and the answer.
    fn says(me: &Me, field: &Field, options: &[&str]) -> String {
        let key = FieldKey {
            section: String::new(),
            within: String::new(),
            label: field.label.clone(),
            nth: 0,
        };
        let options: Vec<String> = options.iter().map(|&option| option.to_owned()).collect();
        match me.decide(&key, field, &options) {
            Decision::Fill(Fill::Pick(labels), _) => format!("picks {}", labels.join(", ")),
            Decision::Fill(Fill::Text(text), _) => format!("writes {text}"),
            Decision::Fill(Fill::Tick(on), _) => format!("ticks {on}"),
            Decision::Fill(fill, _) => format!("fills {fill:?}"),
            Decision::Leave => "leaves it".to_owned(),
            Decision::AskModel => "asks a model".to_owned(),
            Decision::AskCandidate => "asks the candidate".to_owned(),
            Decision::NeedsFile => "needs a file".to_owned(),
            Decision::NeedsName => "needs a name".to_owned(),
        }
    }

    const PERMITS: [&str; 17] = [
        "Are you legally authorized to work in Germany?",
        "Are you able to legally work in Germany?",
        "Are you legally entitled to work in Germany?",
        "Are you able to work in Germany?",
        "Do you have the legal right to work here?",
        "Do you have authorization to work in this country?",
        "Can you give proof of your eligibility to work?",
        "Do you hold a valid residence permit?",
        "Are you willing to sort out your own visa?",
        "Do you need a visa to work in Germany?",
        "Will you require visa support?",
        "Will you now or in the future require sponsorship?",
        "Which visa do you hold?",
        "What is your immigration status?",
        "Are you comfortable with a role that has no visa sponsorship?",
        "I confirm that I have a work permit",
        "I can work in Germany without sponsorship",
    ];

    #[test]
    fn no_rule_and_no_model_answers_a_permit_question_the_candidate_left_open() {
        for right in [None, Some(RightToWork::Unrestricted)] {
            let job = if right.is_none() { "DE" } else { "FR" };
            let me = me(right, job);
            for label in PERMITS {
                if right.is_some() && label.contains("Germany") {
                    continue;
                }
                for (control, options) in [
                    (Control::Radio, &YES_NO[..]),
                    (Control::Text, &[]),
                    (Control::Checkbox, &[]),
                ] {
                    let asked = says(&me, &field(label, control, true), options);
                    assert_eq!(asked, "asks the candidate", "{label} {control:?} {job}");
                    let left = says(&me, &field(label, control, false), options);
                    assert_eq!(left, "leaves it", "{label} {control:?} {job}");
                }
            }
        }
    }

    #[test]
    fn a_permit_question_gets_what_the_candidate_said_and_nothing_more() {
        use RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
        let authorized = "Are you legally authorized to work in Germany?";
        let sponsored = "Will you require visa support to work in Germany?";
        let box_authorized = "I am authorized to work in Germany";
        let box_alone = "I can work in Germany without sponsorship";
        let box_sponsored = "I will require sponsorship";
        for (right, answers, ticks) in [
            (
                Unrestricted,
                ["picks Yes", "picks No"],
                ["ticks true", "ticks true", "leaves it"],
            ),
            (
                SponsorshipLater,
                ["picks Yes", "picks Yes"],
                ["ticks true", "leaves it", "ticks true"],
            ),
            (
                SponsorshipNow,
                ["picks No", "picks Yes"],
                ["leaves it", "leaves it", "ticks true"],
            ),
        ] {
            let me = me(Some(right), "DE");
            for (label, answer) in [authorized, sponsored].into_iter().zip(answers) {
                let field = field(label, Control::Radio, true);
                assert_eq!(says(&me, &field, &YES_NO), answer, "{label} {right:?}");
            }
            let boxes = [box_authorized, box_alone, box_sponsored];
            for (label, tick) in boxes.into_iter().zip(ticks) {
                let field = field(label, Control::Checkbox, false);
                assert_eq!(says(&me, &field, &[]), tick, "{label} {right:?}");
            }
        }
        let me = me(Some(Unrestricted), "DE");
        let status = ["Citizen", "Permanent resident", "Visa holder"];
        let asked = field("What is your work authorization?", Control::Radio, true);
        assert_eq!(says(&me, &asked, &status), "asks the candidate");
        let must = field(box_sponsored, Control::Checkbox, true);
        assert_eq!(says(&me, &must, &[]), "asks the candidate");
    }

    #[test]
    fn a_permit_answer_for_a_country_the_form_does_not_name_stays_in_that_country() {
        let label = "Are you authorized to work in the country of this job?";
        let mut german = me(None, "DE");
        let (key, asked) = german.question(label);
        assert_eq!(asked, format!("{label} (Germany)"));
        german.learned = HashMap::from([(key, "Yes".to_owned())]);
        let radio = field(label, Control::Radio, true);
        let tick = field(label, Control::Checkbox, true);
        assert_eq!(says(&german, &radio, &YES_NO), "picks Yes");
        assert_eq!(says(&german, &tick, &[]), "ticks true");
        let french = Me {
            learned: german.learned,
            ..me(None, "FR")
        };
        assert_eq!(says(&french, &radio, &YES_NO), "asks the candidate");
        let (key, asked) = french.question("Are you authorized to work in Germany?");
        assert_eq!(key, "are you authorized to work in germany");
        assert_eq!(asked, "Are you authorized to work in Germany?");
    }

    #[test]
    fn a_notice_with_no_days_and_no_last_day_goes_to_the_candidate() {
        let asked = "What is your notice period?";
        for (notice, answer) in [
            (Notice::Working { days: None }, "asks the candidate"),
            (Notice::Serving { last_day: None }, "asks the candidate"),
            (Notice::Working { days: Some(60) }, "writes 60 days"),
        ] {
            let mut me = me(None, "DE");
            me.facts.notice = Some(notice.clone());
            let field = field(asked, Control::Text, true);
            assert_eq!(says(&me, &field, &[]), answer, "{notice:?}");
        }
    }

    #[test]
    fn a_question_that_only_sounds_like_a_permit_keeps_its_own_rule() {
        let me = me(None, "DE");
        for (label, control, says_it) in [
            (
                "Are you able to work in our Berlin office 3 days a week?",
                Control::Radio,
                "picks Yes",
            ),
            (
                "Do you have experience with Visa and Mastercard payments?",
                Control::Radio,
                "asks a model",
            ),
            (
                "I authorize Kelpie Pay to keep my data",
                Control::Checkbox,
                "ticks true",
            ),
        ] {
            let options = if control == Control::Radio {
                &YES_NO[..]
            } else {
                &[]
            };
            assert_eq!(
                says(&me, &field(label, control, true), options),
                says_it,
                "{label}"
            );
        }
    }

    const RECORD: [&str; 27] = [
        "This position requires you to obtain a Restricted Area Identification Card (RAIC), which involves a full background check, would you pass this background check?",
        "Can you pass a mandatory background check?",
        "Are you willing and able to pass a drug test?",
        "Do you have a valid drivers License?",
        "Do you possess a valid driver's license?",
        "Do you have TS/SCI clearance?",
        "Do you have an active Secret or Top Secret clearance?",
        "Do you have an active Top Secret clearance as well as a full scope polygraph?",
        "Do you currently hold an active US security clearance?",
        "Have you ever been convicted of a felony?",
        "Have you ever been convicted of a DUI?",
        "Are you excluded from working at a company that participates in the Medicare, Medicaid, or other federal health care programs?",
        "Have you ever been investigated, disciplined, or cited for a breach of ethics for unprofessional conduct?",
        "Do you currently hold a valid FAA First-Class Medical Certificate and meet its requirements?",
        "What is your current status of your COVID vaccination?",
        "Are you licensed to drive?",
        "Are you a licensed driver?",
        "Do you hold a full UK driving licence?",
        "Do you have a valid driving permit?",
        "Do you have a clean driving record?",
        "Can you legally drive in Ontario?",
        "Are you able to drive a company vehicle?",
        "Do you have a CDL?",
        "Do you drive?",
        "Do you have a car and a full clean licence?",
        "Active Security Clearance(s)",
        "This position requires a Secret clearance. Do you hold one?",
    ];

    #[test]
    fn a_question_on_the_candidates_record_goes_to_the_candidate() {
        let me = me(None, "US");
        for label in RECORD {
            for (control, options) in [(Control::Radio, &YES_NO[..]), (Control::LongText, &[])] {
                let asked = says(&me, &field(label, control, true), options);
                assert_eq!(asked, "asks the candidate", "{label} {control:?}");
                let left = says(&me, &field(label, control, false), options);
                assert_eq!(left, "leaves it", "{label} {control:?}");
            }
        }
        let told = me.question(RECORD[0]).0;
        let told = Me {
            learned: HashMap::from([(told, "No".to_owned())]),
            ..me
        };
        let field = field(RECORD[0], Control::Radio, true);
        assert_eq!(says(&told, &field, &YES_NO), "picks No");
    }

    #[test]
    fn a_question_about_the_job_is_no_question_on_a_record() {
        let me = me(None, "US");
        for label in [
            "Does this job require a security clearance?",
            "Is a driver's license needed for this role?",
            "Will this position involve a background check?",
        ] {
            let field = field(label, Control::Radio, true);
            assert_eq!(says(&me, &field, &YES_NO), "asks a model", "{label}");
        }
    }

    #[test]
    fn work_that_drives_something_else_is_no_question_on_a_record() {
        let me = me(None, "US");
        for label in [
            "How do you drive adoption of a new tool?",
            "How would you drive license renewals with our partners?",
            "Why do you want to work on self-driving cars?",
            "Do you have experience with database-driven applications?",
            "Do you have a track record of driving results?",
        ] {
            let field = field(label, Control::LongText, true);
            assert_eq!(says(&me, &field, &[]), "asks a model", "{label}");
        }
    }

    #[test]
    fn consent_to_a_check_and_work_with_checks_are_no_question_on_a_record() {
        let me = me(None, "US");
        for (label, answer) in [
            (
                "Are you willing to submit a background check during the hiring process?",
                "picks Yes",
            ),
            (
                "Are you willing to submit a drug screen and background check?",
                "picks Yes",
            ),
            (
                "This is a full-time role through an Employer of Record, with background verification and no concurrent employment. Do you agree?",
                "picks Yes",
            ),
            (
                "I understand that any offer of employment I receive will be conditional on passing a background check, references, other pre-employment screening, and a drug test (at sites where required).",
                "picks Yes",
            ),
            (
                "Do you have experience with background checks?",
                "asks a model",
            ),
        ] {
            let field = field(label, Control::Radio, true);
            assert_eq!(says(&me, &field, &YES_NO), answer, "{label}");
        }
    }

    const CASSIA: &str = "I verify the information provided on this application is true and correct to the best of my knowledge. (enter your full name and today's date to confirm this)";
    const RUBRIK: &str =
        "Please Review the NDA and indicate your agreement by typing your full name below";
    const BLOCK: &str = "I certify that all of the information I have provided is correct and complete and realize that falsification or misrepresentation, including omission, on this or any other personnel record, or in the hiring process, may be grounds for refusal of employment, or if hired, may lead to disciplinary action, up to and including termination. By signing this Electronic Signature Acknowledgment Online Form, I agree that my electronic signature is the legally binding equivalent to my handwritten signature. Whenever I execute an electronic signature, it has the same validity and meaning as my handwritten signature. I will not, at any time in the future, repudiate the meaning of my electronic signature or claim that my electronic signature is not legally binding. Please sign by typing your Full Legal First, Middle Initial, and Last Name.";
    const LYFT: &str = "I certify that the facts set forth in this Application for Employment are true and complete to the best of my knowledge. I understand that if I am employed, false statements, omissions or misrepresentations may result in my dismissal. I authorize the Employer to make an investigation of any of the facts set forth in this application and release the Employer from any liability. The employer may contact any provided references.";
    /// The words under Lyft's field, which the reader gives in `about` after the label.
    const LYFT_HELP: &str = "Please enter your full name and today's date to signify your electronic signature for this statement.";
    const SERVICENOW: &str = "Name (Signature Field):";
    const EUROFINS: &str = "Please enter your full name.";
    const ASANA: &str = "[Optional] Preferred Full Name (The name that you would like to be referred to as. Please input your legal name in the first and last name fields above.)";

    fn ada() -> Me {
        Me {
            facts: Facts {
                first_name: "Ada".to_owned(),
                last_name: "Lovelace".to_owned(),
                preferred_name: "Addie".to_owned(),
                ..Facts::default()
            },
            ..me(None, "US")
        }
    }

    /// `me`, who once typed `answer` to a question.
    fn told(me: Me, label: &str, answer: &str) -> Me {
        let key = me.question(label).0;
        Me {
            learned: HashMap::from([(key, answer.to_owned())]),
            ..me
        }
    }

    /// A text field as the reader gives it, with the words around it in `about`.
    fn to_sign(label: &str, required: bool) -> Field {
        let help = if label == LYFT { LYFT_HELP } else { "" };
        Field {
            about: format!("{label} {help}"),
            ..field(label, Control::Text, required)
        }
    }

    #[test]
    fn a_line_to_sign_gets_the_candidates_full_name() {
        for label in [RUBRIK, BLOCK, SERVICENOW, EUROFINS] {
            for control in [Control::Text, Control::LongText] {
                for required in [true, false] {
                    let line = field(label, control, required);
                    assert_eq!(says(&ada(), &line, &[]), "writes Ada Lovelace", "{label}");
                }
            }
        }
    }

    #[test]
    fn a_line_to_sign_gets_the_date_only_when_it_asks_for_one() {
        for label in [CASSIA, LYFT] {
            let line = to_sign(label, true);
            let signed = "writes Ada Lovelace, 25 December 2026";
            assert_eq!(says(&ada(), &line, &[]), signed, "{label}");
        }
        let lever = Field {
            section: "VOLUNTARY SELF-IDENTIFICATION OF DISABILITY".to_owned(),
            ..to_sign("Date", true)
        };
        for apart in [lever, to_sign("Today's date", true)] {
            assert_eq!(says(&ada(), &apart, &[]), "writes 25 December 2026");
        }
    }

    /// Workday gives a date 3 fields.
    #[test]
    fn each_part_of_a_date_beside_a_signature_gets_its_number() {
        for (label, number) in [("Month", "12"), ("Day", "25"), ("Year", "2026")] {
            let part = Field {
                within: "Date".to_owned(),
                ..to_sign(label, true)
            };
            assert_eq!(says(&ada(), &part, &[]), format!("writes {number}"));
        }
    }

    #[test]
    fn a_date_in_a_job_of_the_resume_is_not_the_day_of_the_submit() {
        let mut ada = ada();
        ada.about.jobs = vec!["Analyst, Engine Works, Mar 2021 - Present".to_owned()];
        let key = FieldKey {
            section: "Work Experience 1".to_owned(),
            within: String::new(),
            label: "Date".to_owned(),
            nth: 0,
        };
        let decision = ada.decide(&key, &to_sign("Date", true), &[]);
        assert!(matches!(decision, Decision::AskModel), "{decision:?}");
    }

    #[test]
    fn no_answer_of_an_older_day_signs_a_form() {
        for (label, old, signed) in [
            (
                CASSIA,
                "Ada Lovelace, 24 December 2026",
                "writes Ada Lovelace, 25 December 2026",
            ),
            ("Date", "24 December 2026", "writes 25 December 2026"),
        ] {
            let told = told(ada(), label, old);
            assert_eq!(says(&told, &to_sign(label, true), &[]), signed, "{label}");
        }
    }

    /// The app then stops when the page cuts the text, and no older answer goes in for it.
    #[test]
    fn a_line_to_sign_with_too_little_room_gets_no_other_answer() {
        for (label, signed) in [
            (CASSIA, "writes Ada Lovelace, 25 December 2026"),
            (RUBRIK, "writes Ada Lovelace"),
            ("Date", "writes 25 December 2026"),
        ] {
            let line = Field {
                limit: Some(5),
                ..to_sign(label, true)
            };
            let told = told(ada(), label, "24/12");
            assert_eq!(says(&told, &line, &[]), signed, "{label}");
        }
    }

    /// TELUS Digital's field, whose help text asks for the name and whose label states nothing.
    #[test]
    fn a_field_for_the_full_name_is_no_line_to_sign() {
        let field = Field {
            about: "Full Name Please enter your full legal name".to_owned(),
            ..field("Full Name", Control::Text, true)
        };
        assert_eq!(says(&ada(), &field, &[]), "writes Ada Lovelace");
        let told = told(ada(), "Full Name", "Ada King Lovelace");
        assert_eq!(says(&told, &field, &[]), "writes Ada King Lovelace");
    }

    #[test]
    fn a_line_to_sign_waits_for_the_name_and_never_for_a_typed_answer() {
        for label in [CASSIA, RUBRIK, BLOCK, LYFT, SERVICENOW, EUROFINS] {
            let typed = told(me(None, "US"), label, "Ada Lovelace, 24 December 2026");
            for me in [me(None, "US"), typed] {
                for (required, said) in [(true, "needs a name"), (false, "leaves it")] {
                    let line = to_sign(label, required);
                    assert_eq!(says(&me, &line, &[]), said, "{label}");
                }
            }
        }
    }

    #[test]
    fn a_box_beside_a_line_to_sign_gets_a_tick_and_no_name() {
        let agree = field(RUBRIK, Control::Checkbox, true);
        assert_eq!(says(&ada(), &agree, &[]), "ticks true");
    }

    #[test]
    fn a_preferred_full_name_is_never_the_legal_one() {
        let field = field(ASANA, Control::Text, false);
        assert_eq!(says(&ada(), &field, &[]), "writes Addie");
        let mut formal = ada();
        formal.facts.preferred_name.clear();
        assert_eq!(says(&formal, &field, &[]), "leaves it");
    }

    #[test]
    fn a_line_to_sign_that_states_a_record_goes_to_the_candidate() {
        let felony = "I certify that I have never been convicted of a felony. (enter your full name and today's date to confirm this)";
        let line = field(felony, Control::Text, true);
        assert_eq!(says(&ada(), &line, &[]), "asks the candidate");
    }

    #[test]
    fn a_question_that_only_names_a_name_is_no_line_to_sign() {
        for label in [
            "Please provide the name of your current (or most recent) company",
            "Have you ever applied, interviewed, received an offer, or been employed with PwC or its predecessor firms? If yes, please provide firm name, estimated date, location, position, and name at time of application.",
            "If you were referred by a TELUS Digital employee, please enter their name below.",
            "If your application is a referral from an employee of Mercari Group, please enter the employee's name. If your application is not a referral, please enter NA",
            "Did you sign any non-competition or non-solicitation agreement with your current employer (or other company) that might impact or prevent you to work in any way for Intel?",
        ] {
            for control in [Control::Text, Control::LongText] {
                let said = says(&ada(), &field(label, control, true), &[]);
                assert!(!said.contains("Lovelace"), "{label}: {said}");
            }
        }
    }

    #[test]
    fn the_kind_of_work_comes_from_the_search() {
        const HOURS: &str = "Are you looking for a part-time or full-time position?";
        const DESIRED: &str = "Employment desired - check all that apply.";
        let any = me(None, "US");
        let looks_for = |job_types: &[JobType]| Me {
            job_types: job_types.to_vec(),
            ..me(None, "US")
        };
        let full = looks_for(&[JobType::FullTime]);
        let two = looks_for(&[JobType::FullTime, JobType::PartTime]);
        let intern = looks_for(&[JobType::Internship]);
        let kinds = ["Full Time", "Part Time", "Temporary"];
        for (me, label, control, options, answer) in [
            (
                &full,
                HOURS,
                Control::Checkboxes,
                &["PT", "FT"][..],
                "picks FT",
            ),
            (
                &two,
                DESIRED,
                Control::Checkboxes,
                &kinds,
                "picks Full Time, Part Time",
            ),
            (
                &full,
                "Are you currently looking for part-time or full-time work?",
                Control::Select,
                &["Full-Time", "Contractor", "Internship"],
                "picks Full-Time",
            ),
            (
                &two,
                "Are you interested in Part-Time or Full-Time work?",
                Control::Select,
                &["Full-Time", "Part-Time"],
                "asks the candidate",
            ),
            (
                &intern,
                HOURS,
                Control::Checkboxes,
                &["PT", "FT"],
                "asks the candidate",
            ),
            (
                &any,
                HOURS,
                Control::Checkboxes,
                &["PT", "FT"],
                "asks the candidate",
            ),
        ] {
            let field = field(label, control, true);
            assert_eq!(says(me, &field, options), answer, "{label} {options:?}");
        }
        let past = field(
            "Have you ever worked at Adobe in the following capacity",
            Control::Checkboxes,
            true,
        );
        let past_kinds = ["Employee", "Intern", "Other"];
        assert_eq!(says(&full, &past, &past_kinds), "asks a model");
    }

    #[test]
    fn the_search_does_not_say_what_work_the_candidate_has_now() {
        let me = Me {
            job_types: vec![JobType::FullTime],
            ..me(None, "US")
        };
        let bare = &["Full-Time", "Part-Time"][..];
        let told = &["Employed full-time", "Employed part-time", "Not employed"];
        for (label, kinds) in [
            ("Employment status?", bare),
            ("Work Type", bare),
            ("What is your current employment status?", told),
            ("Employment status", &["Full-Time", "Unemployed", "Student"]),
            ("Do you presently work full-time or part-time?", bare),
        ] {
            let asked = says(&me, &field(label, Control::Select, true), kinds);
            assert_eq!(asked, "asks the candidate", "{label}");
            let left = says(&me, &field(label, Control::Select, false), kinds);
            assert_eq!(left, "leaves it", "{label}");
        }
        let heard = field("How did you learn about this role?", Control::Select, true);
        let sources = ["Coupa Career Site", "Other Job Board", "Other Event"];
        assert_eq!(says(&me, &heard, &sources), "picks Coupa Career Site");
    }
}
