//! What the resume proves: who the candidate worked for, and each skill that 1 of its lines names.

use super::ASKS_YES;
use super::reader::{FIRMS, NUMBERS, is_in, is_loaded};
use crate::apply::words::{Level, Said, Span, Want};

/// The words before the name of a firm that somebody worked for, and before 1 more of them.
const FOR: [&str; 5] = ["for", "at", "by", "of", "to"];
const NEXT: [&str; 4] = ["or", "and", "formerly", "including"];
const ARTICLES: [&str; 4] = ["a", "an", "the", "any"];

/// Words after which a question for a skill is enough for 1 of the things that it names.
const EITHER: [&str; 6] = ["or", "such as", "e g", "like", "including", "equivalent"];

const YEARS: [&str; 4] = ["year", "years", "yrs", "yr"];

/// Proof that the resume says an answer. Only [`worked_for`] and [`proven`] make one.
#[derive(Clone, Debug)]
pub(in crate::apply) struct Passage(());

/// Words that make a kind of firm of the words before them, as in "Sanctioned Entities".
const KINDS: [&str; 10] = [
    "entity",
    "entities",
    "company",
    "companies",
    "firm",
    "firms",
    "business",
    "businesses",
    "agency",
    "agencies",
];

/// The firms that a question about past work names: each run of words in capitals that the app does not
/// know, after a word such as "for". `own` is the employer itself. `None` when 1 of them may be an office,
/// a rival, a kind of firm such as "a Sanctioned Entity", or a word of the law.
pub(super) fn firms(label: &str, own: &Said) -> Option<Vec<String>> {
    let (mut firms, mut before): (Vec<String>, _) = (Vec::new(), String::new());
    let (mut is_open, mut is_one) = (false, false);
    for token in label.split_inclusive([' ', '/', '\n']) {
        let said = Said::new(token);
        let is_known = |word: &str| is_in(&["glue", "worked", "span", NUMBERS], word);
        let word = token.trim_matches(|c: char| !c.is_alphanumeric());
        if said.each().all(is_known) {
            let is_other = |firm: &String| !is_own(firm, own);
            if is_open && KINDS.contains(&said.key()) && firms.last().is_some_and(is_other) {
                return None;
            }
            is_one = ["a", "an", "any"].contains(&said.key());
            if !word.is_empty() && !ARTICLES.contains(&said.key()) {
                (before, is_open) = (said.key().to_owned(), false);
            }
            continue;
        }
        is_open &= !token.starts_with('(');
        let is_next = !firms.is_empty() && NEXT.contains(&&*before);
        if word.starts_with(char::is_uppercase) && (FOR.contains(&&*before) || is_next) {
            let may_be_office = |word: &str| is_one || is_loaded(word) || is_in(&["office"], word);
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

/// Whether a firm is the employer itself, which a job board may write as 1 word: "extremenetworks".
fn is_own(firm: &str, own: &Said) -> bool {
    let firm = Said::new(firm);
    let is_joined = firm.key().replace(' ', "") == own.key().replace(' ', "");
    is_joined || firm.each().next().is_some_and(|word| own.has(word))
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
/// 1 of them is `own`, the employer of the form, and the resume has jobs and names none of the firms in any
/// way. `None` leaves it to the candidate.
pub(super) fn worked_for(
    firms: &[String],
    own: &Said,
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
    let held: Vec<&String> = jobs.iter().filter(is_at).collect();
    if !held.is_empty() {
        let yes = !is_now || held.iter().any(|job| Span::of(job).is_open);
        return Some((yes, Passage(())));
    }
    let may_be = |firm: &String| {
        let mut parts = jobs.iter().flat_map(parts);
        resume.has(short(firm).key()) || parts.any(|part| is_near(firm, &part))
    };
    let is_settled =
        !jobs.is_empty() && firms.iter().any(|firm| is_own(firm, own)) && !firms.iter().any(may_be);
    is_settled.then_some((false, Passage(())))
}

/// Whether `text` has a word, or the same word with or without an "s" at its end.
pub(super) fn has_word(text: &Said, word: &str) -> bool {
    let one = word.strip_suffix('s').unwrap_or(word);
    [word, one, &format!("{word}s")]
        .iter()
        .any(|word| text.has(word))
}

/// Whether an answer says no. The resume never proves that.
pub(in crate::apply) fn is_no(answer: &str) -> bool {
    let first = Said::new(answer).each().next().map(str::to_owned);
    first.is_some_and(|word| ["no", "none", "never", "not"].contains(&&*word))
}

/// The proof that `evidence` is a part of 1 line of `own`, that it names what the question names, and that
/// it holds a text answer whole, or each number and degree of an option. Else the reason, for a model.
pub(in crate::apply) fn proven(
    evidence: &str,
    question: &str,
    (answer, options): (&str, &[String]),
    own: &[&str],
) -> Result<Passage, String> {
    let (passage, asked, said) = (Said::new(evidence), Said::new(question), Said::new(answer));
    let mut lines = own.iter().flat_map(|text| text.lines());
    if passage.key().is_empty() || !lines.any(|line| Said::new(line).has(passage.key())) {
        return Err("`evidence` is not a part of 1 line of the resume or the facts".to_owned());
    }
    let is_plain = |word: &&str| {
        let classes = ["glue", "work", "role", "skill", "choice", "unit", NUMBERS];
        is_in(&classes, word) || Level::of(word).is_some()
    };
    let is_there = |word: &&str| has_word(&passage, word);
    let mut named = asked.each().filter(|word| !is_plain(word)).peekable();
    let is_named = match asked.has_any(&EITHER) {
        true => named.peek().is_none() || named.any(|word| word.len() > 1 && is_there(&word)),
        false => named.all(|word| is_there(&word)),
    };
    if !is_named {
        return Err("`evidence` does not name what the question asks for".to_owned());
    }
    let levels = question
        .split([',', '/'])
        .flat_map(|part| part.split(" or "));
    let levels = levels.filter_map(Level::of);
    let least = match asked.has("or") {
        true => levels.min(),
        false => levels.max(),
    };
    let level = Level::of(evidence);
    if level < least || Level::of(answer).is_some_and(|own| level != Some(own)) {
        return Err("`evidence` states another degree".to_owned());
    }
    let counts = |said: &Said| -> Vec<u32> {
        let counts = said.each().filter_map(|word| word.parse().ok());
        counts
            .filter(|count| !(1950..=2100).contains(count))
            .collect()
    };
    let words: Vec<&str> = passage.each().collect();
    let of_years = words.windows(2).filter(|pair| YEARS.contains(&pair[1]));
    let of_years: Vec<&str> = of_years.map(|pair| pair[0]).collect();
    let stated = match asked.has_any(&YEARS) {
        true => counts(&Said::new(&of_years.join(" "))),
        false => counts(&passage),
    };
    if let Some(wanted) = counts(&asked).into_iter().max()
        && stated.iter().all(|count| *count < wanted)
    {
        return Err(format!("`evidence` states no number of {wanted} or more"));
    }
    let numbers = counts(&said);
    let is_said = match options.is_empty() {
        true => {
            let is_count = asked.has_any(&["how many", "years of"]);
            let is_level = level.is_some() && Level::of(answer) == level && said.count() < 3;
            let mut words = asked.each();
            let is_yes =
                said.is("yes") && words.next().is_some_and(|word| ASKS_YES.contains(&word));
            (passage.has(said.key()) || is_yes || is_level)
                && numbers.iter().all(|number| stated.contains(number))
                && (!is_count || !numbers.is_empty())
        }
        false => {
            let picks = |count: &u32| Want::Number(f64::from(*count)).among(options);
            let picks = |count| picks(count).is_some_and(|at| options[at] == answer);
            numbers.is_empty() || stated.iter().any(picks)
        }
    };
    match is_said {
        true => Ok(Passage(())),
        false => Err(format!("`evidence` does not say \"{answer}\"")),
    }
}
