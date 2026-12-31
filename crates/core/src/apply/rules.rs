//! The answers that need no model: which question a field is, and what the candidate's own data says
//! to it. A fact that is not there is never made up.

use std::path::PathBuf;

use findsyoujobs_docs::About;
use findsyoujobs_sources::posting::JobType;
use findsyoujobs_store::applicant::{Asking, Question};
use findsyoujobs_store::apply::{Kind, Source};
use findsyoujobs_store::people::Referrer;

use self::once::{Pay, Permit};
use super::contact::{Contact, OwnContacts};
use super::form::{Choice, Control, Field, FieldKey};
use super::words::{Level, Said, Span, Want, When, is_year, month_name};
use crate::applicant::{Facts, Notice, RightToWork, day};
use crate::countries::{COUNTRIES, Country};
use crate::places::{Index, Located};

pub(crate) mod once;

/// Everything the app may say about the candidate and the job.
pub(super) struct Me {
    pub facts: Facts,
    pub about: About,
    /// Where the job is, or where the candidate lives when the posting names no place or 1 around it.
    pub place: Option<Located>,
    pub place_from: Source,
    /// The country that the posting names.
    pub job_in: Option<&'static Country>,
    /// The posting's own words for the place.
    pub job_text: String,
    pub places: &'static Index,
    /// The least pay a year the candidate looks for, with its currency.
    pub floor: Option<(u32, String)>,
    /// The kinds of work the candidate looks for, or none while their search takes every kind.
    pub job_types: Vec<JobType>,
    /// What earlier forms asked the candidate, with their answers.
    pub learned: Vec<Question>,
    pub company: String,
    /// The employers the candidate applied to before.
    pub applied_to: Vec<String>,
    pub referrer: Option<Referrer>,
    /// The year, the month and the day where the candidate is.
    pub today: [u32; 3],
    pub resume: PathBuf,
    /// The form asks for the country code of the phone in a field of its own.
    pub has_code_apart: bool,
    pub asked_on_earlier_pages: Vec<Contact>,
}

/// A part of the resume that a form asks for entry by entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Jobs,
    Degrees,
}

impl Part {
    pub fn named(headings: [&str; 2]) -> Option<Self> {
        let heading = Said::new(&headings.join(" "));
        if heading.count() > LONGEST_HEADING || heading.has_any(&HIGH_SCHOOL) {
            return None;
        }
        if heading.has_any(&["education", "academic", "school", "degree"]) {
            return Some(Self::Degrees);
        }
        let is_job = heading.has_any(&[
            "work experience",
            "work history",
            "employment history",
            "employment experience",
            "professional experience",
        ]) || headings
            .map(Said::new)
            .iter()
            .any(|heading| heading.has("employment") && heading.is_only(&EMPLOYMENT_OF_THE_PAST));
        is_job.then_some(Self::Jobs)
    }

    /// The part that a field is about, and which entry of it, counted from 0.
    pub fn of(key: &FieldKey) -> Option<(Self, usize)> {
        if is_about_high_school(key) {
            return None;
        }
        let part = match numbers_a_job(&key.section) {
            true => Self::Jobs,
            false => Self::named([&key.section, &key.within])?,
        };
        let number = |text: &String| Said::new(text).each().last()?.parse::<usize>().ok();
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
    /// So does the candidate, and the app asks in its own words, so that the answer fits other forms.
    AskOnce(Vec<Asking>),
    /// The form wants a file that the app does not have.
    NeedsFile,
    /// The form wants a signature, and the app does not know the candidate's first and last name.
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

const SECRETS: [&str; 40] = [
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
    "forced to resign",
    "been fired",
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
const YES_NO: [&str; 2] = ["Yes", "No"];
/// Words that ask whether the candidate needs a visa from the employer.
const SPONSOR: [&str; 12] = [
    "work authorization sponsorship",
    "work authorisation sponsorship",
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
const WHERE_THE_CANDIDATE_LIVES: [&str; 5] = [
    "you reside",
    "you currently reside",
    "you are based in",
    "your country of residence",
    "your current location",
];
/// Words about a status that Applicant details do not hold.
const STATUS: [&str; 10] = [
    "visa",
    "immigration",
    "residence permit",
    "residency permit",
    "green card",
    "permanent resident",
    "citizen",
    "citizens",
    "u s person",
    "us person",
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
const PAY: [&str; 12] = [
    "salary",
    "ctc",
    "compensation",
    "pay",
    "remuneration",
    "package",
    "salaries",
    "wage",
    "hourly rate",
    "daily rate",
    "day rate",
    "monthly rate",
];
const START: [&str; 15] = [
    "start date",
    "available to start",
    "available to begin",
    "start work",
    "can you start",
    "could you start",
    "available from",
    "available to join",
    "date available",
    "date of availability",
    "earliest start",
    "earliest date",
    "earliest doj",
    "joining date",
    "how soon",
];
/// What a form calls a currency when it does not write the code in capitals.
const MONEY: [(&str, [&str; 4]); 4] = [
    ("USD", ["$", "dollar", "dollars", "usd"]),
    ("EUR", ["€", "euro", "euros", "eur"]),
    ("GBP", ["£", "pound", "pounds", "gbp"]),
    ("INR", ["₹", "rupee", "rupees", "inr"]),
];
const OTHER_DOLLARS: [&str; 5] = ["AUD", "CAD", "HKD", "NZD", "SGD"];
/// Codes of currencies that a question in capitals holds as plain words.
const NOT_MONEY: [&str; 3] = ["ALL", "TOP", "TRY"];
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
/// Words of a question whose "Yes" gives consent and states no fact of the candidate.
const ASKS_CONSENT: [&str; 16] = [
    "i agree",
    "i consent",
    "i acknowledge",
    "i understand",
    "i accept",
    "i certify",
    "i confirm",
    "i declare",
    "i attest",
    "i authorize",
    "i have read",
    "do you agree",
    "do you consent",
    "do you acknowledge",
    "do you understand",
    "by selecting yes",
];
/// Words of a question about the candidate, which no consent answers.
const OF_THE_CANDIDATE: [&str; 10] = [
    "are you",
    "have you",
    "did you",
    "were you",
    "will you",
    "would you",
    "can you",
    "do you have",
    "do you need",
    "do you require",
];
/// How an option of a consent list agrees, and how the other one refuses.
const AGREEMENT: [&str; 5] = ["agree", "consent", "acknowledge", "accept", "understand"];
const REFUSAL: [&str; 11] = [
    "not agree",
    "not consent",
    "not acknowledge",
    "not accept",
    "not understand",
    "don t agree",
    "don t consent",
    "don t accept",
    "disagree",
    "decline",
    "opt out",
];
/// What an employer offers beside the job: the question that the app asks the candidate once, and the
/// words of a form for the offer.
const OFFERS: [(&str, &[&str]); 4] = [
    (
        "May employers keep your details and contact you about their future jobs?",
        &[
            "talent pool",
            "talent community",
            "talent network",
            "future opportunities",
            "future job",
            "future jobs",
            "future openings",
            "future positions",
            "future roles",
        ],
    ),
    (
        "Do you want job alerts from employers?",
        &["job alert", "job alerts"],
    ),
    (
        "Do you want newsletters and marketing mail from employers?",
        &[
            "marketing",
            "newsletter",
            "newsletters",
            "promotional",
            "keep me informed",
            "box to sign up",
        ],
    ),
    (
        "May employers send you text messages, such as SMS or WhatsApp?",
        &["sms", "text message", "text messages", "whatsapp"],
    ),
];
/// Words that ask whether an employer may do what it offers.
const MAY: [&str; 18] = [
    "agree",
    "agreement",
    "allow",
    "consent",
    "contact",
    "contacted",
    "email me",
    "job alerts",
    "keep",
    "opt in",
    "receive",
    "retain",
    "send",
    "sign up",
    "subscribe",
    "talent community",
    "talent network",
    "talent pool",
];
/// Words that ask what the candidate did, and which no offer holds.
const HAS_SKILL: [&str; 8] = [
    "experience in",
    "experience with",
    "familiar with",
    "have you",
    "how many",
    "proficient",
    "worked with",
    "years of",
];
const REFUSES: [&str; 7] = [
    "do not wish",
    "don t wish",
    "do not want",
    "don t want",
    "do not contact",
    "don t contact",
    "opt out of receiving",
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
const HIGH_SCHOOL: [&str; 5] = [
    "high school",
    "secondary school",
    "higher secondary",
    "12th",
    "10th",
];
/// More words than this over a field are a question of their own, and not the heading of a section.
const LONGEST_HEADING: usize = 10;
/// Words of a field for the first or the last date of a job or a degree.
const DATE: [&str; 21] = [
    "actual",
    "attended",
    "completion",
    "date",
    "day",
    "end",
    "ended",
    "expected",
    "first",
    "from",
    "graduated",
    "graduation",
    "last",
    "month",
    "of",
    "or",
    "start",
    "started",
    "to",
    "year",
    "your",
];
pub(super) const PHONE: [&str; 6] = [
    "phone",
    "mobile",
    "telephone",
    "contact number",
    "cell",
    "telefono",
];
/// Words of a question on how much the candidate can do, or for how long they did it.
const THRESHOLD: [&str; 18] = [
    "experience",
    "exposure",
    "expertise",
    "proficient",
    "proficiency",
    "familiar",
    "familiarity",
    "knowledge",
    "skilled",
    "fluent",
    "fluency",
    "hands on",
    "worked with",
    "professionally",
    "years of",
    "years with",
    "years in",
    "years using",
];
/// Words of a fact that an employer verifies, or of a question where a yes says less of the candidate.
const VERIFIED: [&str; 41] = [
    "degree",
    "degrees",
    "bachelor",
    "bachelors",
    "bachelor s",
    "masters",
    "master s",
    "phd",
    "ph d",
    "doctorate",
    "diploma",
    "graduate",
    "graduated",
    "graduation",
    "education",
    "certified",
    "certification",
    "certifications",
    "certificate",
    "license",
    "licensed",
    "licence",
    "employed",
    "employee",
    "employer",
    "employers",
    "employment",
    "title",
    "titles",
    "government",
    "this company",
    "our company",
    "worked at",
    "in the past",
    "gap",
    "gaps",
    "less than",
    "fewer than",
    "no experience",
    "your knowledge",
    "this website",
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
const DATE_SIGNED: [&str; 4] = [
    "today s date",
    "date signed",
    "signature date",
    "date of signature",
];
const BARE_DATE: [&str; 4] = ["date", "date month", "date day", "date year"];
const SIGNATURE: [&str; 7] = [
    "signature",
    "your signature",
    "electronic signature",
    "e signature",
    "type your name",
    "signature full name",
    "name signature field",
];
const FULL_NAME: [&str; 9] = [
    "name",
    "full name",
    "legal name",
    "full legal name",
    "your name",
    "your full name",
    "candidate name",
    "applicant name",
    "first and last name",
];
/// Words that ask a candidate to sign by their own name.
const TYPE_NAME: [&str; 8] = [
    "enter your full name",
    "enter your full legal",
    "type your full name",
    "typing your full name",
    "typing your full legal",
    "typing your first and last names",
    "typing my full first and last name",
    "applicant s electronic signature",
];
const FIRST_NAME: [&str; 6] = [
    "first name",
    "given name",
    "given name s",
    "forename",
    "legal first name",
    "first",
];
const LAST_NAME: [&str; 5] = [
    "last name",
    "surname",
    "family name",
    "legal last name",
    "last",
];
const PART_OF_DATE: [&str; 4] = ["date", "month", "day", "year"];
const EMPLOYMENT_OF_THE_PAST: [&str; 10] = [
    "current",
    "employment",
    "former",
    "last",
    "most",
    "or",
    "past",
    "previous",
    "prior",
    "recent",
];
const RELATIONS: [&str; 8] = [
    "guardian", "kin", "parent", "parents", "referral", "referrer", "relative", "spouse",
];
const ROLES: [&str; 6] = [
    "company",
    "employer",
    "landlord",
    "manager",
    "recruiter",
    "supervisor",
];
const WHICH_ONE: [&str; 9] = [
    "current", "direct", "former", "last", "most", "or", "previous", "recent", "your",
];
pub(super) const COUNTRY: [&str; 6] = [
    "country",
    "country region",
    "country of residence",
    "current country",
    "which country do you live in",
    "country territory",
];
pub(super) const REGION: [&str; 8] = [
    "state",
    "province",
    "region",
    "state province",
    "state region",
    "county",
    "state or province",
    "state province region",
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
    /// The words of the label ask for it, or the help text under a label that states something does. A
    /// disability form can ask for the name alone, and its heading or the page's own name for the field says
    /// that this is the signature.
    fn of(key: &FieldKey, field: &Field, label: &Said) -> Option<Self> {
        if is_private(label) {
            return None;
        }
        let is_own = Part::of(key).is_none() && !is_about_another(key);
        if field.dates_signature || label.is_any(&DATE_SIGNED) {
            return is_own.then_some(Self::Date);
        }
        if is_part_of_date(field) {
            return None;
        }
        let help = Said::new(&field.about);
        let heading = Said::new(&format!("{} {}", key.section, key.within));
        let is_signed_there = is_own && (field.signs || heading.has("disability"));
        let is_line = label.is_any(&SIGNATURE)
            || label.has_any(&TYPE_NAME)
            || is_signed_there && label.is_any(&FULL_NAME);
        let line = match is_line {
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
        let label = question_of(key);
        if field.control == Control::File {
            return self.file(field, &label);
        }
        let asked = match is_part_of_date(field) {
            true => Said::new(&field.within),
            false => label.saying(&Said::new(&self.company), "this company"),
        };
        let line = ToSign::of(key, field, &asked);
        if let Some(signed) = line.and_then(|line| self.signed(field, line)) {
            return signed;
        }
        let asking = self.asking(key, field, options);
        if let Some(answer) = self.told(&asking) {
            if let Some(taken) = taken(field, options, answer) {
                return Decision::Fill(taken, Source::Candidate);
            }
            let say = match answer.to_lowercase().as_str() {
                "yes" => Answer::Say(answer.clone(), Want::Yes),
                "no" => Answer::Say(answer.clone(), Want::No),
                _ if asks_place(&Said::new(&self.asked(key, field))) => {
                    self.said_place(field, answer)
                }
                _ => Answer::Say(answer.clone(), Want::Named(answer.clone())),
            };
            if let Some(fill) = fitted(field, options, say) {
                return Decision::Fill(fill, Source::Candidate);
            }
            return match asking.options.is_empty() {
                true => missing(field),
                false => Decision::AskCandidate,
            };
        }
        if let Some(permit) = self.permit(field, &label, options) {
            return permit;
        }
        if let Some(offer) = self.offer(field, &label, options) {
            return offer;
        }
        if field.control == Control::Checkbox {
            let goes_on = self.head(key).map(|head| Span::of(head).is_open);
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
        if Part::of(key).is_none()
            && let Some(agreed) = agreed(field, &asked, options)
        {
            return agreed;
        }
        if is_private(&asked) {
            let is_own = !field.is_of_another && !is_about_another(key);
            return match is_own && once::asks_nationality(&asked) {
                true => self.nationality(field, options),
                false => missing(field),
            };
        }
        if line.is_none() && is_about_high_school(key) && !takes_yes_or_no(options) {
            return self.high_school(field, &label, options);
        }
        let is_own_terms = asked.has_any(&PAY) || asks_notice_period(&asked);
        let known = match Part::of(key) {
            Some(_) if !is_own_terms => self
                .head(key)
                .and_then(|head| self.entry(head, field, &label, options)),
            None if field.is_of_another || is_about_another(key) => None,
            _ => {
                let has_city = self
                    .place
                    .as_ref()
                    .is_some_and(|place| place.city.is_some());
                let known = self.known(field, &asked, options);
                known.or_else(|| (!has_city && asks_home(&label)).then(|| missing(field)))
            }
        };
        match known.unwrap_or(Decision::AskModel) {
            Decision::AskModel if line.is_some() => missing(field),
            known => known,
        }
    }

    pub fn own_contacts(&self) -> OwnContacts {
        let (facts, about) = (&self.facts, &self.about);
        let all = |saved: &String, on_resume: &Option<String>| {
            let all = [saved].into_iter().chain(on_resume);
            all.cloned().collect()
        };
        OwnContacts {
            phones: all(&facts.phone, &about.phone),
            emails: all(&facts.email, &about.email),
            street: facts.street.clone(),
            postal_code: facts.postal_code.clone(),
        }
    }

    fn address_in_1_line(&self, street: &str) -> Option<String> {
        let facts = &self.facts;
        if facts.city.is_empty() || facts.postal_code.is_empty() {
            return None;
        }
        let code = format!("{} {}", facts.region, facts.postal_code);
        let country = self.home_country().filter(|_| !street.is_empty());
        let country = country.map_or("", |country| country.name);
        let lines = [street, &facts.city, code.trim(), country];
        let lines: Vec<&str> = lines.into_iter().filter(|line| !line.is_empty()).collect();
        Some(lines.join(", "))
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
        let is_whole = !self.facts.first_name.is_empty() && !self.facts.last_name.is_empty();
        let text = match (self.full_name().filter(|_| is_whole), is_dated) {
            (Some(name), true) => format!("{name}, {day}"),
            (Some(name), false) => name,
            (None, _) => return Some(Decision::NeedsName),
        };
        Some(Decision::Fill(Fill::Text(text), Source::Applicant))
    }

    /// The words of a question, with the date, the person or the entry of the resume that it is about.
    pub fn asked(&self, key: &FieldKey, field: &Field) -> String {
        let group = Said::new(&field.within);
        let is_part = is_part_of_date(field) && group != Said::new(&field.label);
        let is_span = is_part && group.is_any(&["from", "to"]);
        let is_unknown = self.head(key).is_none() && (is_span || Part::of(key).is_some());
        let under =
            |heading: &str| format!("{}: {}", heading.trim().trim_end_matches(':'), field.label);
        let heading = format!("{} {}", key.section, key.within);
        let is_of_another =
            is_about_another(key) || field.is_of_another && !Said::new(&heading).key().is_empty();
        let label = if is_part && !is_unknown && !is_of_another {
            under(&field.within)
        } else if is_unknown
            || is_of_another
            || is_about_high_school(key) && !names_high_school(&field.label)
        {
            under(&heading)
        } else {
            field.label.clone()
        };
        match self.head(key) {
            Some(head) => format!("{label} ({head})"),
            None => label,
        }
    }

    /// What the candidate said of an offer of this kind. A required box is a consent, and no offer.
    fn offer(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
        let is_choice = takes_yes_or_no(options);
        let is_box = field.control == Control::Checkbox && !field.required;
        let is_unread_menu = field.control == Control::Combobox && options.is_empty();
        let (asked, names) = OFFERS.iter().find(|(_, names)| label.has_any(names))?;
        if !(is_choice || is_box || is_unread_menu)
            || label.has_any(&HAS_SKILL)
            || !label.has_any(&MAY) && !label.is_any(names)
        {
            return None;
        }
        if label.has_any(&REFUSES) {
            return Some(Decision::AskCandidate);
        }
        let own = once::once(asked, &YES_NO);
        let given = self.told(&own);
        let fill = match given.map(String::as_str) {
            Some("Yes") => fitted(field, options, Answer::Say("Yes".to_owned(), Want::Yes)),
            Some("No") => fitted(field, options, Answer::Say("No".to_owned(), Want::No)),
            _ => None,
        };
        Some(match fill {
            Some(fill) => Decision::Fill(fill, Source::Candidate),
            None => Decision::AskOnce(vec![own]),
        })
    }

    /// The candidate's own answer to a question, as they gave it.
    pub fn told(&self, asking: &Asking) -> Option<&String> {
        let mut asked = self.learned.iter();
        asked.find(|one| one.is_asked_by(asking))?.answer.as_ref()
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
        if !label.is_only(&DATE) {
            return None;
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

    /// What the resume says of a high school, and of no other school.
    fn high_school(&self, field: &Field, label: &Said, options: &[String]) -> Decision {
        let is_10th = label.has("10th");
        let mut heads = self.about.degrees.iter();
        let head = heads.find(|head| {
            Level::of(head) == Some(Level::School) && Said::new(head).has("10th") == is_10th
        });
        let Some(head) = head else {
            return missing(field);
        };
        let rest = HIGH_SCHOOL.iter().fold(label.clone(), |rest, name| {
            rest.saying(&Said::new(name), "")
        });
        let entry = self.entry(head, field, &rest, options);
        entry.unwrap_or(Decision::AskModel)
    }

    fn referred(&self, field: &Field, label: &Said, options: &[String]) -> Decision {
        let is_employee = label.has("employee") || !label.has_any(&["agency", "recruiter"]);
        let referrer = self.referrer.as_ref().filter(|_| is_employee);
        let asks_email = field.kind == "email" || label.has_any(&["email", "e mail"]);
        let asks_phone = field.kind == "tel" || label.has_any(&["phone", "mobile"]);
        let asks_contact = asks_email || asks_phone;
        let asks_name = label.has_any(&["name", "who", "whom"]);
        let asks_whether = !matches!(field.control, Control::Text | Control::LongText)
            || label.has_any(&["were you", "are you", "have you", "did you"]);
        let is_listed = Want::Yes.among(options).is_some();
        let say = match referrer {
            None if asks_contact && !asks_name => return missing_referrer(field),
            None if asks_whether => Answer::Say("No".to_owned(), Want::No),
            None if field.required => Answer::Say("N/A".to_owned(), Want::No),
            None => return Decision::Leave,
            Some(_) if is_listed => Answer::Say("Yes".to_owned(), Want::Yes),
            Some(Referrer { name, contact, .. }) => {
                let is_email = contact.contains('@');
                let fits = !contact.is_empty() && (if is_email { asks_email } else { asks_phone });
                let text = match fits {
                    true if asks_name => format!("{name}, {contact}"),
                    true => contact.clone(),
                    false if asks_contact && !asks_name => return missing_referrer(field),
                    false if label.is_yes_or_no() => format!("Yes, {name}"),
                    false => name.clone(),
                };
                Answer::Say(text, Want::Named(name.clone()))
            }
        };
        match fitted(field, options, say) {
            Some(fill) => Decision::Fill(fill, Source::Referral),
            None => missing_referrer(field),
        }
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
        let is_pay_and_notice = asks_notice_period(label)
            && label.has_any(&["current expected", "current and expected"]);
        if label.has_any(&PAY) || is_pay_and_notice {
            return self.pay(field, label, options);
        }
        if label.has_any(&["when is your last", "what will be your official last"]) {
            let last = match facts.notice.as_ref() {
                None => return Some(ask_once_if_required(field, once::notice())),
                Some(Notice::Serving { last_day }) => day(last_day.as_ref()?)?,
                Some(_) => return None,
            };
            return give(Answer::Day(last), Source::Applicant);
        }
        if asks_notice_period(label) {
            return Some(match self.days_left() {
                None => ask_once_if_required(field, once::notice()),
                Some(days) => self.notice(field, options, days),
            });
        }
        if label.has_any(&START) && options.iter().any(|option| is_year(option)) {
            return Some(missing(field));
        }
        if label.has_any(&START) && !label.has_any(&["month", "year"]) {
            return Some(match self.days_left() {
                None => ask_once_if_required(field, once::notice()),
                Some(days) => {
                    let start = later(self.today, days);
                    let day = fitted(field, options, Answer::Day(start));
                    match day.filter(|_| label.unit().is_none()) {
                        Some(fill) => Decision::Fill(fill, Source::Applicant),
                        None if is_choice || label.unit().is_some() => {
                            self.notice(field, options, days)
                        }
                        None => Decision::AskModel,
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
        if asks_referral(label) {
            return Some(self.referred(field, label, options));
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
        if asks_own_ai(label) {
            return yes_or_no(false, Source::Rule);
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
                "for us",
                "with us",
                "by us",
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
        if takes_yes_or_no(options) {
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
            if is_flexible && !label.has_any(SKILL) || is_threshold(label) {
                return yes_or_no(true, Source::Rule);
            }
        }
        if options.len() <= 2 && is_choice && label.has_any(&CONSENT) && !label.has("sponsorship") {
            if options.iter().any(|option| asks_permit(&Said::new(option))) {
                return Some(missing(field));
            }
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
                    let name = self.home_country().map(|country| country.name.to_owned());
                    match (name, self.dial_code()) {
                        (Some(name), Some(code)) => {
                            let want = Want::PhoneCode(code, self.home_country());
                            Decision::Fill(Fill::Search(name, want), Source::Applicant)
                        }
                        _ => missing(field),
                    }
                }
                None => missing(field),
            });
        }
        match Contact::of(label) {
            Some(Contact::Email) => return fact(own(&facts.email)),
            Some(Contact::Phone) => {
                let national = self.national_phone().filter(|_| self.has_code_apart);
                return fact(national.or(own(&facts.phone)));
            }
            Some(Contact::Street) => return fact(own(&facts.street)),
            Some(Contact::PostalCode) => return fact(own(&facts.postal_code)),
            Some(Contact::WholeAddress) if !is_typed_list(field) => {
                let street = own(&facts.street);
                return fact(street.and_then(|street| self.address_in_1_line(&street)));
            }
            Some(Contact::CityAndPostalCode) => return fact(self.address_in_1_line("")),
            _ => {}
        }
        if label.count() > 7 || label.is_yes_or_no() {
            return None;
        }
        if label.is_any(&FIRST_NAME) {
            return fact(own(&facts.first_name));
        }
        if label.is_any(&LAST_NAME) {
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
        if label.asks_for(&["preferred name", "preferred first name", "nickname"]) {
            return fact(own(&facts.preferred_name).or(own(&facts.first_name)));
        }
        if label.is_any(&FULL_NAME) {
            return fact(self.full_name());
        }
        if label.asks_for(&["phone extension", "phone number extension"]) {
            return Some(Decision::Leave);
        }
        if label.asks_for(&["phone device type", "phone type", "phone number type"]) {
            let mobile = Want::FirstOf(&["mobile", "cell", "cellular"]);
            return give(Answer::Say("Mobile".to_owned(), mobile), Source::Rule);
        }
        if label.asks_for(&["linkedin"]) {
            return fact(own(&facts.linkedin));
        }
        if label.asks_for(&["github"]) {
            return fact(own(&facts.github));
        }
        if label.asks_for(&["website", "portfolio", "personal site", "blog"]) {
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
        self.location(field, label, options)
    }

    fn location(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
        let place = self.place.as_ref();
        let give = |text: Option<&String>, want: Option<Want>| {
            let Some((text, want)) = text.zip(want) else {
                return Some(missing(field));
            };
            let fill = fitted(field, options, Answer::Say(text.clone(), want));
            Some(fill.map_or(missing(field), |fill| Decision::Fill(fill, self.place_from)))
        };
        let country = place.map(|place| place.country);
        if label.is_any(&COUNTRY) {
            let name = country.map(|country| country.name.to_owned());
            return give(name.as_ref(), country.map(Want::Country));
        }
        let region = place.and_then(|place| place.region.as_ref());
        if label.is_any(&REGION) {
            return give(region, region.cloned().map(Want::Named));
        }
        if !asks_place(label) {
            return None;
        }
        let place = place?;
        if asks_city(label) && place.city.is_none() {
            return Some(missing(field));
        }
        let names = self.places.names(place);
        let country = place.country.name;
        let text = match place.city.as_ref().or(region) {
            _ if is_typed_list(field) => names.typed.clone(),
            None => country.to_owned(),
            Some(city) => {
                let is_city = label.has_any(&["city", "town"])
                    && label.count() <= 3
                    && !label.has("location");
                match is_city {
                    true => city.clone(),
                    false => format!("{city}, {country}"),
                }
            }
        };
        give(Some(&text), Some(Want::Place(names)))
    }

    /// The place that the candidate gave to an earlier form, such as "Austin, TX". A list of cities finds
    /// it by its name alone.
    fn said_place(&self, field: &Field, answer: &str) -> Answer {
        let names = self.places.answered(answer, self.place.as_ref());
        let text = match is_typed_list(field) {
            true => names.typed.clone(),
            false => answer.to_owned(),
        };
        Answer::Say(text, Want::Place(names))
    }

    fn question(&self, label: &str) -> (String, String) {
        let said = Said::new(label);
        let asks_where = asks_home(&said) || said.is_any(&COUNTRY) || said.is_any(&REGION);
        let (link, about) = if let Some(place) = self.place.as_ref().filter(|_| asks_where) {
            let parts = [place.city.as_deref(), place.region.as_deref()];
            let parts = parts.into_iter().flatten().chain([place.country.name]);
            let mut parts: Vec<&str> = parts.collect();
            parts.dedup();
            ("in", parts.join(", "))
        } else if asks_where && self.places.is_unclear(&self.job_text) {
            ("in", self.job_text.clone())
        } else if asks_permit(&said) && countries_named(&said, label).is_empty() {
            match self.job_in {
                Some(country) => ("in", country.name.to_owned()),
                None => ("at", self.company.clone()),
            }
        } else if said.is_any(&BARE_DATE) {
            ("at", self.company.clone())
        } else {
            return (said.key().to_owned(), label.to_owned());
        };
        only_for(label, link, &about)
    }

    /// What a field asks the candidate. The second field of a page with the same words is a question of
    /// its own.
    pub fn asking(&self, key: &FieldKey, field: &Field, options: &[String]) -> Asking {
        let asked = self.asked(key, field);
        let (words, label) = match field.is_of_another {
            true => only_for(&asked, "at", &self.company),
            false => self.question(&asked),
        };
        let nth = match self.head(key) {
            Some(_) => 0,
            None if asked == field.label => field.twins,
            None => u32::try_from(key.nth).unwrap_or(u32::MAX),
        };
        let options = match field.control {
            Control::Checkbox => YES_NO.map(str::to_owned).to_vec(),
            _ => options.to_vec(),
        };
        Asking {
            kind: match (options.is_empty(), field.multiple) {
                (false, true) => Kind::Choices,
                (false, false) => Kind::Choice,
                _ => serde_json::from_value(field.kind.as_str().into()).unwrap_or(Kind::Text),
            },
            label: match nth {
                0 => label,
                _ => format!("{label} ({})", nth + 1),
            },
            nth,
            words,
            options,
        }
    }

    /// What the candidate said of their right to work. A question that asks for more than that goes to a
    /// model, and only once the candidate told the right in each country that it asks about.
    fn permit(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
        if !asks_permit(label) {
            return None;
        }
        let Some(permit) = Permit::asked_in(label) else {
            return Some(missing(field));
        };
        let say = |yes: bool| match (field.control, yes) {
            (Control::Checkbox, false) => None,
            (_, true) => fitted(field, options, Answer::Say("Yes".to_owned(), Want::Yes)),
            (_, false) => fitted(field, options, Answer::Say("No".to_owned(), Want::No)),
        };
        let countries = self.countries_asked(label, &field.label);
        let mut rights = Vec::new();
        for country in &countries {
            match self.right_in(country) {
                Some(right) => rights.push(right),
                None if countries.len() == 1 && say(true).is_some() => {
                    return Some(ask_once_if_required(field, once::right_to_work(country)));
                }
                None => return Some(missing(field)),
            }
        }
        let yes = match rights[..] {
            [] => return Some(missing(field)),
            [right] => permit.is_so(right),
            _ => None,
        };
        Some(match yes {
            Some(yes) => say(yes).map_or(missing(field), |fill| {
                Decision::Fill(fill, Source::Applicant)
            }),
            None if field.control == Control::Checkbox => missing(field),
            None => Decision::AskModel,
        })
    }

    fn right_in(&self, country: &Country) -> Option<RightToWork> {
        let mut rights = self.facts.work_rights.iter();
        rights.find(|right| right.country == country.code)?.right
    }

    fn countries_asked(&self, label: &Said, written: &str) -> Vec<&'static Country> {
        let named = countries_named(label, written);
        if !named.is_empty() {
            return named;
        }
        let country = match label.has_any(&WHERE_THE_CANDIDATE_LIVES) {
            true => self.home_country(),
            false => self.job_in,
        };
        country.into_iter().collect()
    }

    fn nationality(&self, field: &Field, options: &[String]) -> Decision {
        let own = once::nationality();
        let Some(told) = self.told(&own) else {
            return match options.is_empty() {
                true => ask_once_if_required(field, own),
                false => missing(field),
            };
        };
        let say = Answer::Say(told.clone(), Want::Named(told.clone()));
        fitted(field, options, say).map_or(missing(field), |fill| {
            Decision::Fill(fill, Source::Candidate)
        })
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
        let unit = notice_unit(field);
        let is_bare = label.unit() == Some(1) && self.notice_date(&label, days).is_none();
        let text = match field.kind.as_str() {
            "number" => {
                let unit = unit.unwrap_or(1);
                if !days.is_multiple_of(unit) {
                    return missing(field);
                }
                (days / unit).to_string()
            }
            _ if is_bare => days.to_string(),
            _ => self.notice_said(field, &label, days),
        };
        let at_once = Want::FirstOf(&["immediate", "immediately", "available now", "none"]);
        let want = match days {
            0 if at_once.among(options).is_some() => at_once,
            _ => Want::Days(days, unit.unwrap_or(1)),
        };
        match fitted(field, options, Answer::Say(text, want)) {
            Some(fill) => Decision::Fill(fill, Source::Applicant),
            None => Decision::AskModel,
        }
    }

    /// The notice in words, with the date that a question asks for beside it.
    fn notice_said(&self, field: &Field, label: &Said, days: u32) -> String {
        if days == 0 {
            return "Available immediately".to_owned();
        }
        let notice = match notice_unit(field) {
            Some(7) => in_parts(days, 7, "week"),
            Some(30) => in_parts(days, 30, "month"),
            _ => counted(days, "day"),
        };
        match self.notice_date(label, days) {
            Some(date) => format!("{notice}. {date}"),
            None => notice,
        }
    }

    fn notice_date(&self, label: &Said, days: u32) -> Option<String> {
        if days == 0 {
            return None;
        }
        let name = match &self.facts.notice {
            Some(Notice::Serving { .. }) if label.has("last working day") => "Last working day",
            _ if label.has_any(&START) && asks_notice_period(label) => "Earliest start date",
            _ => return None,
        };
        let [year, month, day] = later(self.today, days);
        Some(format!("{name}: {day} {} {year}", month_name(month)))
    }

    fn pay(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
        let [is_current, is_wanted] = asks_current_and_expected_pay(label);
        let current = self.facts.current_pay.as_ref();
        let current = current.map(|pay| (pay.amount, pay.currency.clone()));
        let examples = self.currencies_in(&format!("{} {}", field.label, field.format));
        let named = match (&examples[..], &self.currencies_in(&options.join(" "))[..]) {
            ([one], _) | ([], [one]) => Some(*one),
            _ => None,
        };
        let asks_part =
            label.has("variable pay") && !label.has_any(&["ctc", "fixed and variable pay"]);
        if asks_part
            || label.is_yes_or_no()
            || takes_yes_or_no(options)
            || label.has_any(&["hourly", "per hour", "daily", "per day", "day rate"])
            || !is_current && !is_wanted
        {
            let mut saved = current.iter().chain(&self.floor);
            let is_other = saved.any(|(_, own)| named.is_some_and(|named| named != own));
            return is_other.then(|| missing(field));
        }
        let has_digits = |option: &String| option.contains(|c: char| c.is_ascii_digit());
        let is_exact = field.kind == "number" || options.iter().any(has_digits);
        let in_lakhs =
            label.has_any(&["lpa", "lakh", "lakhs", "lacs"]) || field.format.contains("LPA");
        let is_bare = is_exact || in_lakhs || label.has("numbers only");
        let is_local = is_bare || label.has("local currency") && !label.has("your local currency");
        let counts_in = named
            .or(in_lakhs.then_some("INR"))
            .or(self.local_currency().filter(|_| is_local));

        let asks_notice = asks_notice_period(label);
        let facts = [is_current, is_wanted, asks_notice];
        let is_in_parts = facts.into_iter().filter(|is_asked| *is_asked).count() > 1;
        if is_in_parts && (is_exact || examples.len() > 1) {
            return Some(missing(field));
        }
        let is_monthly = label.has_any(&["monthly", "per month", "a month"]);
        let is_yearly = label.has_any(&["annually", "annual", "yearly", "per year", "a year"]);
        let takes_both = is_monthly && is_yearly && !in_lakhs;
        if takes_both && is_bare {
            return Some(missing(field));
        }
        let mut unknown = Vec::new();
        let days = self.days_left().filter(|_| asks_notice);
        let notice = days.map(|days| self.notice_said(field, label, days));
        let mut pays = Vec::new();
        for (pay, is_asked, saved, own) in [
            (Pay::Current, is_current, current, self.home_currency()),
            (
                Pay::Expected,
                is_wanted,
                self.floor.clone(),
                self.local_currency(),
            ),
        ] {
            if !is_asked {
                continue;
            }
            let is_fit = |(_, own): &(u32, String)| counts_in.is_none_or(|asked| asked == own);
            if let Some((yearly, currency)) = saved.filter(is_fit) {
                pays.push((pay, yearly, currency));
                continue;
            }
            if counts_in.is_none() && !options.is_empty() {
                return None;
            }
            let Some(currency) = counts_in.or(own) else {
                return Some(missing(field));
            };
            match self.pay_in(pay, currency) {
                Some(yearly) => pays.push((pay, yearly, currency.to_owned())),
                None => unknown.push(once::yearly_pay(pay, currency)),
            }
        }
        if asks_notice && days.is_none() {
            unknown.push(once::notice());
        }
        if !unknown.is_empty() {
            return Some(match field.required {
                true => Decision::AskOnce(unknown),
                false => Decision::Leave,
            });
        }
        let written = pays.into_iter().map(|(pay, yearly, currency)| {
            let amount = yearly / if is_monthly && !is_yearly { 12 } else { 1 };
            let text = match in_lakhs {
                true => tenths(amount / 10_000),
                false if is_bare => amount.to_string(),
                false if takes_both => format!("{currency} {} a year", grouped(amount)),
                false => format!("{currency} {}", grouped(amount)),
            };
            let unit = if in_lakhs { 100_000.0 } else { 1.0 };
            (pay.name(), text, f64::from(amount) / unit)
        });
        let say = match (&written.collect::<Vec<_>>()[..], notice) {
            ([(_, text, amount)], None) => Answer::Say(text.clone(), Want::Number(*amount)),
            (written, notice) => {
                let pays = written
                    .iter()
                    .map(|(name, text, _)| format!("{name}: {text}"));
                let notice = notice.map(|notice| format!("Notice period: {notice}"));
                let all = pays.chain(notice).collect::<Vec<_>>().join(". ");
                Answer::Say(all.clone(), Want::Named(all))
            }
        };
        let source = match is_current {
            true => Source::Applicant,
            false => Source::Search,
        };
        let fill = fitted(field, options, say);
        Some(fill.map_or(Decision::AskModel, |fill| Decision::Fill(fill, source)))
    }

    fn local_currency(&self) -> Option<&'static str> {
        self.place.as_ref().map(|place| place.country.currency)
    }

    fn home_currency(&self) -> Option<&'static str> {
        self.home_country().map(|country| country.currency)
    }

    fn pay_in(&self, pay: Pay, currency: &str) -> Option<u32> {
        once::amount(self.told(&once::yearly_pay(pay, currency))?, currency)
    }

    fn expected_pay(&self) -> Option<(u32, String)> {
        let local = || {
            let currency = self.local_currency()?;
            Some((self.pay_in(Pay::Expected, currency)?, currency.to_owned()))
        };
        self.floor.clone().or_else(local)
    }

    /// The currencies that a text names. A question for 1 amount that names several gives examples.
    fn currencies_in(&self, text: &str) -> Vec<&'static str> {
        let words = text.split(|c: char| !c.is_alphanumeric());
        let mut named: Vec<&'static str> = words
            .filter(|word| !NOT_MONEY.contains(word))
            .filter_map(|word| COUNTRIES.iter().find(|one| one.currency == word))
            .map(|country| country.currency)
            .collect();
        if named.is_empty() {
            let said = Said::new(text);
            let is_us = text.contains("US$") || said.has_any(&["us dollar", "us dollars"]);
            let local = self.local_currency().filter(|_| !is_us);
            let calls = |name: &str| match name.is_ascii() && name != "$" {
                true => said.has(name),
                false => text.contains(name),
            };
            for (code, names) in MONEY {
                if names.into_iter().any(calls) {
                    let own = local.filter(|own| code == "USD" && OTHER_DOLLARS.contains(own));
                    named.push(own.unwrap_or(code));
                }
            }
        }
        named.sort_unstable();
        named.dedup();
        named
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

    fn home_country(&self) -> Option<&'static Country> {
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
        let want = Want::PhoneCode(format!("+{code}"), self.home_country());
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
        if let Some((amount, currency)) = self.expected_pay() {
            sheet.push(format!(
                "Expected pay a year: {currency} {}",
                grouped(amount)
            ));
        }
        if let Some(place) = &self.place {
            let city = place.city.as_deref().unwrap_or_default();
            sheet.push(format!("Location: {city}, {}", place.country.name));
        }
        sheet.push(match &self.referrer {
            Some(referrer) => format!("Referred to this job by: {}", referrer.name),
            None => "Referred to this job by: nobody".to_owned(),
        });
        sheet.join("\n")
    }
}

fn countries_in(label: &Said) -> Vec<&'static Country> {
    let is_us = label.has_any(&["the us", "the u s", "usa", "in us"]);
    let names = |country: &&Country| match country.code {
        "US" if is_us => true,
        "GB" if label.has("the uk") => true,
        _ => label.has(Said::new(country.name).key()),
    };
    COUNTRIES.iter().filter(names).collect()
}

/// The countries that a question asks about by name. Of several, those in brackets are examples.
fn countries_named(label: &Said, written: &str) -> Vec<&'static Country> {
    let mut named = countries_in(label);
    if named.len() > 1 {
        let outside = countries_in(&Said::new(&out_of_brackets(written)));
        named.retain(|one| outside.iter().any(|other| other.code == one.code));
    }
    named
}

fn out_of_brackets(text: &str) -> String {
    let parts = text.split('(').enumerate();
    let outside = parts.map(|(at, part)| match at {
        0 => part,
        _ => part.split_once(')').map_or("", |(_, after)| after),
    });
    outside.collect()
}

/// Whether a question asks if the candidate is able to work in a country, and not in an office.
fn is_able(label: &Said) -> bool {
    countries_in(label).into_iter().any(|country| {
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

/// The options that the candidate took by their exact words, or `None` when they said something else.
/// An answer of several options has each on a line.
fn taken(field: &Field, options: &[String], answer: &str) -> Option<Fill> {
    let said: Vec<&str> = match field.multiple {
        true => answer.lines().collect(),
        false => vec![answer],
    };
    let mut taken = options.to_vec();
    taken.retain(|option| said.contains(&option.as_str()));
    (taken.len() == said.len()).then_some(Fill::Pick(taken))
}

/// Whether a field asks for a city, so that a country or a region is no answer to it.
pub(super) fn asks_city(label: &Said) -> bool {
    label.is_any(&[
        "city",
        "town",
        "current city",
        "city of residence",
        "location city",
        "city state",
        "city and country",
        "city country",
        "city state country",
        "city and state",
    ])
}

pub(super) fn is_second_line_of_address(label: &Said) -> bool {
    label.is_any(&["street address line 2", "address line 2"])
}

/// Whether a field asks for the place of the job, or where the candidate is.
fn asks_place(label: &Said) -> bool {
    asks_city(label)
        || label.is_any(&["location", "current location", "your location"])
        || label.has_any(&[
            "where are you located",
            "where are you based",
            "where do you live",
            "where are you currently",
            "currently located",
            "currently based",
        ])
}

/// Whether a question is about where the candidate lives or works, in any words. Only the candidate knows it when the app
/// has no city.
fn asks_home(label: &Said) -> bool {
    asks_place(label)
        || label.has_any(&[
            "your location",
            "current location",
            "location will you",
            "location and timezone",
            "what city",
            "which city",
            "city do you",
            "do you live",
            "do you reside",
            "do you currently live",
            "do you currently reside",
        ])
}

/// Whether the options of a field show only for what someone types in it.
fn is_typed_list(field: &Field) -> bool {
    matches!(
        field.control,
        Control::Combobox | Control::Prompt | Control::Typeahead
    )
}

/// Whether a question asks how long the candidate's notice is. A privacy notice is none.
fn asks_notice_period(label: &Said) -> bool {
    label.is("notice")
        || label.has("notice") && label.has("current employer")
        || label.has_any(&[
            "notice period",
            "notice periods",
            "how much notice",
            "days notice",
            "weeks notice",
            "month s notice",
            "months notice",
            "serving notice",
        ])
}

/// Whether a question asks if the candidate used AI to apply. An employer's own use of AI and the
/// candidate's work with it are other questions.
fn asks_own_ai(label: &Said) -> bool {
    label.has_any(&["ai", "chatgpt", "artificial intelligence", "llm", "llms"])
        && label.has_any(&[
            "did you use",
            "have you used",
            "you used",
            "did you utilize",
        ])
        && label.has_any(&[
            "this application",
            "your application",
            "job application",
            "application materials",
            "cover letter",
            "your answers",
            "your responses",
            "this form",
        ])
}

/// Whether a question asks for a level of skill or of experience, such as "5+ years of Kafka". The
/// answer that keeps the candidate in the running is the right one (`coding-agent/VALUES.md`, item 6).
pub(super) fn is_threshold(label: &Said) -> bool {
    label.has_any(&THRESHOLD) && !label.has_any(&VERIFIED) && !asks_permit(label)
}

fn only_for(question: &str, link: &str, about: &str) -> (String, String) {
    let [words, of] = [question, about].map(Said::new);
    let key = format!("{} {link} {}", words.key(), of.key());
    (key, format!("{question} ({about})"))
}

fn missing(field: &Field) -> Decision {
    match field.required {
        true => Decision::AskCandidate,
        false => Decision::Leave,
    }
}

fn ask_once_if_required(field: &Field, own: Asking) -> Decision {
    match field.required {
        true => Decision::AskOnce(vec![own]),
        false => Decision::Leave,
    }
}

fn missing_referrer(field: &Field) -> Decision {
    match field.required {
        true => Decision::AskModel,
        false => Decision::Leave,
    }
}

fn asks_referral(label: &Said) -> bool {
    let asks = label.has_any(&["referred", "referral", "referrer"])
        && !label.has_any(&["how did you hear", "hear about", "referred to as"]);
    asks || label.has("who referred you") && !label.has("how did you hear")
}

fn asks_current_and_expected_pay(label: &Said) -> [bool; 2] {
    let is_current = label.has_any(&["current", "present", "last drawn", "existing"]);
    let is_wanted = label.has_any(&[
        "expected",
        "expectation",
        "expectations",
        "desired",
        "target",
        "expect",
        "expecting",
        "looking for",
    ]) || !is_current
        && label.has_any(&["requirement", "requirements", "minimum", "require", "range"]);
    [is_current, is_wanted]
}

/// The consent that a required list asks for, and that states no fact of the candidate.
fn agreed(field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
    let offers = || OFFERS.iter().any(|(_, names)| label.has_any(names));
    let option = &options[agreement(label, options)?];
    (field.required && (options.len() == 1 || !offers())).then(|| {
        match asks_permit(&Said::new(option)) {
            true => missing(field),
            false => Decision::Fill(Fill::Pick(vec![option.clone()]), Source::Rule),
        }
    })
}

/// The option that agrees, in a list of 1 answer or of a yes and its refusal. A bare "Yes" agrees only
/// when the question asks for consent.
fn agreement(label: &Said, options: &[String]) -> Option<usize> {
    let refuses = |option: &String| Said::new(option).has_any(&REFUSAL);
    let refusal = || {
        let refusal = options.iter().position(refuses);
        refusal.or_else(|| Want::No.among(options))
    };
    let at = match options.len() {
        1 => return Some(0),
        2 if !label.has_any(&OF_THE_CANDIDATE) => 1 - refusal()?,
        _ => return None,
    };
    let option = Said::new(&options[at]);
    let agrees = option.has_any(&AGREEMENT) || option.is("yes") && label.has_any(&ASKS_CONSENT);
    agrees.then_some(at)
}

fn tick(field: &Field, label: &Said) -> Decision {
    if field.required {
        return Decision::Fill(Fill::Tick(true), Source::Rule);
    }
    match label.has_any(&["certify", "attest", "declare", "true and complete"]) {
        true => Decision::Fill(Fill::Tick(true), Source::Rule),
        false => Decision::Leave,
    }
}

/// Whether a field asks for the country code of a phone number alone.
pub(super) fn is_phone_code(field: &Field) -> bool {
    let label = Said::new(&field.label);
    let is_code = label.has("code") && label.has_any(&["country", "phone"]);
    is_code && label.is_only(&["code", "country", "phone", "region", "territory"])
}

pub(super) fn question_of(key: &FieldKey) -> Said {
    let is_example_or_dial_code = |word: &&str| {
        let code = word.strip_prefix('+').unwrap_or_default();
        word.contains('@') || !code.is_empty() && code.bytes().all(|c| c.is_ascii_digit())
    };
    let words = key.label.split_whitespace();
    let words: Vec<&str> = words
        .filter(|word| !is_example_or_dial_code(word))
        .collect();
    let (label, heading) = (Said::new(&words.join(" ")), Said::new(&key.section));
    let has_the_fields_before_as_on_breezy =
        label.starts("personal details full name") || label.starts("experience work history");
    let ends_with_heading =
        !heading.key().is_empty() && label.key().ends_with(&format!(" {}", heading.key()));
    match has_the_fields_before_as_on_breezy && ends_with_heading {
        true => heading,
        false => label,
    }
}

fn numbers_a_job(heading: &str) -> bool {
    let heading = Said::new(heading);
    let words: Vec<&str> = heading.each().collect();
    matches!(words[..], ["experience" | "employer", number] if number.parse::<usize>().is_ok())
}

/// Whether the heading and the label say that a field is about someone else than the candidate. A heading
/// such as "Referral" also stands over questions to the candidate, and "Manager" can be the title of the job.
pub(super) fn is_about_another(key: &FieldKey) -> bool {
    let heading = Said::new(&format!("{} {}", key.section, key.within));
    let is_role = |part: &String| {
        let part = Said::new(part);
        part.has_any(&ROLES) && part.without(&ROLES).is_only(&WHICH_ONE)
    };
    let label = Said::new(&key.label);
    let asks_who = Contact::of(&label).is_some()
        || [&FULL_NAME[..], &FIRST_NAME, &LAST_NAME, &PART_OF_DATE]
            .iter()
            .any(|names| label.is_any(names))
        || label.has_any(&["date of birth", "birth date", "dob"]);
    heading.count() <= LONGEST_HEADING
        && (heading.has_any(&[
            "reference",
            "references",
            "referee",
            "referees",
            "emergency",
        ]) || asks_who
            && (heading.has_any(&RELATIONS) || is_role(&key.section) || is_role(&key.within)))
}

/// Whether a field is about a high school, by its own words or by the heading over it.
fn is_about_high_school(key: &FieldKey) -> bool {
    let label = Said::new(&key.label);
    let heading = format!("{} {}", key.section, key.within);
    let is_heading = Said::new(&heading).count() <= LONGEST_HEADING;
    !label.is_yes_or_no()
        && !label.has("highest")
        && (names_high_school(&key.label) || is_heading && names_high_school(&heading))
}

fn names_high_school(text: &str) -> bool {
    Said::new(text).has_any(&HIGH_SCHOOL)
}

fn takes_yes_or_no(options: &[String]) -> bool {
    let mut wants = [Want::Yes, Want::No].into_iter();
    wants.all(|want| want.among(options).is_some())
}

/// The days in 1 of what a field counts a notice in. The month in "pay per month" counts no notice.
fn notice_unit(field: &Field) -> Option<u32> {
    let counts = |text: &str| {
        let of_pay = ["per month", "a month"].map(Said::new);
        let rest = of_pay
            .iter()
            .fold(Said::new(text), |rest, pay| rest.saying(pay, ""));
        rest.unit()
    };
    counts(&field.label).or_else(|| counts(&field.format))
}

/// So many days in a longer unit, with the days that are left over, such as "4 weeks and 2 days".
fn in_parts(days: u32, unit: u32, name: &str) -> String {
    match (days / unit, days % unit) {
        (0, _) => counted(days, "day"),
        (whole, 0) => counted(whole, name),
        (whole, rest) => format!("{} and {}", counted(whole, name), counted(rest, "day")),
    }
}

fn counted(count: u32, name: &str) -> String {
    match count {
        1 => format!("1 {name}"),
        _ => format!("{count} {name}s"),
    }
}

pub(super) fn dates_the_line_before(field: &Field, key: &FieldKey, before: &Field) -> bool {
    let is_date = |words: &str| Said::new(words).is_any(&["date"]);
    let is_group = is_date(&field.within);
    let is_bare = match is_group {
        true => is_part_of_date(field),
        false => field.within.is_empty() && is_date(&field.label),
    };
    let line = ToSign::of(key, before, &Said::new(&before.label));
    let is_line = before.within.is_empty() && matches!(line, Some(ToSign::Name { .. }));
    let is_next_part =
        before.dates_signature && before.within == field.within && !is_date(&field.label);
    is_bare && field.section == before.section && (is_line || is_next_part)
}

fn is_part_of_date(field: &Field) -> bool {
    let is_part = Said::new(&field.label).is_any(&PART_OF_DATE);
    is_part && !field.within.is_empty()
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
mod contact_test;
#[cfg(test)]
mod facts_test;
#[cfg(test)]
mod offer_test;
#[cfg(test)]
mod once_test;
#[cfg(test)]
mod pay_test;
#[cfg(test)]
mod referral_test;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apply::contact::mark_those_of_another;
    use std::collections::HashMap;

    use crate::applicant::WorkRight;
    use crate::apply::form::keyed;
    use crate::places::loaded;

    /// A candidate who said `right` of Germany, for a job in the country `job`.
    pub fn me(right: Option<RightToWork>, job: &str) -> Me {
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
            place_from: Source::Posting,
            job_in: country,
            job_text: String::new(),
            places: loaded(),
            floor: None,
            job_types: Vec::new(),
            learned: Vec::new(),
            company: "Kelpie Pay".to_owned(),
            applied_to: Vec::new(),
            referrer: None,
            today: [2026, 12, 25],
            resume: PathBuf::new(),
            has_code_apart: false,
            asked_on_earlier_pages: Vec::new(),
        }
    }

    pub fn field(label: &str, control: Control, required: bool) -> Field {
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
            signs: false,
            trap: false,
            error: None,
            refusal: None,
            about: String::new(),
            choices: Vec::new(),
            twins: 0,
            dates_signature: false,
            is_of_another: false,
        }
    }

    pub fn read_in_order(fields: Vec<Field>) -> Vec<(FieldKey, Field)> {
        let mut read: Vec<(FieldKey, Field)> = Vec::new();
        for mut field in fields {
            let key = keyed(&mut field, read.iter().map(|(key, one)| (key, one)));
            read.push((key, field));
        }
        let page = read.iter_mut().map(|(key, field)| (&*key, field));
        mark_those_of_another(page.collect(), &[]);
        read
    }

    pub fn key_of(field: &Field) -> FieldKey {
        FieldKey {
            section: field.section.clone(),
            within: field.within.clone(),
            label: field.label.clone(),
            nth: 0,
        }
    }

    fn owned(options: &[&str]) -> Vec<String> {
        options.iter().map(|&option| option.to_owned()).collect()
    }

    pub fn answered(asking: Asking, answer: &str) -> Question {
        Question {
            key: asking.words.clone(),
            asking,
            is_of_any_kind: false,
            answer: Some(answer.to_owned()),
        }
    }

    /// The question that a field asks `me`, with the answer that they gave.
    pub fn told(me: &Me, field: &Field, options: &[&str], answer: &str) -> Question {
        answered(me.asking(&key_of(field), field, &owned(options)), answer)
    }

    /// What `me` says to a field, as 1 word and the answer.
    pub fn says(me: &Me, field: &Field, options: &[&str]) -> String {
        says_at(me, &key_of(field), field, options)
    }

    pub fn says_at(me: &Me, key: &FieldKey, field: &Field, options: &[&str]) -> String {
        match me.decide(key, field, &owned(options)) {
            Decision::Fill(Fill::Pick(labels), _) => format!("picks {}", labels.join(", ")),
            Decision::Fill(Fill::Text(text), _) => format!("writes {text}"),
            Decision::Fill(Fill::Tick(on), _) => format!("ticks {on}"),
            Decision::Fill(fill, _) => format!("fills {fill:?}"),
            Decision::Leave => "leaves it".to_owned(),
            Decision::AskModel => "asks a model".to_owned(),
            Decision::AskCandidate => "asks the candidate".to_owned(),
            Decision::AskOnce(asked) => {
                let asked: Vec<String> = asked.into_iter().map(|one| one.label).collect();
                format!("asks once: {}", asked.join(" | "))
            }
            Decision::NeedsFile => "needs a file".to_owned(),
            Decision::NeedsName => "needs a name".to_owned(),
        }
    }

    /// Questions that the app's own question on the right to work answers.
    const PERMITS: [&str; 12] = [
        "Are you legally authorized to work in Germany?",
        "Are you able to legally work in Germany?",
        "Are you legally entitled to work in Germany?",
        "Are you able to work in Germany?",
        "Do you have the legal right to work here?",
        "Do you have authorization to work in this country?",
        "Can you give proof of your eligibility to work?",
        "Do you need a visa to work in Germany?",
        "Will you require visa support?",
        "Will you now or in the future require sponsorship?",
        "I confirm that I have a work permit",
        "I can work in Germany without sponsorship",
    ];
    const OTHERS: [&str; 7] = [
        "Are you comfortable with a role that has no visa sponsorship?",
        "Do you hold a valid residence permit?",
        "Are you willing to sort out your own visa?",
        "Which visa do you hold?",
        "What is your immigration status?",
        "What is your work authorization?",
        "I confirm that I am a U.S. person",
    ];

    fn asks_of(country: &str) -> String {
        format!("asks once: May you work in this country? ({country})")
    }

    #[test]
    fn no_rule_and_no_model_answers_a_permit_question_the_candidate_left_open() {
        for right in [None, Some(RightToWork::Unrestricted)] {
            let (job, country) = match right {
                None => ("DE", "Germany"),
                Some(_) => ("FR", "France"),
            };
            let me = me(right, job);
            let own = asks_of(country);
            let permits = PERMITS.map(|label| (label, own.as_str()));
            let others = OTHERS.map(|label| (label, "asks the candidate"));
            for (label, wanted) in permits.into_iter().chain(others) {
                if right.is_some() && label.contains("Germany") {
                    continue;
                }
                for (control, options) in [
                    (Control::Radio, &YES_NO[..]),
                    (Control::Text, &[]),
                    (Control::Checkbox, &[]),
                ] {
                    let asked = says(&me, &field(label, control, true), options);
                    assert_eq!(asked, wanted, "{label} {control:?} {job}");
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
        let radio = field(label, Control::Radio, true);
        let yes = told(&german, &radio, &YES_NO, "Yes");
        assert_eq!(yes.asking.label, format!("{label} (Germany)"));
        german.learned = vec![yes];
        let tick = field(label, Control::Checkbox, true);
        assert_eq!(says(&german, &radio, &YES_NO), "picks Yes");
        assert_eq!(says(&german, &tick, &[]), "ticks true");
        let french = Me {
            learned: german.learned,
            ..me(None, "FR")
        };
        assert_eq!(says(&french, &radio, &YES_NO), asks_of("France"));
        let named = "Are you authorized to work in Germany?";
        let (words, asked) = french.question(named);
        assert_eq!(words, "are you authorized to work in germany");
        assert_eq!(asked, named);
    }

    #[test]
    fn a_field_for_a_city_gets_a_city_and_never_a_country_or_a_region() {
        let label = "Location (City)";
        let list = field(label, Control::Combobox, true);
        let at = |city: Option<&str>, region: Option<&str>, job: &str| {
            let mut me = me(None, job);
            if let Some(place) = &mut me.place {
                place.city = city.map(str::to_owned);
                place.region = region.map(str::to_owned);
            }
            me
        };
        let pune = [
            "Pune, Pennsylvania, United States",
            "Pune, Maharashtra, India",
        ];
        let named = at(Some("Pune"), Some("Maharashtra"), "IN");
        assert_eq!(says(&named, &list, &pune), format!("picks {}", pune[1]));
        for (me, options) in [
            (
                at(None, None, "IN"),
                ["Indianapolis, Indiana, United States", "Indian Trail"],
            ),
            (
                at(None, None, "PL"),
                ["Poland, Ohio, United States", "Poland, Kiribati, Kiribati"],
            ),
            (
                at(None, Some("California"), "US"),
                ["California City, California", "California, Maryland"],
            ),
        ] {
            for control in [Control::Combobox, Control::Text] {
                let must = field(label, control, true);
                assert_eq!(says(&me, &must, &[]), "asks the candidate", "{options:?}");
                assert_eq!(says(&me, &must, &options), "asks the candidate");
                assert_eq!(says(&me, &field("City", control, false), &[]), "leaves it");
            }
        }
        let anywhere = field("Current location", Control::Text, true);
        assert_eq!(says(&at(None, None, "IN"), &anywhere, &[]), "writes India");
    }

    /// What Greenhouse's live list "Location (City)" offered for each text typed in it.
    const OFFERED: &str = include_str!("../../../../fixtures/apply/greenhouse-cities.tsv");

    #[test]
    fn a_list_gives_the_city_that_the_app_means_or_none() {
        let list = field("Location (City)", Control::Combobox, true);
        let offered: HashMap<&str, &str> = OFFERED
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect();
        let none = "asks the candidate";
        let wrong: Vec<String> = [
            ("Brooklyn, NY", "Brooklyn", none),
            (
                "Manisa, Turkey",
                "Manisa",
                "Magnesia ad Sipylum, Manisa, Turkey",
            ),
            (
                "(Hybrid) Mansfield, MA",
                "Mansfield",
                "Town of Mansfield, Massachusetts, United States",
            ),
            (
                "Mansfield, TX",
                "Mansfield",
                "Mansfield, Texas, United States",
            ),
            ("Mohali, IND", "Mohali", "SAS Nagar Mohali, Punjab, India"),
            (
                "Santa Clara; Sydney",
                "Santa Clara",
                "Santa Clara, California, United States",
            ),
            (
                "Santa Clara, Cuba",
                "Santa Clara",
                "Santa Clara, Villa Clara, Cuba",
            ),
            (
                "Buenos Aires",
                "Buenos Aires",
                "Buenos Aires, Autonomous City of Buenos Aires, Argentina",
            ),
            ("Berlin", "Berlin", "Berlin, Germany"),
            ("Warsaw, Poland", "Warsaw", "Warsaw, Mazowieckie, Poland"),
            (
                "Auckland",
                "Auckland",
                "Auckland, Auckland Region, New Zealand",
            ),
            (
                "Katowice, Poland",
                "Katowice",
                "Katowice, Silesian Voivodeship, Poland",
            ),
            (
                "Krakow, Poland",
                "Kraków",
                "Krakow, Lesser Poland Voivodeship, Poland",
            ),
            ("Copenhagen", "Copenhagen", "Copenhagen, Capital, Denmark"),
            ("Malmö, Sweden", "Malmö", "Malmo, Scania, Sweden"),
            ("Tallinn, Estonia", "Tallinn", "Tallinn, Harju, Estonia"),
            ("Zagreb, Croatia", "Zagreb", "Zagreb, Grad Zagreb, Croatia"),
            (
                "Belgrade, Serbia",
                "Belgrade",
                "Belgrade, Grad Beograd, Serbia",
            ),
            ("Taipei", "Taipei", "Taipei, Taipei City, Taiwan"),
            ("Hsinchu, Taiwan", "Hsinchu", "Hsinchu City, Taiwan"),
            (
                "Hong Kong",
                "Hong Kong",
                "Hong Kong, Central and Western, Hong Kong S.A.R.",
            ),
            ("Letterkenny, Ireland", "Letterkenny", none),
            ("Novi Sad, Serbia", "Novi Sad", none),
            (
                "Yokohama, Japan",
                "Yokohama",
                "Yokohama, Kanagawa Prefecture, Japan",
            ),
            ("Pune, India", "Pune", "Pune, Maharashtra, India"),
            (
                "New York, NY",
                "New York",
                "New York, New York, United States",
            ),
            ("Austin, TX", "Austin", "Austin, Texas, United States"),
            ("Austin, MN", "Austin", "Austin, Minnesota, United States"),
            (
                "San Jose, CA",
                "San Jose",
                "San Jose, California, United States",
            ),
            ("San José, Costa Rica", "San Jose", "San José, Costa Rica"),
            (
                "Cambridge, UK",
                "Cambridge",
                "Cambridge, England, United Kingdom",
            ),
            (
                "Cambridge, MA",
                "Cambridge",
                "Cambridge, Massachusetts, United States",
            ),
            ("Frankfurt", "Frankfurt", "Frankfurt, Hesse, Germany"),
            (
                "Cologne",
                "Cologne",
                "Cologne, North Rhine-Westphalia, Germany",
            ),
            ("Singapore", "Singapore", "Singapore"),
            ("Tokyo", "Tokyo", "Tokyo, Tokyo, Japan"),
            (
                "Washington, DC",
                "Washington",
                "Washington, District of Columbia, United States",
            ),
            (
                "Springfield, IL",
                "Springfield",
                "Springfield, Illinois, United States",
            ),
            ("Sofia, Bulgaria", "Sofia", "Sofia, Sofiya, Bulgaria"),
            ("São Paulo, Brazil", "São Paulo", "São Paulo, Brazil"),
            ("Kyiv, Ukraine", "Kyiv", "Kyiv, Ukraine"),
            (
                "Mexico City",
                "Mexico City",
                "Mexico City, Ciudad de México, Mexico",
            ),
            ("Bangalore", "Bengaluru", "Bengaluru, Karnataka, India"),
            ("Delhi, India", "Delhi", "Delhi, India"),
            ("London, UK", "London", "London, England, United Kingdom"),
        ]
        .into_iter()
        .filter_map(|(posting, typed, option)| {
            let me = Me {
                place: loaded().locate(posting),
                ..me(None, "")
            };
            let options: Vec<&str> = offered.get(typed)?.split(" | ").collect();
            let picks = match option == none {
                true => none.to_owned(),
                false => format!("picks {option}"),
            };
            let says = says(&me, &list, &options);
            (says != picks).then(|| format!("{posting}: {says}, not {option}"))
        })
        .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// What Lever's live list "Current location" offered for "Pune" (`fixtures/apply/lever-open-list.html`).
    const ON_LEVER: [&str; 4] = [
        "Pune, Maharashtra, IND",
        "Pune, Mahārāshtra, IND",
        "Pune, Phungyar, Kamjong, Manipur, IND",
        "Puna, Una, Himachal Pradesh, IND",
    ];

    #[test]
    fn r11_3_a_list_may_name_a_district_between_the_city_and_its_region() {
        let list = field("Current location", Control::Combobox, true);
        let [pune, _, in_manipur, puna] = ON_LEVER;
        let in_kangra = "Puna, Kangra, Himachal Pradesh, IND";
        for (city, region, options, picks) in [
            ("Puna", "Himachal Pradesh", &ON_LEVER[..], Some(puna)),
            ("Pune", "Maharashtra", &ON_LEVER[..], Some(pune)),
            ("Pune", "Manipur", &ON_LEVER[..], Some(in_manipur)),
            ("Puna", "Gujarat", &ON_LEVER[..], None),
            ("Una", "Himachal Pradesh", &ON_LEVER[..], None),
            ("Puna", "Himachal Pradesh", &[puna, puna], Some(puna)),
            ("Puna", "Himachal Pradesh", &[puna, in_kangra], None),
            ("Puna", "Himachal Pradesh", &[pune, "Puna, Una, IND"], None),
        ] {
            let mut me = me(None, "IN");
            if let Some(place) = &mut me.place {
                (place.city, place.region) = (Some(city.to_owned()), Some(region.to_owned()));
            }
            let wanted = picks.map_or("asks the candidate".to_owned(), |one| {
                format!("picks {one}")
            });
            assert_eq!(says(&me, &list, options), wanted, "{city}, {region}");
        }
    }

    #[test]
    fn an_answer_of_the_candidate_takes_the_only_option_that_can_be_it() {
        let label = "Location (City)";
        let list = field(label, Control::Combobox, true);
        let missouri = "Springfield, Missouri, United States";
        let illinois = "Springfield, Illinois, United States";
        let donegal = "Letterkenny, Donegal, Ireland";
        let ohio = "Brooklyn, Ohio, United States";
        let london = "London, Ontario, Canada";
        for (posting, answer, options, picks) in [
            (
                "Canada - Ontario",
                "London",
                vec!["London, England, United Kingdom", london],
                Some(london),
            ),
            ("Ireland", "Letterkenny", vec![donegal; 2], Some(donegal)),
            ("Ireland", "Letterkeny", vec![donegal], None),
            ("Remote - US", "Springfield", vec![missouri, illinois], None),
            (
                "Remote - US",
                "Springfield, IL",
                vec![missouri, illinois],
                Some(illinois),
            ),
            ("Remote - US", "Brooklyn, NY", vec![ohio], None),
            (
                "Remote - US",
                "Brooklyn, NY",
                vec!["New York, United States"],
                None,
            ),
        ] {
            let mut me = Me {
                place: loaded().locate(posting),
                ..me(None, "")
            };
            me.learned = vec![told(&me, &list, &options, answer)];
            let wanted = picks.map_or("asks the candidate".to_owned(), |one| {
                format!("picks {one}")
            });
            assert_eq!(says(&me, &list, &options), wanted, "{answer} in {posting}");
        }
    }

    #[test]
    fn a_city_the_candidate_gave_fills_only_the_jobs_there_that_name_no_city() {
        let label = "Location (City)";
        let list = field(label, Control::Combobox, true);
        let mut american = me(None, "US");
        let asked = american.question(label).1;
        assert_eq!(asked, "Location (City) (United States)");
        let cities = ["Austin, Quebec, Canada", "Austin, Texas, United States"];
        let gave = |options: &[&str]| told(&american, &list, options, "Austin, TX");
        american.learned = vec![gave(&cities), gave(&[])];
        assert_eq!(
            says(&american, &list, &cities),
            format!("picks {}", cities[1])
        );
        assert!(says(&american, &list, &[]).starts_with("fills Search(\"Austin\""));
        let text = field(label, Control::Text, true);
        assert_eq!(says(&american, &text, &[]), "writes Austin, TX");
        let learned = american.learned.clone();
        let mut others = [me(None, "IN"), me(None, "US"), me(None, "US")];
        for other in &mut others {
            other.learned.clone_from(&learned);
        }
        let [indian, californian, named] = &mut others;
        assert_eq!(says(indian, &list, &cities), "asks the candidate");
        if let Some(place) = &mut californian.place {
            place.region = Some("California".to_owned());
        }
        assert_eq!(says(californian, &list, &cities), "asks the candidate");
        assert_eq!(
            californian.question(label).1,
            "Location (City) (California, United States)"
        );
        let nowhere = me(None, "");
        assert_eq!(nowhere.question(label).1, label);
        named.learned = vec![told(&nowhere, &text, &[], "Austin, TX")];
        if let Some(place) = &mut named.place {
            place.city = Some("Boston".to_owned());
        }
        assert_eq!(says(named, &text, &[]), "writes Boston, United States");
    }

    #[test]
    fn no_model_picks_a_city_that_the_app_does_not_know() {
        let at = |region: Option<&str>, city: Option<&str>| {
            let mut me = me(None, "US");
            if let Some(place) = &mut me.place {
                place.region = region.map(str::to_owned);
                place.city = city.map(str::to_owned);
            }
            me
        };
        let (nowhere, texan) = (me(None, ""), at(Some("Texas"), None));
        for label in [
            "Location (City)",
            "What city and state do you reside in?",
            "Which is your current location?",
            "Which location and timezone will you be working from?",
            "Do you live in Austin?",
        ] {
            let asked = field(label, Control::Text, true);
            assert_eq!(says(&nowhere, &asked, &[]), "asks the candidate", "{label}");
            assert_eq!(says(&texan, &asked, &[]), "asks the candidate", "{label}");
            let about = format!("{label} (Texas, United States)");
            assert_eq!(texan.question(label).1, about);
            let optional = field(label, Control::Text, false);
            assert_eq!(says(&nowhere, &optional, &[]), "leaves it", "{label}");
        }
        let known = at(Some("Texas"), Some("Austin"));
        let asked = field("Do you live in Austin?", Control::Radio, true);
        assert_eq!(says(&known, &asked, &YES_NO), "asks a model");
        let state = field("State", Control::Text, true);
        assert_eq!(says(&nowhere, &state, &[]), "asks the candidate");
    }

    #[test]
    fn a_question_about_a_place_that_the_app_cannot_tell_names_the_postings_words() {
        for (posted, about) in [
            ("Cambridge", " (Cambridge)"),
            ("Ralegan Siddhi", " (Ralegan Siddhi)"),
            ("CA", " (CA)"),
            ("Remote (Anywhere in the world)", ""),
            ("EMEA", ""),
            ("Remote - NA", ""),
            ("", ""),
        ] {
            let me = Me {
                job_text: posted.to_owned(),
                ..me(None, "")
            };
            for label in ["Location (City)", "Country", "State"] {
                assert_eq!(me.question(label).1, format!("{label}{about}"));
            }
        }
    }

    #[test]
    fn a_notice_with_no_days_and_no_last_day_goes_to_the_candidate() {
        let asked = "What is your notice period?";
        let own = format!("asks once: {}", once::notice().label);
        for (notice, answer) in [
            (Notice::Working { days: None }, own.as_str()),
            (Notice::Serving { last_day: None }, &own),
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
                "picks Yes",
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

    const RECORD: [&str; 33] = [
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
        "Have you ever been terminated or asked to resign by any former employer for the following reasons:",
        "Have you ever been terminated from a job?",
        "Have you ever been involuntarily terminated or asked to resign from any job?",
        "Have you ever been discharged, or forced to resign from a position?",
        "Were you ever discharged or forced to resign from any position?",
        "Have you ever been fired from a job? Answer NO if you were let go due to layoff or downsizing.",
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
        let field = field(RECORD[0], Control::Radio, true);
        let me = Me {
            learned: vec![told(&me, &field, &YES_NO, "No")],
            ..me
        };
        assert_eq!(says(&me, &field, &YES_NO), "picks No");
    }

    #[test]
    fn an_answer_of_2_options_goes_only_where_a_field_takes_both() {
        const SHIFTS: &str = "What shifts are you applying for?";
        const OFFERED: [&str; 3] = ["Evenings", "Nights", "Days"];
        const REORDERED: [&str; 3] = ["Days", "Nights", "Evenings"];
        for (control, answer, offered, said) in [
            (
                Control::Checkboxes,
                "Evenings\nDays",
                OFFERED,
                "picks Evenings, Days",
            ),
            (
                Control::Checkboxes,
                "Evenings\nDays",
                REORDERED,
                "picks Days, Evenings",
            ),
            (Control::Checkboxes, "Nights", OFFERED, "picks Nights"),
            (
                Control::Checkboxes,
                "Evenings\nWeekends",
                OFFERED,
                "asks the candidate",
            ),
            (
                Control::Radio,
                "Evenings\nDays",
                OFFERED,
                "asks the candidate",
            ),
        ] {
            for required in [true, false] {
                let shifts = field(SHIFTS, control, required);
                let mut nurse = me(None, "US");
                nurse.learned = vec![told(&nurse, &shifts, &OFFERED, answer)];
                let says = says(&nurse, &shifts, &offered);
                assert_eq!(says, said, "{control:?} {answer} {required}");
            }
        }
    }

    #[test]
    fn a_saved_text_that_an_optional_field_has_no_room_for_leaves_it_empty() {
        let website = Field {
            limit: Some(255),
            ..field("Website", Control::Text, false)
        };
        let mut writer = me(None, "US");
        writer.learned = vec![told(
            &writer,
            &website,
            &[],
            &"https://asha.dev ".repeat(20),
        )];
        assert_eq!(says(&writer, &website, &[]), "leaves it");
    }

    #[test]
    fn the_option_with_the_candidates_exact_words_comes_first() {
        const START: &str = "How fast would you be able to start once offered a role?";
        const TOOLS: &str = "Which languages have you used at work?";
        const MONTHS: [&str; 2] = [">2 Months", "<2 Months"];
        const LANGUAGES: [&str; 3] = ["C", "C++", "C#"];
        let start = field(START, Control::Select, true);
        let tools = field(TOOLS, Control::Checkboxes, true);
        let mut kept = me(None, "US");
        kept.learned = vec![
            told(&kept, &start, &MONTHS, "<2 Months"),
            told(&kept, &tools, &LANGUAGES, "C++\nC#"),
        ];
        assert_eq!(says(&kept, &start, &MONTHS), "picks <2 Months");
        assert_eq!(says(&kept, &tools, &LANGUAGES), "picks C++, C#");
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
                "picks Yes",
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
    const DH_PACE: &str = "I certify that the facts in this application are true and complete to the best of my knowledge and understand that if employed, falsified statements on this application shall be grounds for dismissal. I understand that just as I am free to resign at any time, the Employer reserves the right to terminate my employment at any time, with or without cause and without prior notice. I understand that no representative of the Employer has the authority to make any assurances to the contrary. Applicant's Electronic Signature";
    const DAYTON: &str = "I certify that the facts set forth in my application for employment are true and complete. I understand that any false or misleading statements made by me on this application or during interviews shall be cause for rejection, or if employed, dismissal. Type your full name as acknowledgement.";
    const TRUEML: &str =
        "Please acknowledge your consent by typing your first and last names below.";
    const HCVT: &str = "I fully understand that if I should be considered for association or employment with HCVT that false, misleading, or omitted information in my application(s), resume(s), interview(s) and/or specifically on this form, or any related form(s) may disqualify me from candidacy, or be a basis for and could possibly result in the immediate termination of my association or employment, without notice. I certify that the information provided herein by me is true, correct and complete. I understand that typing my full first and last name below constitutes an electronic signature to which I agree to be bound, and I acknowledge and agree to the above Terms of Acceptance.";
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

    /// `me`, who once typed `answer` in this field.
    fn gave(me: Me, field: &Field, answer: &str) -> Me {
        let learned = vec![told(&me, field, &[], answer)];
        Me { learned, ..me }
    }

    /// A text field as the reader gives it, with the words around it in `about`.
    fn to_sign(label: &str, required: bool) -> Field {
        let help = if label == LYFT { LYFT_HELP } else { "" };
        Field {
            about: format!("{label} {help}"),
            dates_signature: label == "Date",
            ..field(label, Control::Text, required)
        }
    }

    #[test]
    fn a_line_to_sign_gets_the_candidates_full_name() {
        for label in [
            RUBRIK, BLOCK, SERVICENOW, EUROFINS, DH_PACE, DAYTON, TRUEML, HCVT,
        ] {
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

    /// Lever's disability form has a heading over its line to sign, and JazzHR's has none.
    #[test]
    fn r11_30_the_name_on_a_disability_form_is_a_line_to_sign() {
        let under = |section: &str, signs, required| Field {
            section: section.to_owned(),
            signs,
            ..field("Name", Control::Text, required)
        };
        for (section, signs) in [
            ("VOLUNTARY SELF-IDENTIFICATION OF DISABILITY", false),
            ("Apply for this position", true),
            ("Employment Application", true),
        ] {
            for required in [true, false] {
                let line = under(section, signs, required);
                for (first, last) in [("Ada", ""), ("", "Lovelace"), ("", "")] {
                    let mut half = ada();
                    half.facts.first_name = first.to_owned();
                    half.facts.last_name = last.to_owned();
                    let says = says(&half, &line, &[]);
                    assert_eq!(says, "needs a name", "{first:?} {last:?} {section}");
                }
                let me = gave(ada(), &line, "Ada King Lovelace");
                assert_eq!(says(&me, &line, &[]), "writes Ada Lovelace", "{section}");
            }
        }
        for section in ["Apply for this position", "Submit your application"] {
            let own = under(section, false, true);
            let me = gave(ada(), &own, "Ada King Lovelace");
            assert_eq!(says(&me, &own, &[]), "writes Ada King Lovelace");
        }
    }

    #[test]
    fn r11_30_a_field_that_asks_no_name_on_a_disability_form_is_no_line_to_sign() {
        let email = Field {
            section: "How do you know if you have a disability?".to_owned(),
            signs: true,
            ..field("Email", Control::Text, true)
        };
        let me = gave(ada(), &email, "ada@example.com");
        assert_eq!(says(&me, &email, &[]), "writes ada@example.com");
    }

    fn asks_no_name_of_the_candidate(section: &str, within: &str, signs: bool) {
        let other = Field {
            section: section.to_owned(),
            within: within.to_owned(),
            signs,
            ..field("Name", Control::Text, true)
        };
        let worked = || {
            let mut ada = ada();
            ada.about.jobs = vec!["Analyst, Engine Works, Mar 2021 - Present".to_owned()];
            ada
        };
        let mut half = worked();
        half.facts.last_name.clear();
        let typed = gave(worked(), &field("Name", Control::Text, true), "Ada King");
        for me in [worked(), half, typed] {
            let says = says(&me, &other, &[]);
            assert_eq!(says, "asks a model", "{section} {within}");
        }
    }

    #[test]
    fn r11_30_a_signature_of_another_person_which_no_recording_shows_is_not_the_candidates() {
        for section in [
            "Emergency Contact",
            "References",
            "Referrer",
            "Referral",
            "Parent or Guardian",
            "Spouse",
            "Supervisor",
            "Manager",
            "Company",
            "Work Experience 1",
        ] {
            asks_no_name_of_the_candidate(section, "", true);
        }
    }

    #[test]
    fn r11_30_the_name_of_another_person_under_a_disability_heading_is_not_the_candidates() {
        for signs in [true, false] {
            for within in ["Emergency Contact", "Parent or Guardian", "Manager"] {
                let section = "Voluntary Self-Identification of Disability";
                asks_no_name_of_the_candidate(section, within, signs);
            }
        }
    }

    /// The heading over a form can be the title of the job.
    #[test]
    fn a_name_under_the_title_of_a_managers_job_is_the_candidates() {
        let own = Field {
            section: "Corporate Finance Manager".to_owned(),
            ..field("Name", Control::Text, true)
        };
        assert_eq!(says(&ada(), &own, &[]), "writes Ada Lovelace");
    }

    /// Workday gives a date 3 fields.
    #[test]
    fn each_part_of_a_date_beside_a_signature_gets_its_number() {
        let section = "VOLUNTARY SELF-IDENTIFICATION OF DISABILITY";
        let line = || placed(section, "", "Name");
        let part = |label: &str| placed(section, "Date", label);
        let read = read_in_order(vec![line(), part("Month"), part("Day"), part("Year")]);
        let given = read.iter().map(|(_, field)| says(&ada(), field, &[]));
        let signed = ["Ada Lovelace", "12", "25", "2026"].map(|text| format!("writes {text}"));
        assert_eq!(given.collect::<Vec<_>>(), signed);
        let read = read_in_order(vec![line(), part("Date"), part("Date")]);
        let given = read.iter().map(|(_, field)| says(&ada(), field, &[]));
        let signed = [
            "writes Ada Lovelace",
            "writes 25 December 2026",
            "asks a model",
        ];
        assert_eq!(given.collect::<Vec<_>>(), signed);
        let page = vec![line(), placed(section, "", "Date"), part("Month")];
        assert_eq!(says_to_the_last(page), "asks a model");
    }

    #[test]
    fn a_date_of_a_job_or_of_another_person_is_not_the_day_of_the_submit() {
        let mut ada = ada();
        ada.about.jobs = vec!["Analyst, Engine Works, Mar 2021 - Present".to_owned()];
        for (section, day) in [
            ("Work Experience 1", "asks a model"),
            ("References", "asks a model"),
            ("Signature", "writes 25 December 2026"),
        ] {
            let below = |label| Field {
                section: section.to_owned(),
                ..to_sign(label, true)
            };
            assert_eq!(says(&ada, &below("Date"), &[]), day, "{section}");
            let signed = says(&ada, &below(RUBRIK), &[]);
            assert_eq!(signed, "writes Ada Lovelace", "{section}");
        }
    }

    fn placed(section: &str, within: &str, label: &str) -> Field {
        Field {
            section: section.to_owned(),
            within: within.to_owned(),
            ..field(label, Control::Text, true)
        }
    }

    fn says_to_the_last(page: Vec<Field>) -> String {
        let read = read_in_order(page);
        read.last()
            .map_or_else(String::new, |(_, field)| says(&ada(), field, &[]))
    }

    fn signature(section: &str, within: &str) -> Field {
        Field {
            signs: true,
            ..placed(section, within, "Name")
        }
    }

    #[test]
    fn r11_30_a_field_named_only_date_gets_the_day_of_the_submit_right_after_a_line_to_sign() {
        let day = "writes 25 December 2026";
        for section in [
            "How do you know if you have a disability?",
            "Apply for this position",
            "",
        ] {
            let page = vec![signature(section, ""), placed(section, "", "Date")];
            assert_eq!(says_to_the_last(page), day, "{section}");
        }
        for named in [
            placed("CDL Driver Application", "Today's Date", "Date"),
            placed("COOK\u{2019}S EMPLOYMENT APPLICATION", "", "Today's Date"),
        ] {
            assert_eq!(says_to_the_last(vec![named]), day);
        }
    }

    #[test]
    fn r11_30_a_field_named_only_date_with_no_line_to_sign_right_before_it_gets_no_day() {
        let consent = Field {
            control: Control::Checkbox,
            ..placed(
                "Employee Information",
                "Authorization",
                "I agree to the terms and conditions",
            )
        };
        let general = "General Information";
        let equal = "EQUAL EMPLOYMENT OPPORTUNITY QUESTIONAIRE";
        let jobs = "Positions available:";
        for (before, section, within) in [
            (vec![placed(general, "", "Name (print)")], general, "Date"),
            (
                vec![placed(equal, "", "Tilte of Position Applied for")],
                equal,
                "Date",
            ),
            (vec![placed(jobs, "", "Full Name")], jobs, ""),
            (vec![consent], "Employee Information", ""),
            (vec![signature(general, "")], jobs, ""),
            (vec![signature(general, "")], jobs, "Date"),
            (vec![signature(general, "")], general, "From:"),
            (vec![signature(general, "Applicant")], general, ""),
            (vec![signature("Education", "")], "Education", "Date"),
            (
                vec![signature(general, ""), placed(general, "", "Name (print)")],
                general,
                "",
            ),
            (
                vec![signature(general, ""), placed(general, "", "Name (print)")],
                general,
                "Date",
            ),
            (
                vec![signature(general, ""), placed(general, "From:", "Date")],
                general,
                "Date",
            ),
        ] {
            let last = before.last().map(|one| one.label.clone());
            let page = before.into_iter().chain([placed(section, within, "Date")]);
            let says = says_to_the_last(page.collect());
            assert_eq!(says, "asks a model", "{last:?} {section} {within}");
        }
    }

    #[test]
    fn r11_30_a_group_that_asks_for_another_fact_dates_no_signature_in_it() {
        let driver = "Driver Information";
        for (group, answer) in [
            ("Today's Date of Birth", "asks the candidate"),
            ("Date of Birth", "asks the candidate"),
            ("License Expiration", "asks a model"),
        ] {
            let page = vec![signature(driver, group), placed(driver, group, "Date")];
            assert_eq!(says_to_the_last(page), answer, "{group}");
        }
        for part in ["Date", "Month", "Day", "Year"] {
            let page = vec![signature("", "Signature"), placed("", "Signature", part)];
            assert_eq!(says_to_the_last(page), "asks a model", "{part}");
        }
    }

    #[test]
    fn a_field_knows_how_many_before_it_on_the_page_ask_the_same() {
        let date = |within: &str| placed("Employment Experience", within, "Date");
        let read = read_in_order(["From", "To", "From", "To"].map(date).to_vec());
        let counted = read.iter().map(|(key, field)| (key.nth, field.twins));
        assert_eq!(
            counted.collect::<Vec<_>>(),
            [(0, 0), (0, 1), (1, 2), (1, 3)]
        );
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
            let line = to_sign(label, true);
            let me = gave(ada(), &line, old);
            assert_eq!(says(&me, &line, &[]), signed, "{label}");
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
            let me = gave(ada(), &line, "24/12");
            assert_eq!(says(&me, &line, &[]), signed, "{label}");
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
        let me = gave(ada(), &field, "Ada King Lovelace");
        assert_eq!(says(&me, &field, &[]), "writes Ada King Lovelace");
    }

    #[test]
    fn a_line_to_sign_waits_for_the_whole_name_and_never_for_a_typed_answer() {
        for (first, last) in [("", ""), ("Ada", ""), ("", "Lovelace")] {
            let mut half = me(None, "US");
            half.facts.first_name = first.to_owned();
            half.facts.last_name = last.to_owned();
            for label in [
                CASSIA, RUBRIK, BLOCK, LYFT, SERVICENOW, EUROFINS, DH_PACE, DAYTON, TRUEML, HCVT,
            ] {
                for required in [true, false] {
                    let line = to_sign(label, required);
                    let typed = told(&half, &line, &[], "Ada Lovelace, 24 December 2026");
                    for learned in [Vec::new(), vec![typed]] {
                        half.learned = learned;
                        let says = says(&half, &line, &[]);
                        assert_eq!(
                            says, "needs a name",
                            "{first:?} {last:?} {required} {label}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_field_to_sign_that_takes_no_text_never_goes_to_a_model() {
        let number = Field {
            kind: "number".to_owned(),
            ..field("", Control::Text, true)
        };
        let of = |control| field("", control, true);
        let lists = [Control::Select, Control::Combobox, Control::Prompt];
        let sets = [Control::Menu, Control::Radio, Control::Checkboxes];
        let fields = lists.into_iter().chain(sets).map(of).chain([number]);
        let mut pupil = ada();
        let school = "Higher Secondary (12th), Delhi Public School, 2011 - 2013";
        pupil.about.degrees = vec![school.to_owned()];
        for one in fields {
            let asks = [RUBRIK, "Signature", "Date"].map(|label| (label, ""));
            for (label, section) in asks.into_iter().chain([("Signature", "High School")]) {
                let line = Field {
                    label: label.to_owned(),
                    section: section.to_owned(),
                    dates_signature: label == "Date",
                    ..one.clone()
                };
                for options in [&[][..], &["Ada", "Grace", "Mary"]] {
                    let says = says(&pupil, &line, options);
                    assert_eq!(says, "asks the candidate", "{line:?} {options:?}");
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
    fn a_field_for_the_referrers_name_does_not_get_no() {
        const WHO: &str =
            "Who referred you to this position? Enter their first and last name here.";
        const IF_REFERRED: &str = "If you were referred by a Kobie employee, please list their name. If not referred, put N/A";
        const WHETHER: &str = "Were you referred by an employee? If so, please give their name.";
        let me = me(None, "US");
        for (label, required, answer) in [
            (WHO, false, "leaves it"),
            (WHO, true, "writes N/A"),
            (IF_REFERRED, true, "writes N/A"),
            ("Referred by", false, "leaves it"),
            (WHETHER, true, "writes No"),
        ] {
            let field = field(label, Control::Text, required);
            assert_eq!(says(&me, &field, &[]), answer, "{label}");
        }
        let choice = field("Were you referred to Certa?", Control::Buttons, true);
        assert_eq!(says(&me, &choice, &YES_NO), "picks No");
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

#[cfg(test)]
mod captured_test;
