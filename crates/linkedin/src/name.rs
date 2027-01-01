use unicode_normalization::UnicodeNormalization;

const TITLES: [&str; 7] = ["dr", "mba", "mr", "mrs", "ms", "phd", "prof"];

fn parts(name: &str) -> Vec<String> {
    let bare = |word: &str| -> String {
        let letters = word.chars().filter(|sign| sign.is_alphanumeric());
        letters.collect::<String>().to_lowercase()
    };
    let words = name.split_whitespace().map(bare);
    words
        .filter(|word| !word.is_empty() && !TITLES.contains(&word.as_str()))
        .collect()
}

/// Whether both names can only be 1 person's. 1 of them can have titles, or names in its middle, that the
/// other has not.
pub(crate) fn is_same_person(one: &str, other: &str) -> bool {
    let (one, other): (String, String) = (one.nfc().collect(), other.nfc().collect());
    if one == other {
        return true;
    }
    let (one, other) = match (one.split_once(','), other.split_once(',')) {
        (Some((one, _)), None) => (parts(one), parts(&other)),
        (None, Some((other, _))) => (parts(&one), parts(other)),
        _ => (parts(&one), parts(&other)),
    };
    let (short, long) = if one.len() < other.len() {
        (one, other)
    } else {
        (other, one)
    };
    let has_ends = short.first() == long.first() && short.last() == long.last();
    let mut rest = long.iter();
    short.len() > 1 && has_ends && short.iter().all(|part| rest.any(|other| other == part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r12_10_only_a_title_or_a_middle_name_makes_no_other_person() {
        for (stored, shown) in [
            ("Rhea Nair", "Rhea Nair"),
            ("Rhea", "Rhea"),
            ("Rhea Nair", "Rhea Kiran Nair"),
            ("Rhea Kiran Nair", "Rhea Nair"),
            ("Rhea Nair", "Dr. Rhea Nair, Ph.D."),
            ("Rhea Nair, PMP", "Rhea Nair"),
            ("rhea  nair", "Rhea Nair 🚀"),
            ("Zoë O'Neil", "Prof. Zoë O'Neil"),
            ("José García", "Jose\u{301} Garci\u{301}a"),
            ("José", "Jose\u{301}"),
        ] {
            assert!(is_same_person(stored, shown), "{stored} and {shown}");
            assert!(is_same_person(shown, stored), "{shown} and {stored}");
        }
        for (stored, shown) in [
            ("Rhea Nair", "Dev Patel"),
            ("Rhea Nair", "Rhea Patel"),
            ("Rhea Nair", "Dev Nair"),
            ("Rhea Nair", "Rhea Nair Kumar"),
            ("Rhea Nair", "Nair Rhea"),
            ("Rhea Nair", "Rhea N."),
            ("Rhea", "Rhea Nair"),
            ("Rhea", "Dr. Rhea"),
            ("Nair, Rhea", "Nair, Dev"),
            ("Van Der Berg, Rhea", "Van Der Berg, Dev"),
            ("Rhea Kiran Nair", "Rhea Asha Nair"),
            ("José García", "Jose Garcia"),
            ("Ahmet Can Er", "Ahmet Can"),
            ("Ahmet Er", "Ahmet Yilmaz"),
            ("🚀", "🔥"),
            ("Rhea Nair", ""),
        ] {
            assert!(!is_same_person(stored, shown), "{stored} and {shown}");
            assert!(!is_same_person(shown, stored), "{shown} and {stored}");
        }
    }
}
