//! Who the candidate worked for, as the jobs of the resume say it.

use super::reader::{FIRMS, NUMBERS, is_in, is_loaded};
use crate::apply::words::{Said, Span};

/// The words before the name of a firm that somebody worked for, and before 1 more of them.
const FOR: [&str; 5] = ["for", "at", "by", "of", "to"];
const NEXT: [&str; 4] = ["or", "and", "formerly", "including"];
const ARTICLES: [&str; 4] = ["a", "an", "the", "any"];

/// Proof that the jobs of the resume settle who the candidate worked for. Only [`worked_for`] makes one.
pub(super) struct Passage(());

/// The firms that a question about past work names: each run of words in capitals that the app does not
/// know, after a word such as "for". `own` is the employer itself. `None` when 1 of them may be an office,
/// a rival or a word of the law.
pub(super) fn firms(label: &str, own: &Said) -> Option<Vec<String>> {
    let (mut firms, mut before): (Vec<String>, _) = (Vec::new(), String::new());
    let mut is_open = false;
    for token in label.split_inclusive([' ', '/', '\n']) {
        let said = Said::new(token);
        let is_known = |word: &str| is_in(&["glue", "worked", "span", NUMBERS], word);
        let word = token.trim_matches(|c: char| !c.is_alphanumeric());
        if said.each().all(is_known) {
            if !word.is_empty() && !ARTICLES.contains(&said.key()) {
                (before, is_open) = (said.key().to_owned(), false);
            }
            continue;
        }
        is_open &= !token.starts_with('(');
        let is_next = !firms.is_empty() && NEXT.contains(&&*before);
        if word.starts_with(char::is_uppercase) && (FOR.contains(&&*before) || is_next) {
            let may_be_office = |word: &str| is_loaded(word) || is_in(&["office"], word);
            if said
                .each()
                .any(|word| may_be_office(word) && !own.has(word))
            {
                return None;
            }
            match firms.last_mut().filter(|_| is_open) {
                Some(firm) => firm.push_str(&format!(" {word}")),
                None => firms.push(word.to_owned()),
            }
            is_open = !token.trim_end().ends_with([',', ')', '/', '?', ';']);
        }
    }
    Some(firms)
}

/// Whether a text, which reads as `said`, asks about past work and nothing else.
pub(super) fn is_past_work(text: &str, said: &Said, own: &Said) -> bool {
    let names = firms(text, own).map(|firms| Said::new(&firms.join(" ")));
    let is_known = |word: &str| is_in(&["glue", "worked", "span", "not", NUMBERS], word);
    said.has_any(&["worked", "employed", "employee"])
        && names.is_some_and(|names| {
            let mut words = said.each();
            words.all(|word| is_known(word) || names.has(word) || own.has(word))
        })
}

/// The name of a firm with no "Ltd" and the like at its end.
fn short(name: &str) -> Said {
    let said = Said::new(name);
    let words: Vec<&str> = said
        .each()
        .take_while(|word| !FIRMS.contains(word))
        .collect();
    Said::new(&words.join(" "))
}

/// Whether 2 names may be 1 firm: they share a start, or 1 is the initials of the other.
fn is_near(one: &str, other: &str) -> bool {
    let initials = |name: &str| {
        name.chars()
            .filter(|c| c.is_uppercase())
            .collect::<String>()
    };
    let (one_said, other_said) = (short(one), short(other));
    let starts = one_said.each().next().zip(other_said.each().next());
    let is_start = starts.is_some_and(|(a, b)| a.starts_with(b) || b.starts_with(a));
    is_start || initials(one).len() > 1 && initials(one) == initials(other)
}

/// Yes when 1 of the `firms` is the employer of a job, and `is_now` asks for a job that goes on. No when
/// the resume has jobs and names none of the firms in any way. `None` leaves it to the candidate.
pub(super) fn worked_for(
    firms: &[String],
    is_now: bool,
    jobs: &[String],
    resume: &Said,
) -> Option<(bool, Passage)> {
    let parts = |job: &'_ String| -> Vec<String> {
        let parts = job
            .split([',', '|', '(', ')'])
            .map(|part| part.trim().to_owned());
        parts.filter(|part| !part.is_empty()).collect()
    };
    let is_at = |job: &&String| {
        let is_one = |part: &String| firms.iter().any(|firm| short(firm).is(short(part).key()));
        parts(job).iter().any(is_one)
    };
    let own: Vec<&String> = jobs.iter().filter(is_at).collect();
    if !own.is_empty() {
        let yes = !is_now || own.iter().any(|job| Span::of(job).is_open);
        return Some((yes, Passage(())));
    }
    let may_be = |firm: &String| {
        let mut parts = jobs.iter().flat_map(parts);
        resume.has(short(firm).key()) || parts.any(|part| is_near(firm, &part))
    };
    let is_settled = !jobs.is_empty() && !firms.is_empty() && !firms.iter().any(may_be);
    is_settled.then_some((false, Passage(())))
}
