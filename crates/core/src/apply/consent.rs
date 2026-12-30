//! What a box may say for the app to tick it. The app knows the phrases of plain consent and no words
//! of a legal fact, so a sentence that nobody foresaw is a question and never a tick.

use std::sync::LazyLock;

use super::words::Said;
use crate::applicant::RightToWork;

/// What a phrase of `consent.txt` does in a sentence. An empty line there ends each kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// What a person agrees to, such as "privacy policy".
    Thing,
    MayWork,
    NeedsNoVisa,
    NeedsVisa,
    /// It states nothing alone, such as "I have read the".
    Link,
    /// It stands for words outside the box, such as "the statement above".
    Pointer,
}

const PARTS: [Part; 6] = [
    Part::Thing,
    Part::MayWork,
    Part::NeedsNoVisa,
    Part::NeedsVisa,
    Part::Link,
    Part::Pointer,
];
static PHRASES: LazyLock<Vec<(Part, Vec<&str>)>> = LazyLock::new(|| {
    let kinds = include_str!("consent.txt").split("\n\n");
    let phrases = PARTS.into_iter().zip(kinds).flat_map(|(part, kind)| {
        let phrases = kind.split(['\n', '|']);
        phrases.map(move |phrase| (part, phrase.split_whitespace().collect()))
    });
    phrases
        .filter(|(_, phrase): &(Part, Vec<&str>)| !phrase.is_empty())
        .collect()
});

/// Whether `said` names a thing, when phrases of `parts` make up all of it from its first word to its
/// last. `None` when another word is in it.
fn read(said: &Said, parts: &[Part]) -> Option<bool> {
    let is_number = |word: &str| word.chars().all(|c| c.is_ascii_digit());
    let words = said.each();
    let words: Vec<&str> = words
        .map(|word| if is_number(word) { "#" } else { word })
        .collect();
    let mut read = vec![None; words.len() + 1];
    read[0] = Some(false);
    for at in 0..words.len() {
        let Some(names) = read[at] else { continue };
        for (part, phrase) in PHRASES.iter() {
            if parts.contains(part) && words[at..].starts_with(phrase) {
                let end = &mut read[at + phrase.len()];
                *end = (*end).max(Some(names || *part == Part::Thing));
            }
        }
    }
    read[words.len()]
}

/// Whether a sentence is plain consent, such as "I agree to the privacy policy".
pub(super) fn is_plain(said: &Said) -> bool {
    read(said, &[Part::Thing, Part::Link]) == Some(true)
}

/// Whether a sentence agrees to something that it does not name, such as "I agree to the above".
pub(super) fn is_open(said: &Said) -> bool {
    !is_plain(said) && read(said, &[Part::Thing, Part::Link, Part::Pointer]).is_some()
}

/// Whether a sentence states of the right to work only what a candidate with `right` said.
pub(super) fn is_true_of(right: RightToWork, said: &Said) -> bool {
    let stated: &[Part] = match right {
        RightToWork::Unrestricted => &[Part::MayWork, Part::NeedsNoVisa],
        RightToWork::SponsorshipLater => &[Part::MayWork, Part::NeedsVisa],
        RightToWork::SponsorshipNow => &[Part::NeedsVisa],
    };
    read(said, &[stated, &[Part::Thing, Part::Link]].concat()).is_some()
}
