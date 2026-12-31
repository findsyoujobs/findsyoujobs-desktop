//! What a question asks and which option says a thing, by whole words. "Indian" is no part of
//! "American Indian", and "No" is no part of "Nothing".

use std::ops::RangeInclusive;

use findsyoujobs_sources::words::{fold, words};

use crate::countries::Country;
use crate::places::Names;

const DECLINE: [&str; 15] = [
    "decline",
    "don t wish",
    "do not wish",
    "don t want to answer",
    "do not want to answer",
    "prefer not",
    "rather not",
    "choose not",
    "not to say",
    "not to answer",
    "not to disclose",
    "not disclosed",
    "not to self identify",
    "not to identify",
    "do not disclose",
];
/// Words that ask for nothing more in a question for 1 fact, such as "Please share your email address".
const AROUND: [&str; 62] = [
    "a",
    "add",
    "additional",
    "address",
    "an",
    "and",
    "any",
    "applicable",
    "available",
    "blog",
    "candidate",
    "code",
    "confirm",
    "contact",
    "country",
    "e",
    "enter",
    "erforderlich",
    "etc",
    "for",
    "g",
    "github",
    "handle",
    "here",
    "home",
    "if",
    "is",
    "link",
    "linkedin",
    "links",
    "my",
    "number",
    "optional",
    "or",
    "other",
    "overflow",
    "page",
    "paste",
    "personal",
    "please",
    "portfolio",
    "preferred",
    "primary",
    "professional",
    "profile",
    "profiles",
    "provide",
    "public",
    "required",
    "s",
    "share",
    "site",
    "stack",
    "strongly",
    "technical",
    "the",
    "to",
    "url",
    "website",
    "what",
    "with",
    "your",
];
/// The numbers that are read as years.
pub(super) const YEARS: RangeInclusive<u32> = 1950..=2100;
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// A text as words alone, with a space at each end, so a search for " city " finds the word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Said(String);

impl Said {
    pub fn new(text: &str) -> Self {
        Self(format!(" {} ", words(&fold(text), &[]).join(" ")))
    }

    pub fn has(&self, phrase: &str) -> bool {
        self.0.contains(&format!(" {phrase} "))
    }

    /// The same words with `phrase` said another way.
    pub fn saying(&self, phrase: &Self, other: &str) -> Self {
        match phrase.0.trim().is_empty() {
            true => self.clone(),
            false => Self(self.0.replace(&phrase.0, &format!(" {other} "))),
        }
    }

    pub fn has_any(&self, phrases: &[&str]) -> bool {
        phrases.iter().any(|phrase| self.has(phrase))
    }

    pub fn place_of_first(&self, phrases: &[&str]) -> Option<usize> {
        let at = |phrase: &&str| self.0.find(&format!(" {phrase} "));
        phrases.iter().filter_map(at).min()
    }

    pub fn place_of_last(&self, phrase: &str) -> Option<usize> {
        self.0.rfind(&format!(" {phrase} "))
    }

    /// Each place of `word`, with the few words after it.
    pub fn after_each(&self, word: &str) -> Vec<(usize, Self)> {
        let word = format!(" {word} ");
        let next = |at| {
            let after = self.0.split_at(at).1.split_whitespace().skip(1);
            let after: Vec<&str> = after.take(5).collect();
            (at, Self(format!(" {} ", after.join(" "))))
        };
        let places = self.0.match_indices(&word).map(|(at, _)| at);
        places.map(next).collect()
    }

    pub fn is(&self, phrase: &str) -> bool {
        self.0.trim() == phrase
    }

    pub fn is_any(&self, phrases: &[&str]) -> bool {
        phrases.iter().any(|phrase| self.is(phrase))
    }

    pub fn is_only(&self, words: &[&str]) -> bool {
        self.each().all(|word| words.contains(&word))
    }

    pub fn without(&self, words: &[&str]) -> Self {
        let rest: Vec<&str> = self.each().filter(|word| !words.contains(word)).collect();
        Self(format!(" {} ", rest.join(" ")))
    }

    /// Whether the text asks for the fact that `names` name, and for nothing else.
    pub fn asks_for(&self, names: &[&str]) -> bool {
        let rest = names
            .iter()
            .fold(self.clone(), |rest, name| rest.saying(&Self::new(name), ""));
        self.has_any(names) && rest.is_only(&AROUND)
    }

    /// Whether a yes or a no is the whole answer.
    pub fn is_yes_or_no(&self) -> bool {
        self.has_any(&[
            "are you",
            "do you",
            "did you",
            "have you",
            "will you",
            "would you",
            "were you",
        ]) && !self.has_any(&["what", "which", "where", "when", "how", "who", "why"])
    }

    /// The days in 1 of what the text counts time in.
    pub fn unit(&self) -> Option<u32> {
        let units = [
            (&["days"][..], 1),
            (&["week", "weeks"], 7),
            (&["month", "months"], 30),
        ];
        let named = units.iter().find(|(names, _)| self.has_any(names));
        named.map(|(_, days)| *days)
    }

    pub fn starts(&self, phrase: &str) -> bool {
        self.0.starts_with(&format!(" {phrase} "))
    }

    pub fn count(&self) -> usize {
        self.0.split_whitespace().count()
    }

    /// The same question on 2 forms has the same key.
    pub fn key(&self) -> &str {
        self.0.trim()
    }

    pub fn each(&self) -> impl Iterator<Item = &str> {
        self.0.split_whitespace()
    }

    fn numbers(&self) -> Vec<f64> {
        self.each().filter_map(|word| word.parse().ok()).collect()
    }
}

/// The level of a degree, so "B.Tech" finds "Bachelor's Degree".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Level {
    School,
    Associate,
    Bachelor,
    Master,
    Doctor,
}

impl Level {
    pub fn of(text: &str) -> Option<Self> {
        let said = Said::new(text);
        let found = [
            (
                Self::Doctor,
                &["phd", "ph d", "doctorate", "doctor", "doctoral"][..],
            ),
            (
                Self::Master,
                &[
                    "master",
                    "masters",
                    "m tech",
                    "mtech",
                    "m sc",
                    "msc",
                    "m s",
                    "ms",
                    "mba",
                    "m b a",
                    "m a",
                    "ma",
                    "m eng",
                    "meng",
                    "mca",
                    "m com",
                    "postgraduate",
                ],
            ),
            (
                Self::Bachelor,
                &[
                    "bachelor",
                    "bachelors",
                    "b tech",
                    "btech",
                    "b sc",
                    "bsc",
                    "b s",
                    "bs",
                    "b a",
                    "ba",
                    "b e",
                    "b eng",
                    "beng",
                    "bca",
                    "b com",
                    "bcom",
                    "bba",
                    "undergraduate",
                ],
            ),
            (Self::Associate, &["associate", "associates", "diploma"]),
            (
                Self::School,
                &["high school", "secondary", "12th", "10th", "hsc", "ged"],
            ),
        ];
        let found = found.iter().find(|(_, names)| said.has_any(names));
        found.map(|(level, _)| *level)
    }
}

/// What an answer says, before a form names its options.
#[derive(Clone, Debug)]
pub(super) enum Want {
    Yes,
    No,
    /// Not to answer a question about the candidate's person.
    Decline,
    Number(f64),
    /// So many days, and how many days 1 is in an option that names no unit.
    Days(u32, u32),
    Country(&'static Country),
    /// The country code of a phone number, such as `+91`.
    PhoneCode(String, Option<&'static Country>),
    Level(Level),
    /// The option with exactly these words, or the shortest one that starts with them.
    Named(String),
    /// The first of these that an option has.
    FirstOf(&'static [&'static str]),
    Place(Names),
    /// This option of a list, which the app picked.
    Picked(String),
}

impl Want {
    /// Which option says this, or `None` when none does or 2 do.
    pub fn among(&self, options: &[String]) -> Option<usize> {
        let said: Vec<Said> = options.iter().map(|option| Said::new(option)).collect();
        match self {
            Self::Yes => answered(&said, &["yes", "true"]),
            Self::No => answered(&said, &["no", "never", "none", "false"]),
            Self::Decline => first(&said, |option| option.has_any(&DECLINE)),
            Self::Number(number) => holding(options, *number, |_| 1.0),
            Self::Days(days, unit) => holding(options, f64::from(*days), |said| {
                f64::from(said.unit().unwrap_or(*unit))
            }),
            Self::Country(country) => named(&said, country.name)
                .or_else(|| only(&said, |option| option.is(&country.code.to_lowercase())))
                .or_else(|| only(&said, |option| option.is(&country.iso3.to_lowercase()))),
            Self::PhoneCode(code, country) => {
                let has_code = |option: &String| {
                    let digits = option.rsplit('+').next().unwrap_or_default();
                    let digits: String = digits.chars().filter(char::is_ascii_digit).collect();
                    option.contains('+') && digits == code.trim_start_matches('+')
                };
                let with: Vec<usize> = (0..options.len())
                    .filter(|at| has_code(&options[*at]))
                    .collect();
                let own = with.iter().copied().find(|at| {
                    country.is_some_and(|country| said[*at].starts(Said::new(country.name).key()))
                });
                own.or(match with[..] {
                    [only] => Some(only),
                    _ => None,
                })
            }
            Self::Level(level) => first(&said, |option| Level::of(&option.0) == Some(*level)),
            Self::Named(name) => named(&said, name),
            Self::FirstOf(names) => names
                .iter()
                .find_map(|name| first(&said, |option| option.has(name))),
            Self::Place(names) => names.among(options),
            Self::Picked(label) => options.iter().position(|option| shows(option, label)),
        }
    }
}

/// Whether a field that shows `shown` holds the option `label`. A menu of countries shows "+91" for "India +91".
pub(super) fn shows(shown: &str, label: &str) -> bool {
    let code = shown.strip_prefix('+').unwrap_or_default();
    let is_code = !code.is_empty() && code.chars().all(|c| c.is_ascii_digit());
    shown == label || is_code && label.ends_with(shown)
}

fn first(said: &[Said], is_it: impl Fn(&Said) -> bool) -> Option<usize> {
    said.iter().position(is_it)
}

fn only(said: &[Said], is_it: impl Fn(&Said) -> bool) -> Option<usize> {
    let mut found = (0..said.len()).filter(|at| is_it(&said[*at]));
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

fn answered(said: &[Said], words: &[&str]) -> Option<usize> {
    words
        .iter()
        .find_map(|word| first(said, |option| option.is(word)))
        .or_else(|| only(said, |option| words.iter().any(|word| option.starts(word))))
}

fn named(said: &[Said], name: &str) -> Option<usize> {
    let name = Said::new(name);
    if name.key().is_empty() {
        return None;
    }
    let starting = said
        .iter()
        .enumerate()
        .filter(|(_, option)| option.starts(name.key()));
    let shortest = starting.min_by_key(|(_, option)| option.count())?;
    let is_near = shortest.1.count() <= name.count() + 3;
    is_near.then_some(shortest.0)
}

/// The narrowest range that holds a number, where 1 in an option is `unit` of it. "5+" and "more than 5"
/// have no end, and "less than 1" no start. "Less than 5" and "more than 5" do not hold 5.
fn holding(options: &[String], number: f64, unit: impl Fn(&Said) -> f64) -> Option<usize> {
    let ranges = options.iter().enumerate().filter_map(|(at, option)| {
        let said = Said::new(&option.replace(',', ""));
        let is_open = option.contains('+')
            || said.has_any(&["more", "over", "above", "or more", "at least", "greater"]);
        let is_below = said.has_any(&["less", "under", "below", "up to", "fewer"]);
        let is_strict = said.has_any(&["less than", "fewer than", "more than", "greater than"])
            || ["under", "below", "over", "above"]
                .iter()
                .any(|word| said.starts(word));
        let (least, most) = match said.numbers()[..] {
            [least, most] => (least, most),
            [least] if is_open => (least, f64::INFINITY),
            [most] if is_below => (0.0, most),
            [exact] => (exact, exact),
            _ => return None,
        };
        let unit = unit(&said);
        let (least, most) = (least * unit, most * unit);
        let is_out = is_strict && number > 0.0 && (number == least || number == most);
        (least <= number && number <= most && !is_out).then_some((at, most - least))
    });
    let narrowest = ranges.min_by(|(_, one), (_, other)| one.total_cmp(other))?;
    Some(narrowest.0)
}

/// A month and a year of a resume. A year alone has no month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct When {
    pub year: u32,
    pub month: Option<u32>,
}

/// The first and the last date in the head of a job or a degree, and whether it still goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Span {
    pub start: Option<When>,
    pub end: Option<When>,
    pub is_open: bool,
}

/// Whether a text is a year and nothing else.
pub(super) fn is_year(text: &str) -> bool {
    let year = text.trim().parse::<u32>();
    year.is_ok_and(|year| YEARS.contains(&year))
}

pub(super) fn month_named(word: &str) -> Option<u32> {
    let is_it = |month: &str| {
        word.len() >= 3 && (month.starts_with(word) || word == "sept" && month == "september")
    };
    let at = MONTHS.iter().position(|month| is_it(month))?;
    u32::try_from(at + 1).ok()
}

pub(super) fn month_name(month: u32) -> String {
    let at = usize::try_from(month).unwrap_or_default().saturating_sub(1);
    let name = MONTHS.get(at).copied().unwrap_or_default();
    let (first, rest) = name.split_at(name.len().min(1));
    first.to_uppercase() + rest
}

impl Span {
    pub fn of(head: &str) -> Self {
        let words = words(head, &[]);
        let dates: Vec<When> = words
            .iter()
            .enumerate()
            .filter_map(|(at, word)| {
                let year = word.parse().ok().filter(|year| YEARS.contains(year))?;
                let before = at.checked_sub(1).and_then(|at| words.get(at));
                let month = before.and_then(|word| {
                    let number = word.parse().ok().filter(|month| (1..=12).contains(month));
                    month_named(word).or(number)
                });
                Some(When { year, month })
            })
            .collect();
        let is_open = Said::new(head).has_any(&["present", "current", "now", "today", "ongoing"]);
        match dates[..] {
            [] => Self::default(),
            [one] if is_open => Self {
                start: Some(one),
                end: None,
                is_open,
            },
            [one] => Self {
                start: None,
                end: Some(one),
                is_open,
            },
            [start, .., end] => Self {
                start: Some(start),
                end: (!is_open).then_some(end),
                is_open,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::countries;
    use crate::error::CoreError;

    fn picked(want: &Want, options: &[&str]) -> Option<String> {
        let options: Vec<String> = options.iter().map(|&option| option.to_owned()).collect();
        want.among(&options).map(|at| options[at].clone())
    }

    #[test]
    fn an_option_is_found_by_its_whole_words() -> Result<(), CoreError> {
        let india = countries::find("IN")?;
        let us = countries::find("US")?;
        for (want, options, wanted) in [
            (
                Want::Country(india),
                &["American Indian", "British Indian Ocean Territory", "India"][..],
                Some("India"),
            ),
            (
                Want::Country(us),
                &[
                    "United States Minor Outlying Islands",
                    "United States of America",
                ],
                Some("United States of America"),
            ),
            (
                Want::PhoneCode("+91".to_owned(), Some(india)),
                &["Afghanistan +93", "India +91", "Indiana +1"],
                Some("India +91"),
            ),
            (
                Want::PhoneCode("+1".to_owned(), Some(us)),
                &["Canada (+1)", "United States (+1)"],
                Some("United States (+1)"),
            ),
            (
                Want::PhoneCode("+1".to_owned(), None),
                &["Canada (+1)", "United States (+1)"],
                None,
            ),
            (Want::No, &["Nothing", "Not yet", "No"], Some("No")),
            (
                Want::Yes,
                &["Yes, with a visa", "Yes, as a citizen", "No"],
                None,
            ),
            (
                Want::No,
                &["Yes, I need it", "No, I do not need it"],
                Some("No, I do not need it"),
            ),
            (
                Want::Decline,
                &["Male", "I don't wish to answer"],
                Some("I don't wish to answer"),
            ),
            (
                Want::Number(30.0),
                &[
                    "Less than 15 days",
                    "15 - 29 days",
                    "30-60 days",
                    "60+ days",
                ],
                Some("30-60 days"),
            ),
            (Want::Number(90.0), &["1-30", "31-60", "60+"], Some("60+")),
            (
                Want::Level(Level::Bachelor),
                &["Master of Arts", "Bachelor's Degree"],
                Some("Bachelor's Degree"),
            ),
        ] {
            assert_eq!(picked(&want, options).as_deref(), wanted, "{options:?}");
        }
        Ok(())
    }

    #[test]
    fn the_dates_of_a_job_or_a_degree_are_read_in_their_order() {
        let when = |year, month| Some(When { year, month });
        for (head, start, end, is_open) in [
            (
                "Engineer, Mar 2021 - Present",
                when(2021, Some(3)),
                None,
                true,
            ),
            (
                "Bank, 06/2018 - 02/2021",
                when(2018, Some(6)),
                when(2021, Some(2)),
                false,
            ),
            ("B.Tech, COEP, 2018", None, when(2018, None), false),
            ("Freelance", None, None, false),
        ] {
            let span = Span {
                start,
                end,
                is_open,
            };
            assert_eq!(Span::of(head), span, "{head}");
        }
    }
}
