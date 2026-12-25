//! The spellings of a job title. The title box and the scan's filter both read them here, so the filter
//! keeps the jobs that a suggestion names.

use crate::words::{fold, words};

/// The marks that count as part of a word, so "C++" and "C#" are not "C".
pub(crate) const ALSO_IN_A_WORD: &[char] = &['+', '#'];

/// The short spellings that job postings use, each with its words written out. A spelling that names 2 jobs,
/// such as "PM" or "AE", has no row, since the filter could then keep only 1 of them.
const SHORT: &[(&str, &[&str])] = &[
    ("ai", &["artificial", "intelligence"]),
    ("backend", &["back", "end"]),
    ("bdr", &["business", "development", "representative"]),
    ("cfo", &["chief", "financial", "officer"]),
    ("cna", &["certified", "nursing", "assistant"]),
    ("devops", &["dev", "ops"]),
    ("fde", &["forward", "deployed", "engineer"]),
    ("frontend", &["front", "end"]),
    ("fullstack", &["full", "stack"]),
    ("gtm", &["go", "to", "market"]),
    ("hr", &["human", "resources"]),
    ("it", &["information", "technology"]),
    ("jr", &["junior"]),
    ("ml", &["machine", "learning"]),
    ("qa", &["quality", "assurance"]),
    ("rn", &["registered", "nurse"]),
    ("sde", &["software", "development", "engineer"]),
    ("sdr", &["sales", "development", "representative"]),
    ("sr", &["senior"]),
    ("sre", &["site", "reliability", "engineer"]),
    ("swe", &["software", "engineer"]),
    ("tpm", &["technical", "program", "manager"]),
    ("ui", &["user", "interface"]),
    ("ux", &["user", "experience"]),
    ("vp", &["vice", "president"]),
];

/// The words of a job title, with each short spelling written out. "Backend Engineer" and "Back-End
/// Engineer" give the same words.
pub fn title_words(title: &str) -> Vec<String> {
    words(&fold(title), ALSO_IN_A_WORD)
        .into_iter()
        .flat_map(
            |word| match SHORT.iter().find(|(short, _)| *short == word) {
                Some((_, long)) => long.iter().map(ToString::to_string).collect(),
                None => vec![word],
            },
        )
        .collect()
}
