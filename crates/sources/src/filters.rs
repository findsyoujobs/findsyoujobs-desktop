use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::posting::{JobType, Posting, Workplace};
use crate::salary::pattern;
use crate::title::{ALSO_IN_A_WORD, readings};
use crate::words::{fold, words};

const DAY: i64 = 86_400_000;
static BETWEEN_PARTS: LazyLock<Regex> = LazyLock::new(|| pattern(r"[,()\[\]]|\s-|-\s"));

/// The least yearly pay the candidate accepts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floor {
    pub amount: i64,
    pub currency: String,
}

/// A job title that the candidate looks for. The app compares it with every job it keeps, so it reads the words of
/// the title 1 time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantedTitle {
    pub text: String,
    /// The words of each reading, each word 1 time. So "AI Engineer (Artificial Intelligence Engineer)" keeps an
    /// AI Engineer.
    pub readings: Vec<Vec<String>>,
}

impl WantedTitle {
    pub fn new(text: String) -> Self {
        let mut readings: Vec<_> = readings(&text).into_iter().map(singular_words).collect();
        for words in &mut readings {
            let mut seen = HashSet::new();
            words.retain(|word| seen.insert(word.clone()));
        }
        readings.retain(|words| !words.is_empty());
        Self { text, readings }
    }
}

/// What the candidate looks for. An empty list and a `None` hide nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preferences {
    pub titles: Vec<WantedTitle>,
    pub workplaces: Vec<Workplace>,
    pub job_types: Vec<JobType>,
    pub floor: Option<Floor>,
    pub max_age_days: Option<u32>,
    pub excluded_companies: Vec<String>,
    pub excluded_keywords: Vec<String>,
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

/// The first preference this posting misses. What a posting doesn't state never hides it. `is_elsewhere` reads
/// the posting's place, which takes the longest, so the filter asks it last.
pub fn hidden_by(
    posting: &Posting,
    preferences: &Preferences,
    is_elsewhere: impl FnOnce(&Posting) -> bool,
    now: i64,
) -> Option<Filter> {
    let text = format!("{}\n{}", posting.title, posting.description);
    let wanted = &preferences.workplaces;
    [
        (
            Filter::Title,
            !preferences.titles.is_empty()
                && !named(&posting.title, &preferences.titles).contains(&true),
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
    .or_else(|| is_elsewhere(posting).then_some(Filter::Place))
}

/// For each wanted title, whether a reading of a posting's title names a reading of it.
pub fn named(title: &str, wanted: &[WantedTitle]) -> Vec<bool> {
    let titles = title_readings(title);
    let is_named = |wanted: &WantedTitle| added_to(&titles, wanted).is_some();
    wanted.iter().map(is_named).collect()
}

/// How many words a posting's title has beyond the wanted title that it names with the fewest others, or `None`
/// when it names none.
pub fn added_words(title: &str, wanted: &[WantedTitle]) -> Option<usize> {
    let titles = title_readings(title);
    let added = wanted.iter().filter_map(|wanted| added_to(&titles, wanted));
    added.min()
}

/// A reading of a posting's title: the words of each of its parts, and all of them.
type TitleReading = (Vec<Vec<String>>, Vec<String>);

fn title_readings(title: &str) -> Vec<TitleReading> {
    let title = fold(title);
    let parts: Vec<Vec<Vec<String>>> = BETWEEN_PARTS.split(&title).map(readings).collect();
    let most = parts.iter().map(Vec::len).max().unwrap_or_default();
    (0..most)
        .map(|at| {
            let reading = parts.iter().filter_map(|part| part.get(at).or(part.last()));
            let parts: Vec<_> = reading.cloned().map(singular_words).collect();
            let title = parts.concat();
            (parts, title)
        })
        .collect()
}

/// The fewest words that a reading of the title has beyond a reading of the wanted title that it names.
fn added_to(titles: &[TitleReading], wanted: &WantedTitle) -> Option<usize> {
    let pairs = wanted
        .readings
        .iter()
        .flat_map(|wanted| titles.iter().map(move |title| (title, wanted)));
    pairs
        .filter(|((parts, title), wanted)| holds(title, wanted) || is_turned(parts, wanted))
        .map(|((_, title), wanted)| title.len().saturating_sub(wanted.len()))
        .min()
}

/// The words with no "s" at the end, so "Solutions Architect" and "Solution Architect" are the same. A word of 3
/// letters or less and a word in "ss" keep theirs, as "iOS" and "Business" do.
fn singular_words(words: Vec<String>) -> Vec<String> {
    words
        .into_iter()
        .map(|word| match word.strip_suffix('s') {
            Some(one) if one.chars().count() > 2 && !one.ends_with('s') => one.to_owned(),
            _ => word,
        })
        .collect()
}

/// Whether the title holds every wanted word, in order. Other words may stand between them, since a job that
/// is no match costs the candidate 1 row and 1 score, and a hidden match costs them the job.
fn holds(title: &[String], wanted: &[String]) -> bool {
    let mut rest = title.iter();
    wanted.iter().all(|word| rest.any(|other| other == word))
}

/// Whether a later part of the title starts the wanted title, as in "Software Engineer, Backend". The wanted
/// words must end that part, so "Product Engineer - AI Finance" is no AI Engineer.
fn is_turned(parts: &[Vec<String>], wanted: &[String]) -> bool {
    (1..parts.len()).any(|at| {
        let job = parts[..at].concat();
        (1..wanted.len())
            .any(|cut| parts[at].ends_with(&wanted[..cut]) && holds(&job, &wanted[cut..]))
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
