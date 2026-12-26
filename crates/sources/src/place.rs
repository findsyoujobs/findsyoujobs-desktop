//! The words of a posting's place text that name no place.

use crate::words::words;

const NOT_A_PLACE: &[&str] = &[
    "100",
    "all",
    "and",
    "anywhere",
    "based",
    "building",
    "campus",
    "distributed",
    "first",
    "flexible",
    "friendly",
    "from",
    "fully",
    "headquarters",
    "home",
    "hq",
    "hub",
    "hybrid",
    "in",
    "location",
    "locations",
    "more",
    "multiple",
    "office",
    "offices",
    "offsite",
    "on",
    "only",
    "onsite",
    "or",
    "person",
    "remote",
    "remotely",
    "required",
    "site",
    "the",
    "travel",
    "various",
    "warehouse",
    "within",
    "work",
];

/// Whether a posting's place text may name a place. "Remote", "Hybrid; In-Office" and "N/A" name none.
pub fn names_a_place(text: &str) -> bool {
    let is_place = |word: &String| {
        let has_letters = word.len() > 1 && word.contains(char::is_alphabetic);
        has_letters && !NOT_A_PLACE.contains(&word.as_str())
    };
    words(&text.replace('.', ""), &[]).iter().any(is_place)
}
