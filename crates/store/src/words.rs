use rusqlite::Connection;
use rusqlite::functions::FunctionFlags;

/// Adds the SQL function `split_signs`. The triggers of `jobs` call it, so a connection that writes a job needs it.
pub fn add_functions(db: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS;
    db.create_scalar_function("split_signs", 1, flags, |context| {
        Ok(split_signs(&context.get::<String>(0)?))
    })
}

/// The text with each sign outside ASCII as a word of its own, so "Pythonの実践" holds "Python", "の", "実" and
/// "践". `None` when the text has no letter outside ASCII, since the index `job_text` finds each of its words.
fn split_signs(text: &str) -> Option<String> {
    let is_other = |sign: char| !sign.is_ascii() && !is_punctuation(sign);
    text.contains(is_other).then(|| {
        let mut split = String::with_capacity(text.len() * 2);
        for sign in text.chars() {
            if sign.is_ascii() {
                split.push(sign);
            } else {
                split.extend([' ', sign, ' ']);
            }
        }
        split
    })
}

/// The marks outside ASCII that most English postings have. Each ends a word in both indexes.
fn is_punctuation(sign: char) -> bool {
    matches!(sign, '\u{a0}'..='\u{a9}' | '\u{ab}'..='\u{b1}' | '\u{b7}' | '\u{bb}' | '\u{bf}'
        | '\u{2000}'..='\u{2064}' | '\u{20a0}'..='\u{20b9}' | '\u{2122}' | '\u{2190}'..='\u{21ff}'
        | '\u{2500}'..='\u{25ff}')
}
