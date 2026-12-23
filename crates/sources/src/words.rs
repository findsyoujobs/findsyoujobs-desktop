use icu_normalizer::ComposingNormalizerBorrowed;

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
