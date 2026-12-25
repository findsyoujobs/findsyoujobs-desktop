//! Questions about the right to work in a country: which questions those are, the country each names,
//! and the yes or no that follows from what the candidate said of that country.

use std::sync::LazyLock;

use super::words::Said;
use crate::applicant::RightToWork;
use crate::countries::{COUNTRIES, Country};

/// Words that make a text 1 about a permit, wherever they stand.
const PERMIT: &[&str] = &[
    "sponsorship",
    "h 1b",
    "h1b",
    "green card",
    "blue card",
    "permanent resident",
    "permanent residency",
    "leave to remain",
    "right to live",
    "right to remain",
    "right to reside",
    "residence permit",
    "residency permit",
    "settled status",
    "settlement scheme",
    "pgwp",
    "opt or cpt",
    "opt cpt",
    "stem opt",
    "asylee",
    "national of",
    "eu national",
    "foreign national",
    "residency status",
    "residence status",
    "us person",
    "u s person",
    "us citizen",
    "u s citizen",
    "visa status",
    "need a visa",
    "require a visa",
    "legally authorized",
    "legally authorised",
    "live and work",
    "work legally",
    "the papers to",
    "arbeitserlaubnis",
    "arbeitsgenehmigung",
    "aufenthaltstitel",
    "aufenthaltserlaubnis",
    "visum",
    "permis de travail",
    "titre de sejour",
    "parrainage",
    "permiso de trabajo",
    "permiso de residencia",
    "patrocinio",
    "visado",
];
/// What a law or an office gives, as in "authorized to work".
const GIVEN: &[&str] = &[
    "authorization",
    "authorisation",
    "authority",
    "authorized",
    "authorised",
    "documents",
    "eligibility",
    "eligible",
    "entitled",
    "entitlement",
    "lawfully",
    "legally",
    "papers",
    "permission",
    "permitted",
    "right",
    "rights",
];
/// The same in German, French and Spanish, and the work it allows.
const GIVEN_ABROAD: &[&str] = &[
    "berechtigt",
    "autorise",
    "autorisee",
    "autorizado",
    "autorizada",
];
const WORK_ABROAD: &[&str] = &["arbeiten", "travailler", "trabajar"];
/// Words of a permit question, and of a promise not to use them or a skill as often.
const STATUS: &[&str] = &["citizenship", "immigration", "itar", "export controls"];
const NO_STATUS: &[&str] = &[
    "without regard to",
    "regardless of",
    "discriminate",
    "immigration law",
    "experience with",
];
/// Being able to work asks for a permit when a country follows, and for a day or an office otherwise.
const ABLE: &[&str] = &[
    "ability",
    "able",
    "allowed",
    "can",
    "could",
    "free",
    "may",
    "qualified",
    "restricted",
    "restrictions",
    "unable",
];
/// What may stand before [`WORK`].
const TO: &[&str] = &[
    "to",
    "for",
    "from",
    "you",
    "i",
    "able",
    "be",
    "live",
    "and",
    "currently",
    "legally",
    "lawfully",
    "accept",
    "begin",
    "start",
    "take",
    "up",
];
const WORK: &[&str] = &["work", "working", "employed", "employment"];
/// What stands right after [`WORK`], as in "work permit".
const PAPER: &[&str] = &[
    "authorization",
    "authorisation",
    "eligibility",
    "pass",
    "permit",
    "permits",
    "rights",
    "visa",
    "visas",
];
const REGIONS: &[&str] = &["eu", "european union", "eea", "europe", "country"];
const SCHEDULE: &[&str] = &[
    "start",
    "begin",
    "day",
    "days",
    "hour",
    "hours",
    "hybrid",
    "office",
    "shift",
    "shifts",
    "time zone",
    "timezone",
];
const CARDS: &[&str] = &[
    "american express",
    "amex",
    "mastercard",
    "payment",
    "payments",
    "rupay",
];

/// Other names of a country in a question. A bare "us" may be the employer itself.
const OTHER_NAMES: [(&str, &str); 9] = [
    ("united states of america", "US"),
    ("the us", "US"),
    ("in us", "US"),
    ("u s", "US"),
    ("u s a", "US"),
    ("usa", "US"),
    ("uk", "GB"),
    ("u k", "GB"),
    ("uae", "AE"),
];
/// Every name of a country, the longest first, so "South Sudan" is not Sudan.
static NAMES: LazyLock<Vec<(Said, &'static Country)>> = LazyLock::new(|| {
    let own = COUNTRIES.iter().map(|country| (country.name, country));
    let other = OTHER_NAMES.iter().filter_map(|(name, code)| {
        let country = COUNTRIES.iter().find(|country| country.code == *code)?;
        Some((*name, country))
    });
    let mut names: Vec<_> = own
        .chain(other)
        .map(|(name, country)| (Said::new(name), country))
        .collect();
    names.sort_by_key(|(name, _)| std::cmp::Reverse(name.key().len()));
    names
});

/// Longer ways to say a thing, each with the words that [`MAY`] and [`NEEDS`] hold.
const SAME: [(&str, &str); 8] = [
    ("at least 18 years old and", ""),
    ("at least 18 years of age and", ""),
    ("live and work", "work"),
    ("be employed", "work"),
    ("working rights", "rights"),
    ("is located", "is"),
    ("is based", "is"),
    ("do you now or will you", "will you now or"),
];
/// Every word of a question that asks if the candidate may work in a country. 1 more word, such as
/// "not" or "if", may turn the answer.
const MAY: &[&str] = &[
    "are",
    "do",
    "you",
    "have",
    "hold",
    "the",
    "a",
    "legal",
    "legally",
    "currently",
    "valid",
    "authorized",
    "authorised",
    "authorization",
    "authorisation",
    "eligible",
    "entitled",
    "permitted",
    "able",
    "right",
    "rights",
    "full",
    "unrestricted",
    "to",
    "work",
    "for",
    "employment",
    "any",
    "employer",
    "in",
    "this",
    "country",
    "where",
    "which",
    "job",
    "role",
    "position",
    "is",
    "here",
];
/// Every word of a question that asks if the candidate needs a visa from the employer.
const NEEDS: &[&str] = &[
    "will",
    "would",
    "do",
    "you",
    "now",
    "or",
    "in",
    "the",
    "future",
    "currently",
    "require",
    "need",
    "visa",
    "immigration",
    "employment",
    "work",
    "sponsorship",
    "for",
    "from",
    "by",
    "a",
    "an",
    "employer",
    "status",
    "e",
    "g",
    "h",
    "1b",
    "authorization",
    "authorisation",
    "to",
    "your",
    "right",
    "this",
    "country",
    "where",
    "which",
    "job",
    "role",
    "position",
    "is",
    "here",
];

/// Whether 1 of `first` stands before 1 of `last`, with nothing but `between` in the middle.
fn joins(said: &Said, first: &[&str], between: &[&str], last: &[&str]) -> bool {
    let words: Vec<&str> = said.each().collect();
    words.iter().enumerate().any(|(at, word)| {
        let mut rest = words[at + 1..].iter();
        let next = rest.find(|word| last.contains(word) || !between.contains(word));
        first.contains(word) && next.is_some_and(|word| last.contains(word))
    })
}

/// A text as words, where "US" in capitals is the country and "us" is the employer.
fn said(text: &str) -> Said {
    if !text.contains(char::is_lowercase) {
        return Said::new(text);
    }
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.map(|word| if word == "US" { "United States" } else { word });
    Said::new(&words.collect::<Vec<_>>().join(" "))
}

/// The countries that a text names, and the text without them.
fn split(said: &Said) -> (Vec<&'static Country>, Said) {
    let mut found: Vec<&'static Country> = Vec::new();
    let mut rest = said.clone();
    for (name, country) in NAMES.iter() {
        if rest.has(name.key()) {
            rest = rest.saying(name, "");
            if !found.iter().any(|one| one.code == country.code) {
                found.push(country);
            }
        }
    }
    (found, rest)
}

pub(super) fn countries_in(text: &str) -> Vec<&'static Country> {
    split(&said(text)).0
}

/// Whether a text of a form is about the right to work, and not about the employer `company` or a
/// skill that shares its words.
pub(super) fn is_permit(text: &str, company: &str) -> bool {
    let company = Said::new(company);
    let is_name =
        |word: &&str| word.starts_with(char::is_uppercase) && company.has(Said::new(word).key());
    let words = text.split(|c: char| !c.is_alphanumeric());
    let unnamed: Vec<&str> = words.filter(|word| !is_name(word)).collect();
    let unnamed = Said::new(&unnamed.join(" "));
    let said = said(text);
    let names_place = || said.has_any(REGIONS) || !split(&said).0.is_empty();
    said.has_any(PERMIT)
        || joins(&said, GIVEN, TO, WORK)
        || joins(&said, WORK, &[], PAPER)
        || said.has_any(GIVEN_ABROAD) && said.has_any(WORK_ABROAD)
        || unnamed.has_any(&["visa", "visas"]) && !said.has_any(CARDS)
        || unnamed.has_any(&["citizen", "citizens"]) && !said.has("senior citizens")
        || said.has_any(STATUS) && !said.has_any(NO_STATUS)
        || said.has_any(&["sponsor", "sponsored"])
            && said.has_any(&["need", "require", "sponsor you", "to work", "visa"])
        || joins(&said, ABLE, TO, WORK) && !said.has_any(SCHEDULE) && names_place()
}

/// A question about the right to work, taken apart.
pub(super) struct Permit {
    /// The countries it names.
    pub named: Vec<&'static Country>,
    /// Its words without them.
    rest: Said,
}

impl Permit {
    /// Reads the question `text` of a job in `job`. Georgia is a state too, unless the job is in the
    /// country.
    pub fn new(text: &str, job: Option<&Country>) -> Self {
        let whole = said(text);
        let (named, rest) = split(&whole);
        match named[..] {
            [Country { code: "GE", .. }] if job.is_none_or(|job| job.code != "GE") => Self {
                named: Vec::new(),
                rest: whole,
            },
            _ => Self { named, rest },
        }
    }

    /// The yes or no of a candidate with this right in the country it asks about. `None` when the app
    /// does not know each word of the question, or when the right does not settle it.
    pub fn answer(&self, company: &str, right: RightToWork) -> Option<bool> {
        let from = Said::new(&format!("from {company}"));
        let rest = self.rest.saying(&from, "");
        let plain = SAME.iter().fold(rest, |said, (long, short)| {
            said.saying(&Said::new(long), short)
        });
        let holds_only = |words: &[&str]| plain.each().all(|word| words.contains(&word));
        if plain.each().filter(|word| *word == "you").count() != 1 || plain.has("your country") {
            return None;
        }
        let asks_may = [
            "are you",
            "do you have",
            "do you currently have",
            "do you hold",
        ];
        if plain.has_any(&asks_may) && holds_only(MAY) {
            let is_wide = plain.has_any(&["any", "full", "unrestricted"]);
            return match right {
                RightToWork::Unrestricted => Some(true),
                RightToWork::SponsorshipLater => (!is_wide).then_some(true),
                RightToWork::SponsorshipNow => Some(false),
            };
        }
        if plain.has("sponsorship") && plain.has_any(&["require", "need"]) && holds_only(NEEDS) {
            return match right {
                RightToWork::Unrestricted => Some(false),
                RightToWork::SponsorshipLater => plain.has("future").then_some(true),
                RightToWork::SponsorshipNow => Some(true),
            };
        }
        None
    }
}
