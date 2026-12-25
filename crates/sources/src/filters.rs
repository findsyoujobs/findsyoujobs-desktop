use std::sync::LazyLock;

use regex::Regex;

use crate::posting::{JobType, Posting, Workplace};
use crate::salary::pattern;
use crate::title::{ALSO_IN_A_WORD, title_words};
use crate::words::words;

const DAY: i64 = 86_400_000;
static IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| pattern(r"\([^()]*\)"));
const NOT_A_PLACE: &[&str] = &[
    "remote", "remotely", "hybrid", "onsite", "on", "site", "in", "office", "person", "fully",
    "100", "friendly", "first", "only", "within", "from", "the", "work", "home", "anywhere",
    "travel", "required",
];

/// The least yearly pay the candidate accepts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floor {
    pub amount: i64,
    pub currency: String,
}

/// What the candidate looks for. An empty list and a `None` hide nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    pub titles: Vec<String>,
    /// Wanted places, in the form the [`Places`] index reads.
    pub places: Vec<String>,
    /// The candidate named remote work and no place, so only a remote job may name a place.
    pub only_remote: bool,
    pub workplaces: Vec<Workplace>,
    pub job_types: Vec<JobType>,
    pub floor: Option<Floor>,
    pub max_age_days: Option<u32>,
    pub excluded_companies: Vec<String>,
    pub excluded_keywords: Vec<String>,
}

/// What the filter asks the place index.
#[derive(Clone, Copy)]
pub struct Places<'a> {
    /// Whether the first place holds the second, or `None` when the index doesn't know 1 of them.
    ///
    /// The filter asks about "Pune, India" as a whole, then about "Pune", then about "India". The first answer
    /// the index knows decides. The index matches a name in any letter case.
    pub contains: &'a dyn Fn(&str, &str) -> Option<bool>,
    /// Whether a text names a state or a country, not a city.
    pub is_region: &'a dyn Fn(&str) -> bool,
}

/// The preference that hid a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Title,
    Company,
    Keyword,
    Workplace,
    JobType,
    Place,
    Salary,
    Age,
}

/// The first preference this posting misses. What a posting doesn't state never hides it.
pub fn hidden_by(
    posting: &Posting,
    preferences: &Preferences,
    places: &Places,
    now: i64,
) -> Option<Filter> {
    let text = format!("{}\n{}", posting.title, posting.description);
    let wanted = &preferences.workplaces;
    [
        (
            Filter::Title,
            !preferences.titles.is_empty() && !is_wanted(&posting.title, &preferences.titles),
        ),
        (
            Filter::Company,
            names_any(&posting.company, &preferences.excluded_companies),
        ),
        (
            Filter::Keyword,
            names_any(&text, &preferences.excluded_keywords),
        ),
        (
            Filter::Workplace,
            !wanted.is_empty()
                && posting.workplace != Workplace::Unknown
                && !wanted.contains(&posting.workplace),
        ),
        (
            Filter::JobType,
            !preferences.job_types.is_empty()
                && !posting.job_types.is_empty()
                && !posting
                    .job_types
                    .iter()
                    .any(|named| preferences.job_types.contains(named)),
        ),
        (Filter::Place, is_elsewhere(posting, preferences, places)),
        (
            Filter::Salary,
            preferences
                .floor
                .as_ref()
                .is_some_and(|floor| pays_under(posting, floor)),
        ),
        (
            Filter::Age,
            preferences
                .max_age_days
                .is_some_and(|days| is_older(posting, days, now)),
        ),
    ]
    .into_iter()
    .find_map(|(filter, hides)| hides.then_some(filter))
}

/// Whether the title holds every word of a wanted title, in order. Other words may stand between them, since
/// a job that is no match costs the candidate 1 row, and a hidden match costs them the job.
fn is_wanted(title: &str, wanted: &[String]) -> bool {
    let title = title_words(title);
    wanted.iter().any(|wanted| {
        let outside = title_words(&IN_BRACKETS.replace_all(wanted, " "));
        let wanted = if outside.is_empty() {
            title_words(wanted)
        } else {
            outside
        };
        let mut rest = title.iter();
        !wanted.is_empty() && wanted.iter().all(|word| rest.any(|other| other == word))
    })
}

fn names_any(text: &str, phrases: &[String]) -> bool {
    if phrases.is_empty() {
        return false;
    }
    let text = words(text, ALSO_IN_A_WORD);
    phrases
        .iter()
        .map(|phrase| words(phrase, ALSO_IN_A_WORD))
        .any(|phrase| !phrase.is_empty() && text.windows(phrase.len()).any(|run| run == phrase))
}

fn pays_under(posting: &Posting, floor: &Floor) -> bool {
    posting.salary.as_ref().is_some_and(|salary| {
        let same = |currency: &String| currency.eq_ignore_ascii_case(&floor.currency);
        salary.currency.as_ref().is_some_and(same)
            && salary.max.is_some_and(|max| max < floor.amount)
    })
}

fn is_older(posting: &Posting, days: u32, now: i64) -> bool {
    posting
        .posted_at
        .is_some_and(|posted| now.saturating_sub(posted) > i64::from(days) * DAY)
}

fn is_elsewhere(posting: &Posting, preferences: &Preferences, places: &Places) -> bool {
    let named = named_places(&posting.location_text, places);
    let is_wanted = |place: &str| {
        preferences
            .places
            .iter()
            .flat_map(|wanted| [(wanted.as_str(), place), (place, wanted.as_str())])
            .map(|(outer, inner)| (places.contains)(outer, inner))
            .fold(Some(false), either)
    };
    let suits = |forms: &Vec<String>| forms.iter().find_map(|form| is_wanted(form));
    let may_suit = |option: &Vec<Vec<String>>| {
        let answers: Vec<Option<bool>> = option.iter().map(suits).collect();
        answers.contains(&Some(true)) || answers.iter().all(Option::is_none)
    };
    if preferences.places.is_empty() {
        return preferences.only_remote
            && !named.is_empty()
            && posting.workplace != Workplace::Remote;
    }
    !named.is_empty() && !named.iter().any(may_suit)
}

fn either(one: Option<bool>, other: Option<bool>) -> Option<bool> {
    match (one, other) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// The places of each option that a location gives, each in every form to ask about. "Whitefield,
/// Bengaluru or Pune" gives 2 options, and the first has 2 places.
fn named_places(location: &str, places: &Places) -> Vec<Vec<Vec<String>>> {
    let mut options = Vec::new();
    for option in location
        .split([';', '|', '/', '\n'])
        .flat_map(|part| part.split(" or "))
        .flat_map(|part| part.split(" OR "))
    {
        let mut named: Vec<Vec<String>> = Vec::new();
        let mut in_a_city = false;
        for part in option
            .split([',', '(', ')', '[', ']', ':', '\u{2013}', '\u{2014}'])
            .flat_map(|part| part.split(" - "))
            .map(place_words)
            .map(|part| match part.strip_suffix('.') {
                Some(bare) if !(places.is_region)(&part) => bare.to_string(),
                _ => part,
            })
            .filter(|part| !part.is_empty())
        {
            let is_region = (places.is_region)(&part);
            let is_around = |city: &String| (places.contains)(&part, city) == Some(true);
            match named
                .last_mut()
                .filter(|place| in_a_city && (is_region || place.first().is_some_and(is_around)))
            {
                Some(place) => place.push(part),
                None => {
                    in_a_city = !is_region;
                    named.push(vec![part]);
                }
            }
        }
        if !named.is_empty() {
            options.push(named.iter().map(|parts| names(parts)).collect());
        }
    }
    options
}

fn names(parts: &[String]) -> Vec<String> {
    (1..=parts.len())
        .rev()
        .map(|end| parts[..end].join(", "))
        .chain(parts.iter().skip(1).cloned())
        .collect()
}

fn place_words(text: &str) -> String {
    text.split_whitespace()
        .filter(|word| {
            words(word, &[])
                .iter()
                .any(|part| !NOT_A_PLACE.contains(&part.as_str()))
        })
        .collect::<Vec<&str>>()
        .join(" ")
}
