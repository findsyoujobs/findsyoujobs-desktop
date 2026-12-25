use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};

/// The text's words, lowercase and in 1 Unicode form. A character in `kept` counts as part of a word.
pub fn words(text: &str, kept: &[char]) -> Vec<String> {
    ComposingNormalizerBorrowed::new_nfkc()
        .normalize(text)
        .to_lowercase()
        .split(|letter: char| !letter.is_alphanumeric() && !kept.contains(&letter))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// The text in lowercase, with no accents and 1 space between words, so "Île-de-France" and
/// "ile-de-france" are the same name.
pub fn fold(text: &str) -> String {
    let plain: String = DecomposingNormalizerBorrowed::new_nfkd()
        .normalize(text)
        .chars()
        .filter(|letter| !('\u{300}'..='\u{36f}').contains(letter))
        .map(|letter| match letter {
            '\u{2010}'..='\u{2015}' => '-',
            letter => letter,
        })
        .collect();
    let plain = plain.to_lowercase();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}
