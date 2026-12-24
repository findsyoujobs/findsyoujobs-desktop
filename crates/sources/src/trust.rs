use crate::posting::{Posting, is_negated};
use crate::words::words;

const RED_FLAGS: &[&str] = &[
    "unpaid",
    "equity only",
    "commission only",
    "for exposure",
    "no salary",
    "pay to apply",
    "registration fee",
    "training fee",
];
const TIME_OFF: &[&str] = &[
    "leave",
    "time",
    "parental",
    "family",
    "sick",
    "sabbatical",
    "vacation",
    "holiday",
    "holidays",
];
const LONGEST_TITLE: usize = 120;
const SHORT_TITLE: usize = 6;
const STALE_AFTER: i64 = 60 * 86_400_000;

/// The warning signs of a posting. They tell the candidate, and they never hide a job.
pub fn trust_flags(posting: &Posting, now: i64) -> Vec<String> {
    let title = &posting.title;
    let letters: Vec<char> = title
        .chars()
        .filter(|letter| letter.is_alphabetic())
        .collect();
    let shouts = letters.len() > SHORT_TITLE && letters.iter().all(|letter| letter.is_uppercase());
    let term = red_flag(title).or_else(|| red_flag(&posting.description));
    [
        posting
            .url
            .as_ref()
            .filter(|url| url.starts_with("http://"))
            .map(|_| "insecure-url".to_string()),
        term.map(|term| format!("red-flag-term:{term}")),
        shouts.then(|| "shouty-title".to_string()),
        (title.chars().count() > LONGEST_TITLE).then(|| "overlong-title".to_string()),
        posting
            .location_text
            .trim()
            .is_empty()
            .then(|| "no-location".to_string()),
        posting
            .posted_at
            .is_none()
            .then(|| "no-posted-date".to_string()),
        posting
            .posted_at
            .filter(|posted| now.saturating_sub(*posted) > STALE_AFTER)
            .map(|_| "stale-posting".to_string()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn red_flag(text: &str) -> Option<&'static str> {
    let sentences: Vec<Vec<String>> = text
        .split(['.', '!', '?', ';', ','])
        .map(|sentence| words(sentence, &[]))
        .collect();
    RED_FLAGS
        .iter()
        .copied()
        .find(|term| sentences.iter().any(|sentence| states(sentence, term)))
}

fn states(sentence: &[String], term: &str) -> bool {
    let term = words(term, &[]);
    sentence
        .windows(term.len())
        .enumerate()
        .any(|(start, run)| {
            let next = sentence
                .get(start + term.len())
                .map(String::as_str)
                .unwrap_or_default();
            run == term
                && !is_negated(&sentence[..start])
                && !(term == ["unpaid"] && TIME_OFF.contains(&next))
        })
}
