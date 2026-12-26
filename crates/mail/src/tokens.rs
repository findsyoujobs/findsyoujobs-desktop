use findsyoujobs_sources::words::fold;

/// 1 word of a text, and what stands between it and the word before it.
pub struct Token<'a> {
    pub word: &'a str,
    pub folded: String,
    pub gap: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Kana,
    Han,
    Other,
}

fn script(letter: char) -> Option<Script> {
    match letter {
        '\u{3041}'..='\u{309f}' => Some(Script::Other),
        '\u{30a0}'..='\u{30ff}' => Some(Script::Kana),
        '\u{3400}'..='\u{9fff}' => Some(Script::Han),
        '\u{900}'..='\u{963}' => Some(Script::Other),
        letter if letter.is_alphanumeric() => Some(Script::Other),
        _ => None,
    }
}

fn is_hiragana(letter: char) -> bool {
    ('\u{3041}'..='\u{309f}').contains(&letter)
}

/// The words of a text. Japanese and Chinese put no space between words, so a word also ends where
/// the script changes, as after the name in "Tidelineへのご応募".
pub fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut found: Vec<Token<'_>> = Vec::new();
    let (mut start, mut end, mut last) = (0, 0, None);
    let mut close = |start: usize, end: usize, gap_from: &mut usize| {
        if start < end {
            let word = &text[start..end];
            found.push(Token {
                word,
                folded: fold(word),
                gap: &text[*gap_from..start],
            });
            *gap_from = end;
        }
    };
    let mut gap_from = 0;
    for (at, letter) in text.char_indices() {
        let now = script(letter).map(|script| (script, is_hiragana(letter)));
        if now.is_none() || (last.is_some() && now != last) {
            close(start, end, &mut gap_from);
            start = at;
        }
        if now.is_some() {
            if last.is_none() {
                start = at;
            }
            end = at + letter.len_utf8();
        } else {
            start = end;
        }
        last = now;
    }
    close(start, end, &mut gap_from);
    found
}

/// Words that stand before a name: "applying to Acme", "your Acme application".
const LEAD: &[&str] = &[
    "al", "at", "bei", "beim", "bij", "by", "chez", "con", "da", "de", "do", "en", "for", "from",
    "fur", "na", "para", "per", "pour", "presso", "przy", "pri", "to", "van", "via", "von", "voor",
    "w", "with", "your", "в", "для", "из", "от",
];

/// Words that stand after a name and are no part of it: "Acme Careers", "Acme Hiring Team".
const FOLLOW: &[&str] = &[
    "ag",
    "application",
    "applications",
    "assessment",
    "bewerbung",
    "candidate",
    "candidature",
    "career",
    "careers",
    "co",
    "corp",
    "corporation",
    "gmbh",
    "hiring",
    "hr",
    "inc",
    "interview",
    "job",
    "jobs",
    "llc",
    "ltd",
    "offer",
    "people",
    "recruiter",
    "recruiting",
    "recruitment",
    "talent",
    "team",
    "update",
    "workday",
    "人事",
    "人事部",
    "採用",
    "採用担当",
    "招聘",
    "チーム",
];

/// Endings that say what kind of company it is.
const LEGAL: &[&str] = &[
    "ab",
    "ag",
    "bv",
    "co",
    "corp",
    "corporation",
    "gmbh",
    "inc",
    "incorporated",
    "limited",
    "llc",
    "llp",
    "ltd",
    "nv",
    "oy",
    "plc",
    "private",
    "pty",
    "pvt",
    "sa",
    "sarl",
    "sas",
    "se",
    "spa",
    "srl",
    "株式会社",
    "有限会社",
];

/// The words that name a company, without the legal ending, or none for a company with no name.
pub fn company_key(company: &str) -> Vec<String> {
    let mut words: Vec<String> = tokens(company)
        .into_iter()
        .map(|token| token.folded)
        .collect();
    while words.len() > 1 && words.last().is_some_and(|word| is(LEGAL, word)) {
        words.pop();
    }
    if words.len() > 1
        && words
            .first()
            .is_some_and(|word| is(LEGAL, word) || word == "the")
    {
        words.remove(0);
    }
    words
}

fn is(words: &[&str], word: &str) -> bool {
    words.contains(&word)
}

fn is_capital(word: &str) -> bool {
    word.starts_with(|letter: char| letter.is_uppercase() || letter.is_numeric())
}

fn is_cased(word: &str) -> bool {
    word.starts_with(|letter: char| {
        letter.is_lowercase() || letter.is_uppercase() || letter.is_numeric()
    })
}

/// Whether the gap joins 2 words into 1 name, as in "Acme-Labs" or "acme.io".
fn joins(gap: &str) -> bool {
    matches!(gap, "-" | "." | "&" | "_" | "+" | "@" | " & " | " + ")
}

fn parts(gap: &str) -> bool {
    !joins(gap) && !gap.trim().is_empty()
}

/// Where a text names what `key` spells, and nothing longer: "Acme" is in "applying to Acme" and not
/// in "applying to Acme Labs". `is_name` says that it starts with a capital, so "a remote job" does
/// not name the company Remote.
pub fn names(text: &[Token<'_>], key: &[String], is_name: bool) -> Option<usize> {
    if key.is_empty() {
        return None;
    }
    let spelled = text.windows(key.len()).enumerate();
    let mut spelled = spelled.filter(|(_, words)| {
        words
            .iter()
            .zip(key)
            .all(|(token, word)| token.folded == *word)
    });
    let found = spelled.find(|(at, words)| {
        let Some(first) = words.first() else {
            return false;
        };
        let before = at.checked_sub(1).and_then(|at| text.get(at));
        let after = text.get(at + key.len());
        let is_led = before.is_some_and(|token| is(LEAD, &token.folded) || !is_cased(token.word));
        let starts = before.is_none() || parts(first.gap);
        let ends = after.is_none_or(|next| {
            parts(next.gap)
                || next.gap.is_empty()
                || (!joins(next.gap) && (is(FOLLOW, &next.folded) || !is_cased(next.word)))
        });
        let goes_on = after.is_some_and(|next| !joins(next.gap) && !is_capital(next.word));
        let is_written = !is_name || is_capital(first.word) || !is_cased(first.word);
        is_written && ((starts && ends) || (is_led && !joins(first.gap) && (ends || goes_on)))
    });
    found.map(|(at, _)| at)
}

/// Whether a sender calls itself by this name: "Acme", "Acme Hiring Team" or "Jane from Acme".
pub fn signs_as(sender: &str, key: &[String]) -> bool {
    let sender = tokens(sender);
    names(&sender, key, false).is_some_and(|at| {
        let after = sender.get(at + key.len()..).unwrap_or_default();
        after.iter().all(|token| {
            is(FOLLOW, &token.folded)
                || is(
                    &[
                        "acquisition",
                        "experience",
                        "noreply",
                        "no",
                        "reply",
                        "notifications",
                    ],
                    &token.folded,
                )
        }) || after.first().is_some_and(|token| parts(token.gap))
    })
}

/// Whether a text names this job title and no longer one: "the Backend Engineer role", and not "the
/// Senior Backend Engineer role".
pub fn is_title_in(text: &[Token<'_>], title: &[String]) -> bool {
    if title.is_empty() {
        return false;
    }
    text.windows(title.len()).enumerate().any(|(at, words)| {
        let is_spelled = words
            .iter()
            .zip(title)
            .all(|(token, word)| token.folded == *word);
        let is_written = |token: &Token<'_>| is_capital(token.word) || !is_cased(token.word);
        let stops = |gap: &str, word: &str| parts(gap) || (!joins(gap) && !is_capital(word));
        let before = at.checked_sub(1).and_then(|at| text.get(at));
        is_spelled
            && words.first().is_some_and(|first| {
                is_written(first) && before.is_none_or(|before| stops(first.gap, before.word))
            })
            && text
                .get(at + title.len())
                .is_none_or(|next| stops(next.gap, next.word))
    })
}
