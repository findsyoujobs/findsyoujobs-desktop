//! The questions on a right to work, a notice, a start and a pay that a rule may answer. A pattern
//! takes a question from its first word to its last, so a question with any other word goes to a model
//! (`coding-agent/specs/11-applier.md`, R11.46).

use std::sync::LazyLock;

use regex::Regex;

use super::super::words::Said;
use super::once::Pay;
use crate::applicant::RightToWork;
use crate::countries::{COUNTRIES, Country};

const HERE: &str = "this country";
/// A country whose name is a state of the United States too, so a question with it names no 1 country.
const A_STATE_TOO: &str = "Georgia";
/// What questions call a country that the app's own list names in another way.
const CALLED: [(&str, &str); 8] = [
    ("united states of america", "united states"),
    ("usa", "united states"),
    ("the us", "united states"),
    ("in us", "in united states"),
    ("the u s", "united states"),
    ("in u s", "in united states"),
    ("the uk", "united kingdom"),
    ("in uk", "in united kingdom"),
];

/// Whether the answer is yes for a candidate who needs no visa, for 1 who needs it later, and for 1 who
/// needs it now. `None` where the question leaves it open.
type Yes = [Option<bool>; 3];

const MAY_WORK: Yes = [Some(true), Some(true), Some(false)];
const MAY_WORK_WITH_NO_VISA: Yes = [Some(true), None, Some(false)];
const NEVER_NEEDS_A_VISA: Yes = [Some(true), Some(false), Some(false)];
const NEEDS_A_VISA: Yes = [Some(false), None, Some(true)];
const NEEDS_A_VISA_BY_THEN: Yes = [Some(false), Some(true), Some(true)];

static PERMITS: LazyLock<[(Regex, Yes); 11]> = LazyLock::new(|| {
    let job = "(?:the|this) (?:job|position|role)(?: you (?:are|re) applying for)?";
    let place = [
        "this country(?: of employment)?",
        "this location",
        &format!("the (?:country|location) of {job}"),
        &format!("the (?:country|location)(?: {HERE})? (?:in which|where) {job} (?:is|will be) (?:based|located|posted|worked)"),
        &format!("the country {job} is (?:based|located) in"),
        "the (?:country|location) (?:(?:for|in|to) which |where )?you (?:applied|are applying)(?: for| to)?(?: a position| a role| employment| work| work in)?",
    ]
    .join("|");
    let there = format!("(?: (?:at|in|within) (?:{place}))?");
    let here = "(?: (?:at|for|with) (?:our|this) company)?";
    let anybody = " for any employers?";
    let ever = "(?:now or (?:will you )?(?:(?:at any (?:point|time)|sometime) )?in (?:the )?future|now or will you ever)";
    let kind = "(?:(?:company|employer|employment|employment based|immigration|visa|work|work authori[sz]ation) )*";
    let may_work = "are you (?:currently |now )?(?:legally )?(?:authori[sz]ed|eligible|entitled|permitted) to (?:legally )?work(?: lawfully| legally)?";
    let alone = format!(
        "{may_work}{there} without (?:(?:needing|requiring|the need (?:for|of)) )?{kind}sponsorship"
    );
    let sponsorship = [
        &format!("(?:{kind}sponsorship"),
        "(?: for (?:an? )?(?:employment|employment visa|visa|work authori[sz]ation)(?: status)?(?: or work authori[sz]ation)?)?",
        "|(?:an employer|this company) to sponsor (?:an immigration case in order to employ you|you(?: for a work (?:permit|visa))?))",
        "(?: (?:e 3|e g|etc|f1|for example|h 1b|h1 b|h1b|i e|j1|l 1|o 1|opt|status|tn|visa))*",
        "(?: (?:in order )?to (?:legally )?(?:continue working|work)(?: legally)?)?",
        here,
        &there,
    ]
    .concat();
    [
        (format!("{may_work}{here}{there}{here}"), MAY_WORK),
        (
            format!("do you (?:currently )?have (?:authori[sz]ation|the (?:legal )?right) to work{there}"),
            MAY_WORK,
        ),
        (format!("(?:right to work|work authori[sz]ation){there}"), MAY_WORK),
        (
            format!("{may_work}(?:{anybody}{there}|{there}{anybody})"),
            MAY_WORK_WITH_NO_VISA,
        ),
        (alone.clone(), MAY_WORK_WITH_NO_VISA),
        (format!("{alone} {ever}"), NEVER_NEEDS_A_VISA),
        (
            format!("(?:do|will|would) you {ever} (?:need|require) {sponsorship}"),
            NEEDS_A_VISA_BY_THEN,
        ),
        (
            format!("(?:do|will) you (?:need|require) {sponsorship} {ever}"),
            NEEDS_A_VISA_BY_THEN,
        ),
        (
            format!("will you (?:need|require) {sponsorship}"),
            NEEDS_A_VISA_BY_THEN,
        ),
        (
            format!("(?:do|would) you (?:need|require) {sponsorship}"),
            NEEDS_A_VISA,
        ),
        ("sponsorship required".to_owned(), NEEDS_A_VISA),
    ]
    .map(|(pattern, yes)| (whole(&pattern), yes))
});

static TERMS: LazyLock<[(Regex, Terms); 9]> = LazyLock::new(|| {
    let your = "(?:(?:what (?:are|is|s|will be)|(?:can you|kindly|please) (?:confirm|enter|indicate|list|mention|provide|select|share)) )?(?:(?:the|your) )?";
    let notice = "(?:(?:current|official) )*notice period";
    let count = "(?: (?:in )?(?:days|months|weeks))?";
    let of_job = "(?: for (?:the|this) (?:job|position|role))?";
    let if_hired = "if (?:you are )?(?:hired|offered|selected|shortlisted)";
    let of_all = "(?:(?:annual|gross|total) )*";
    let pay = "(?:(?:annual|gross|monthly|total|yearly) )*(?:compensation|ctc|pay|remuneration|salary)(?: ctc)?(?: (?:(?:current|expected) )?cost to company)?";
    let counted = "(?: (?:(?:in|per) )?(?:annual|annually|annum|eur|fixed and variable|fixed variable|gbp|gross|inr|lakhs?|local currency|lpa|month|monthly|usd|year|yearly))*";
    [
        (
            format!("{your}{notice}(?: (?:in|with) your current (?:employer|organi[sz]ation))?{count}"),
            Terms::Notice,
        ),
        (
            format!("(?:how (?:long|many (?:days|months|weeks)) is|what is the duration of) your {notice}{count}"),
            Terms::Notice,
        ),
        (
            format!("{your}(?:(?:available|desired|earliest|possible|preferred) )*(?:joining|start) date{of_job}"),
            Terms::Start,
        ),
        ("(?:available date to start work|available from|date available|date of availability|date you can start|on what date are you available to begin work|when is the earliest you can start)".to_owned(), Terms::Start),
        (
            format!("(?:{if_hired} )?(?:by when|how quickly|how soon|what date|when) (?:are you (?:able|available) to|can you|could you|will you be (?:able|available) to) (?:join|start)(?: this company| us)?(?: {if_hired})?"),
            Terms::Start,
        ),
        (
            "(?:if you are serving (?:your )?notice(?: period)? )?(?:what (?:is|will be)|when is) your (?:official )?last working day".to_owned(),
            Terms::LastDay,
        ),
        (
            format!("{your}{of_all}(?:current|present) {pay}{counted}"),
            Terms::Pay(Pay::Current),
        ),
        (
            format!("{your}{of_all}(?:desired|expected) {pay}{counted}"),
            Terms::Pay(Pay::Expected),
        ),
        (
            format!("{your}{pay} (?:desired|expectations?|requirements){counted}{of_job}"),
            Terms::Pay(Pay::Expected),
        ),
    ]
    .map(|(pattern, terms)| (whole(&pattern), terms))
});

/// A question may have a number before it, and a mark of the form after it.
#[expect(
    clippy::unwrap_used,
    reason = "each pattern is a constant, and the tests run every one"
)]
fn whole(pattern: &str) -> Regex {
    Regex::new(&format!(
        "^(?:[0-9]+ )?(?:{pattern})(?: optional| required)*$"
    ))
    .unwrap()
}

/// What a question asks of the right to work.
pub(super) struct Permit {
    /// `None` when it asks for the country of the job.
    pub country: Option<&'static Country>,
    yes: Yes,
}

impl Permit {
    pub fn read(label: &Said) -> Option<Self> {
        let (countries, label) = named(label);
        let country = match countries[..] {
            [] => None,
            [country] => Some(country),
            _ => return None,
        };
        let mut all = PERMITS.iter();
        let (_, yes) = all.find(|(pattern, _)| pattern.is_match(label.key()))?;
        Some(Self { country, yes: *yes })
    }

    /// `None` when the right does not settle the question.
    pub fn is_so(&self, right: RightToWork) -> Option<bool> {
        let [never, later, now] = self.yes;
        match right {
            RightToWork::Unrestricted => never,
            RightToWork::SponsorshipLater => later,
            RightToWork::SponsorshipNow => now,
        }
    }
}

/// What a question asks of the terms of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Terms {
    Notice,
    Start,
    LastDay,
    Pay(Pay),
}

impl Terms {
    pub fn read(label: &Said) -> Option<Self> {
        let mut all = TERMS.iter();
        let (_, terms) = all.find(|(pattern, _)| pattern.is_match(label.key()))?;
        Some(*terms)
    }
}

/// The countries that a question names, and the question with "this country" in place of each name.
pub(super) fn named(label: &Said) -> (Vec<&'static Country>, Said) {
    let mut label = label.clone();
    for (called, name) in CALLED {
        label = label.saying(&Said::new(called), name);
    }
    let mut countries = Vec::new();
    for country in COUNTRIES.iter().filter(|one| one.name != A_STATE_TOO) {
        let name = Said::new(country.name);
        if label.has(name.key()) {
            countries.push(country);
            let with_the = Said::new(&format!("the {}", name.key()));
            label = label.saying(&with_the, HERE).saying(&name, HERE);
        }
    }
    (countries, label)
}
