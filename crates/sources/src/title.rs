//! The spellings of a job title. The title box and the scan's filter both read them here, so the filter
//! keeps the jobs that a suggestion names.

use crate::words::{fold, words};

/// The marks that count as part of a word, so "C++" and "C#" are not "C".
pub(crate) const ALSO_IN_A_WORD: &[char] = &['+', '#'];

/// The short forms that job postings and candidates use, each with every reading of it in full words. A new
/// short form is 1 new row. The longest row that fits decides, so "Dev Ops" is no developer.
const SHORT: &[(&str, &[&str])] = &[
    ("ae", &["account executive"]),
    ("ai", &["artificial intelligence"]),
    ("asst", &["assistant"]),
    ("ba", &["business analyst"]),
    ("backend", &["back end"]),
    ("bdr", &["business development representative"]),
    ("bi", &["business intelligence"]),
    ("cfo", &["chief financial officer"]),
    ("cna", &["certified nursing assistant"]),
    ("csm", &["customer success manager"]),
    ("cto", &["chief technology officer"]),
    ("dba", &["database administrator"]),
    ("dev", &["developer", "development"]),
    ("dev ops", &["dev ops"]),
    ("devops", &["dev ops"]),
    ("devsecops", &["dev sec ops"]),
    ("eng", &["engineer", "engineering"]),
    ("engr", &["engineer"]),
    ("fde", &["forward deployed engineer"]),
    ("forklift", &["fork lift"]),
    ("forward deployment", &["forward deployed"]),
    ("frontend", &["front end"]),
    ("fullstack", &["full stack"]),
    ("genai", &["generative artificial intelligence"]),
    ("gtm", &["go to market"]),
    ("hr", &["human resources"]),
    ("it", &["information technology"]),
    ("jr", &["junior"]),
    ("math", &["mathematics"]),
    ("mfg", &["manufacturing"]),
    ("mgr", &["manager"]),
    ("ml", &["machine learning"]),
    ("mle", &["machine learning engineer"]),
    ("nodejs", &["node js"]),
    ("np", &["nurse practitioner"]),
    ("ops", &["operations"]),
    (
        "pm",
        &["product manager", "project manager", "program manager"],
    ),
    ("programme", &["program"]),
    ("qa", &["quality assurance"]),
    ("rep", &["representative"]),
    ("rn", &["registered nurse"]),
    (
        "sde",
        &["software development engineer", "software engineer"],
    ),
    ("sdet", &["software development engineer in test"]),
    ("sdr", &["sales development representative"]),
    ("sr", &["senior"]),
    ("sre", &["site reliability engineer"]),
    ("svp", &["senior vice president"]),
    ("swe", &["software engineer"]),
    (
        "tpm",
        &["technical program manager", "technical product manager"],
    ),
    ("ui", &["user interface"]),
    ("ux", &["user experience"]),
    ("vp", &["vice president"]),
];
const MOST_READINGS: usize = 3;

/// The words of a job title, with each short form of 1 reading written out. "Backend Engineer" and "Back-End
/// Engineer" give the same words. "PM" stays as it is, since it names 3 jobs.
pub fn title_words(title: &str) -> Vec<String> {
    written_out(title, |readings| match readings {
        [only] => Some(only),
        _ => None,
    })
}

/// The words of a job title in each of its readings. "PM" has 3: product, project and program manager.
pub fn readings(title: &str) -> Vec<Vec<String>> {
    let mut found: Vec<Vec<String>> = Vec::new();
    for at in 0..MOST_READINGS {
        let reading = written_out(title, |readings| readings.get(at).or(readings.last()));
        if !found.contains(&reading) {
            found.push(reading);
        }
    }
    found
}

fn written_out(
    title: &str,
    pick: impl Fn(&'static [&'static str]) -> Option<&'static &'static str>,
) -> Vec<String> {
    let said = words(&without_initials(&fold(title)), ALSO_IN_A_WORD);
    let mut written = Vec::new();
    let mut at = 0;
    while let Some(word) = said.get(at) {
        let fits = |(short, _): &&(&str, &[&str])| {
            let mut left = said[at..].iter();
            short
                .split(' ')
                .all(|word| left.next().is_some_and(|said| said == word))
        };
        let longest = SHORT
            .iter()
            .filter(fits)
            .max_by_key(|(short, _)| short.len());
        let picked = longest
            .filter(|_| !is_a_time(&said, at))
            .and_then(|(short, readings)| Some((short, pick(readings)?)));
        match picked {
            Some((short, reading)) => {
                written.extend(reading.split(' ').map(str::to_owned));
                at += short.split(' ').count();
            }
            None => {
                written.push(word.clone());
                at += 1;
            }
        }
    }
    written
}

/// Whether the word is the "PM" of "7 PM" or of "PM Shift".
fn is_a_time(said: &[String], at: usize) -> bool {
    let is_number = |word: &String| word.chars().all(char::is_numeric);
    said[at] == "pm"
        && (at
            .checked_sub(1)
            .is_some_and(|before| is_number(&said[before]))
            || said.get(at + 1).is_some_and(|after| after == "shift"))
}

/// The text without the dots of its initials, so "I.T." is "IT". The dot of "Node.js" stays.
fn without_initials(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let is_in_a_word = |at: usize| {
        letters
            .get(at)
            .is_some_and(|letter| letter.is_alphanumeric())
    };
    let is_alone = |at: usize| {
        let has_one_before = at.checked_sub(1).is_some_and(is_in_a_word);
        is_in_a_word(at) && !has_one_before && !is_in_a_word(at + 1)
    };
    let is_kept = |at: usize| {
        let follows_an_initial = at.checked_sub(1).is_some_and(is_alone);
        letters[at] != '.' || !follows_an_initial || is_in_a_word(at + 1) && !is_alone(at + 1)
    };
    let kept = (0..letters.len()).filter(|at| is_kept(*at));
    kept.map(|at| letters[at]).collect()
}
