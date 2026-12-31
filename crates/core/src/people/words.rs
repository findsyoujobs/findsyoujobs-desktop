use findsyoujobs_store::people::{Pitch, Role};

/// The most characters that a note of an invite holds.
pub(super) const MOST_NOTE: usize = 200;

/// How an ask can open. Each one draws its own, so no 1 sentence repeats across the people who get them.
const OPENERS: [&str; 6] = [
    "I would like to get a referral for the role of {role} at {company}.",
    "I am applying for the role of {role} at {company} and would like to get a referral.",
    "Would you be open to referring me for the role of {role} at {company}?",
    "I am looking for a referral for the role of {role} at {company}.",
    "Could I ask you for a referral for the role of {role} at {company}?",
    "I hope to get a referral for the role of {role} at {company}.",
];

/// How the message after an accept can go on from the note.
const MORE: [&str; 6] = [
    "To add to my note, this is my closest work to the role of {role}:",
    "My note was short, so here is my closest work to the role of {role}:",
    "There was no room in my note for this. It is my closest work to the role of {role}:",
    "Of all I have worked on, this is the closest to the role of {role}:",
    "This is the work I have done that fits the role of {role} best:",
    "For the role of {role}, this is my most relevant work:",
];

/// The job and the person that an ask is about.
#[derive(Clone, Copy)]
pub(super) struct About<'a> {
    pub name: &'a str,
    pub title: &'a str,
    pub company: &'a str,
    pub pitch: &'a Pitch,
}

/// A number that picks 1 sentence of a pool.
pub(super) fn draw() -> usize {
    fastrand::usize(..OPENERS.len() * MORE.len())
}

fn opener(draw: usize, title: &str, company: &str) -> String {
    let opener = OPENERS[draw % OPENERS.len()];
    opener
        .replace("{role}", title)
        .replace("{company}", company)
}

/// The note of an invite. What is too long gives way in this order: the experience, the sentence about
/// it, and the end of the title.
pub(super) fn note(about: About<'_>, draw: usize) -> String {
    let About { pitch, .. } = about;
    let hi = format!("Hi {},", first_name(about.name));
    let (full, short) = (about.title.trim(), short_title(about.title));
    let company = about.company.trim();
    let mut experience: Vec<&str> = pitch.experience.split_whitespace().collect();
    let employer = &pitch.employer;
    for title in [full, short] {
        let ask = format!("{hi} {}", opener(draw, title, company));
        let mut words = experience.clone();
        while !words.is_empty() {
            let what = words.join(" ");
            let what = what.trim_end_matches(',');
            let whole = format!("{ask} I have relevant experience in {what} at {employer}.");
            if fits(&whole) {
                return whole;
            }
            words.pop();
            while words.last().is_some_and(|word| JOINS.contains(word)) {
                words.pop();
            }
        }
    }
    experience.clear();
    for title in [full, short] {
        let ask = format!("{hi} {}", opener(draw, title, company));
        if fits(&ask) {
            return ask;
        }
    }
    let mut words: Vec<&str> = short.split_whitespace().collect();
    loop {
        words.pop();
        let ask = format!("{hi} {}", opener(0, &words.join(" "), company));
        if fits(&ask) || words.len() < 2 {
            return ask.chars().take(MOST_NOTE).collect();
        }
    }
}

/// The ask as a message, which has no limit.
pub(super) fn message(about: About<'_>, draw: usize, is_accept: bool) -> String {
    let first = first_name(about.name);
    let hi = if is_accept {
        format!("Hi {first}, thanks for connecting.")
    } else {
        format!("Hi {first},")
    };
    let Pitch {
        experience,
        employer,
        ..
    } = about.pitch;
    format!(
        "{hi} {} I have relevant experience in {experience} at {employer}. \
         Happy to send my resume if that helps.",
        opener(draw, about.title.trim(), about.company.trim())
    )
}

/// The message to a person who accepted an invite whose note had the ask.
pub(super) fn more(about: About<'_>, draw: usize) -> String {
    let detail = about.pitch.detail.trim().trim_end_matches('.');
    let more = MORE[draw % MORE.len()].replace("{role}", short_title(about.title));
    format!(
        "Hi {}, thanks for connecting. {more} {detail}. Happy to send my resume if that helps.",
        first_name(about.name),
    )
}

/// Words that can't end a phrase.
const JOINS: [&str; 14] = [
    "and", "or", "of", "for", "with", "in", "on", "over", "at", "to", "from", "the", "a", "an",
];

/// A text with every line break and row of spaces as 1 space. A site can send a message at a line break.
pub(super) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fits(note: &str) -> bool {
    note.encode_utf16().count() <= MOST_NOTE
}

/// How to greet a person. A name such as "G Arun Kumar" starts with an initial, so its first word is no
/// name to greet by.
pub(super) fn first_name(name: &str) -> &str {
    let name = name.trim();
    match name.split_whitespace().next() {
        Some(first) if first.trim_matches('.').chars().count() > 2 => first,
        _ => name,
    }
}

/// A title with no team, place or level behind it.
fn short_title(title: &str) -> &str {
    let ends = [" - ", " \u{2013} ", " \u{2014} ", " | ", " (", ", ", " / "];
    let end = ends.iter().filter_map(|end| title.find(end)).min();
    title[..end.unwrap_or(title.len())].trim()
}

const RECRUITERS: [&str; 7] = [
    "recruit",
    "talent",
    "sourcer",
    "human resources",
    "hiring for",
    "people operations",
    "staffing",
];
const LEADERS: [&str; 12] = [
    "vp",
    "svp",
    "evp",
    "avp",
    "ceo",
    "cto",
    "coo",
    "cfo",
    "cpo",
    "founder",
    "cofounder",
    "president",
];
const LEADER_PHRASES: [&str; 5] = [
    "head of",
    "chief",
    "vice president",
    "director",
    "partner at",
];
const MANAGERS: [&str; 4] = ["manager", "lead", "leads", "leading"];
/// Words of a title that say nothing of the trade.
const LEVELS: [&str; 22] = [
    "senior",
    "junior",
    "staff",
    "principal",
    "lead",
    "manager",
    "head",
    "associate",
    "intern",
    "graduate",
    "entry",
    "level",
    "team",
    "remote",
    "hybrid",
    "contract",
    "full",
    "time",
    "the",
    "and",
    "for",
    "with",
];

/// What a person does at the company for this job, from their own headline.
pub(super) fn role(headline: &str, title: &str) -> Role {
    let headline = headline.to_lowercase();
    let words = words(&headline);
    let has = |of: &[&str]| words.iter().any(|word| of.contains(word));
    let holds = |of: &[&str]| of.iter().any(|phrase| headline.contains(phrase));
    let title = title.to_lowercase();
    let is_same_trade = trades(&title).any(|trade| words.iter().any(|word| alike(word, trade)));
    if holds(&RECRUITERS) || has(&["hr"]) {
        Role::Recruiter
    } else if has(&MANAGERS) && is_same_trade {
        Role::HiringManager
    } else if has(&LEADERS) || holds(&LEADER_PHRASES) {
        Role::Leadership
    } else if is_same_trade {
        Role::Peer
    } else {
        Role::Other
    }
}

fn words(text: &str) -> Vec<&str> {
    let split = text.split(|letter: char| !letter.is_alphanumeric());
    split.filter(|word| !word.is_empty()).collect()
}

fn trades(title: &str) -> impl Iterator<Item = &str> {
    let words = words(title).into_iter();
    words.filter(|word| word.chars().count() > 2 && !LEVELS.contains(word))
}

/// Whether 2 words have the same stem, such as "engineer" and "engineering".
fn alike(one: &str, other: &str) -> bool {
    const STEM: usize = 6;
    let stem = |word: &str| word.chars().take(STEM).collect::<String>();
    one == other || (one.chars().count() >= STEM && stem(one) == stem(other))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pitch() -> Pitch {
        Pitch {
            experience: "payment ledgers".to_owned(),
            employer: "Corvid Labs".to_owned(),
            detail: "Rewrote the billing ledger that carries 2 million transactions a day."
                .to_owned(),
        }
    }

    fn about<'a>(name: &'a str, title: &'a str, company: &'a str, pitch: &'a Pitch) -> About<'a> {
        About {
            name,
            title,
            company,
            pitch,
        }
    }

    #[test]
    fn a_note_says_the_maintainers_words() {
        let pitch = pitch();
        let about = about(
            "Mira K.",
            "Backend Engineer, Payments",
            "Lumen Health",
            &pitch,
        );
        assert_eq!(
            note(about, 0),
            "Hi Mira, I would like to get a referral for the role of Backend Engineer, Payments at \
             Lumen Health. I have relevant experience in payment ledgers at Corvid Labs."
        );
    }

    #[test]
    fn a_note_never_passes_200_characters_whatever_it_is_about() {
        let long = "word ".repeat(60);
        let mut pitch = pitch();
        for experience in [
            "payment ledgers",
            "retrieval agents, event pipelines and search",
            &long,
        ] {
            pitch.experience = experience.to_owned();
            for title in [
                "Engineer",
                "Senior Staff Engineer, Billing (Platform) - Pune",
                &long,
            ] {
                for company in [
                    "Lumen",
                    "The Very Long Name Of A Company With Many Words",
                    &long,
                ] {
                    for draw in 0..OPENERS.len() {
                        let note = note(about("Mira K.", title, company, &pitch), draw);
                        assert!(note.starts_with("Hi Mira, "), "{note}");
                        assert!(fits(&note), "{note}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_long_experience_gives_way_first_and_ends_on_a_whole_word() {
        let pitch = Pitch {
            experience: "retrieval agents, event pipelines and search over large archives"
                .to_owned(),
            ..pitch()
        };
        let note = note(
            about(
                "Mira K.",
                "Backend Engineer, Payments",
                "Lumen Health",
                &pitch,
            ),
            0,
        );
        assert!(
            note.ends_with(
                "I have relevant experience in retrieval agents, event pipelines and search at Corvid Labs."
            ),
            "{note}"
        );
    }

    #[test]
    fn every_opener_names_the_role_and_the_company() {
        let pitch = pitch();
        let about = about("Mira K.", "Engineer", "Lumen", &pitch);
        let mut notes: Vec<_> = (0..OPENERS.len()).map(|draw| note(about, draw)).collect();
        assert!(
            notes
                .iter()
                .all(|note| note.contains("the role of Engineer at Lumen"))
        );
        notes.sort();
        notes.dedup();
        assert_eq!(notes.len(), OPENERS.len());
        let mut messages: Vec<_> = (0..MORE.len()).map(|draw| more(about, draw)).collect();
        assert!(
            messages
                .iter()
                .all(|one| one.contains("the role of Engineer"))
        );
        messages.sort();
        messages.dedup();
        assert_eq!(messages.len(), MORE.len());
    }

    #[test]
    fn a_message_after_an_accept_thanks_and_adds_what_the_note_did_not_say() {
        let pitch = pitch();
        let about = about(
            "Jonas B.",
            "Backend Engineer, Payments",
            "Lumen Health",
            &pitch,
        );
        assert_eq!(
            more(about, 0),
            "Hi Jonas, thanks for connecting. To add to my note, this is my closest work to the role of \
             Backend Engineer: Rewrote the billing ledger that carries 2 million transactions a day. \
             Happy to send my resume if that helps."
        );
        assert!(message(about, 0, true).starts_with(
            "Hi Jonas, thanks for connecting. I would like to get a referral for the role of"
        ));
        assert!(message(about, 0, false).starts_with("Hi Jonas, I would like to get a referral"));
    }

    #[test]
    fn a_name_that_starts_with_an_initial_is_greeted_whole() {
        for (name, first) in [
            ("Mira Kapoor", "Mira"),
            ("G Arun Kumar", "G Arun Kumar"),
            ("K. Rao", "K. Rao"),
            ("Li Wei", "Li Wei"),
            ("  Asha  ", "Asha"),
            ("\u{674e}\u{5c0f}\u{9f99}", "\u{674e}\u{5c0f}\u{9f99}"),
        ] {
            assert_eq!(first_name(name), first);
        }
    }

    #[test]
    fn a_headline_says_what_a_person_does_for_this_job() {
        let title = "Senior Software Engineer, Payments";
        for (headline, is) in [
            ("Staff Engineer at Kelpie Pay", Role::Peer),
            ("Engineering Manager, Payments", Role::HiringManager),
            ("Tech Lead, software", Role::HiringManager),
            ("Technical Recruiter at Kelpie Pay", Role::Recruiter),
            ("HR Business Partner", Role::Recruiter),
            ("VP of Engineering", Role::Leadership),
            ("Head of Payments", Role::Leadership),
            ("Marketing Manager", Role::Other),
            ("Designer at Kelpie Pay", Role::Other),
            ("", Role::Other),
        ] {
            assert_eq!(role(headline, title), is, "{headline}");
        }
    }
}
