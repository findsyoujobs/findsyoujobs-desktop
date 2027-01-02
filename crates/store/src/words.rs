use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;
use uuid::Uuid;

/// The most signs that `job_split_text` holds as 1 word. A longer word is a phrase of them.
const LONGEST_RUN: usize = 4;

/// Adds the SQL functions `split_signs`, `split_word` and `made_at`. The triggers of `jobs` call the first, so a connection
/// that writes a job needs it.
pub fn add_functions(db: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS;
    db.create_scalar_function("split_signs", 1, flags, |context| {
        Ok(split_signs(&context.get::<String>(0)?))
    })?;
    db.create_scalar_function("split_word", 1, flags, |context| {
        Ok(split_word(&context.get::<String>(0)?))
    })?;
    db.create_scalar_function("made_at", 1, flags, |context| {
        Ok(made_at(&context.get::<String>(0)?))
    })
}

/// When the app made an id, in milliseconds since the Unix epoch. Only a UUIDv7 says it.
fn made_at(id: &str) -> Option<i64> {
    let (seconds, nanos) = Uuid::parse_str(id).ok()?.get_timestamp()?.to_unix();
    i64::try_from(seconds * 1_000 + u64::from(nanos / 1_000_000)).ok()
}

/// What `job_split_text` holds of a text: each sign outside ASCII as a word of its own, so "Pythonの実践" holds
/// "Python", "の", "実" and "践". Then each run of 2 to 4 signs as 1 word, so "für" is 1 lookup. A word with a raised
/// or lowered digit is there with the plain digit too, because a search for "m²" asks for "m2". `None` when the text
/// has no letter outside ASCII, since the index `job_text` finds each of its words.
fn split_signs(text: &str) -> Option<String> {
    let is_other = |sign: char| !sign.is_ascii() && !is_punctuation(sign);
    text.contains(is_other).then(|| {
        let mut split = apart(text);
        for word in text.split(is_mark).filter(|word| !word.is_ascii()) {
            let plain: String = word.chars().map(plain_digit).collect();
            if plain != word {
                split.push(' ');
                split.push_str(&apart(&plain));
            }
            let starts = starts(word);
            for length in 2..=LONGEST_RUN {
                split.push(' ');
                split.extend(runs(word, &starts, length));
            }
        }
        split
    })
}

/// The phrase that finds a typed word in `job_split_text`.
fn split_word(word: &str) -> String {
    if word.contains(is_mark) {
        return apart(word);
    }
    let starts = starts(word);
    if starts.len() <= LONGEST_RUN + 1 {
        return word.to_owned();
    }
    runs(word, &starts, LONGEST_RUN).collect()
}

fn plain_digit(sign: char) -> char {
    let digit = match sign {
        '¹' => 1,
        '²' => 2,
        '³' => 3,
        '⁰' | '⁴'..='⁹' => u32::from(sign) - u32::from('⁰'),
        '₀'..='₉' => u32::from(sign) - u32::from('₀'),
        _ => return sign,
    };
    char::from_digit(digit, 10).unwrap_or(sign)
}

fn is_mark(sign: char) -> bool {
    !sign.is_alphanumeric()
}

/// The text with a space on both sides of each sign outside ASCII.
fn apart(text: &str) -> String {
    let mut apart = String::with_capacity(text.len() * 2);
    for sign in text.chars() {
        if sign.is_ascii() {
            apart.push(sign);
        } else {
            apart.extend([' ', sign, ' ']);
        }
    }
    apart
}

/// Where each sign of a word starts, then where the word ends. Letters from a to z and digits that touch are 1
/// sign, so "größe" has "gr", "ö", "ß" and "e".
fn starts(word: &str) -> Vec<usize> {
    let bytes = word.as_bytes();
    let is_start = |at: &usize| *at == 0 || !(bytes[at - 1].is_ascii() && bytes[*at].is_ascii());
    let signs = word.char_indices().map(|(at, _)| at).filter(is_start);
    signs.chain([word.len()]).collect()
}

/// Each run of `length` signs in a word, with a space after each.
fn runs<'a>(word: &'a str, starts: &'a [usize], length: usize) -> impl Iterator<Item = &'a str> {
    starts
        .windows(length + 1)
        .flat_map(move |run| [&word[run[0]..run[length]], " "])
}

/// The marks outside ASCII that most English postings have. Each ends a word in both indexes.
fn is_punctuation(sign: char) -> bool {
    matches!(sign, '\u{a0}'..='\u{a9}' | '\u{ab}'..='\u{b1}' | '\u{b7}' | '\u{bb}' | '\u{bf}'
        | '\u{2000}'..='\u{2064}' | '\u{20a0}'..='\u{20b9}' | '\u{2122}' | '\u{2190}'..='\u{21ff}'
        | '\u{2500}'..='\u{25ff}')
}
