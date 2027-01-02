//! The degree that a line of a resume or an option of a form names.

use std::cmp::Reverse;

/// How high a degree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    School,
    Diploma,
    Associate,
    Bachelor,
    Master,
    Doctor,
}

/// A degree, such as a master's or an MBA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Degree {
    pub level: Level,
    /// The kinds of that level that the text names, such as "mba". None where it names the level alone.
    pub kinds: Vec<&'static str>,
}

/// A level, a kind of it and what texts call that kind. A short name in capitals counts only in capitals.
const NAMES: [(Level, &str, &str); 36] = [
    (
        Level::Doctor,
        "",
        "doctorate|doctorates|doctoral|doctor of|doctor s degree",
    ),
    (
        Level::Doctor,
        "phd",
        "phd|ph d|dphil|d phil|doctor of philosophy",
    ),
    (Level::Doctor, "md", "MD|m d|doctor of medicine"),
    (Level::Doctor, "jd", "JD|j d|juris doctor|doctor of law"),
    (Level::Doctor, "edd", "edd|ed d|doctor of education"),
    (
        Level::Doctor,
        "dba",
        "dba|doctor of business administration",
    ),
    (Level::Master, "", "master|masters"),
    (
        Level::Master,
        "mba",
        "mba|m b a|master of business administration|master s in business administration",
    ),
    (
        Level::Master,
        "ms",
        "MS|m s|msc|m sc|master of science|masters of science|master s of science",
    ),
    (Level::Master, "ma", "MA|m a|master of arts"),
    (Level::Master, "mtech", "mtech|m tech|master of technology"),
    (
        Level::Master,
        "me",
        "ME|m e|meng|m eng|master of engineering",
    ),
    (
        Level::Master,
        "mca",
        "mca|m c a|master of computer applications",
    ),
    (Level::Master, "mcom", "mcom|m com|master of commerce"),
    (Level::Master, "med", "m ed|master of education"),
    (Level::Master, "mfa", "mfa|m f a|master of fine arts"),
    (Level::Master, "llm", "llm|ll m|master of laws"),
    (Level::Master, "mph", "mph|m p h|master of public health"),
    (Level::Bachelor, "", "bachelor|bachelors"),
    (
        Level::Bachelor,
        "bs",
        "BS|b s|bsc|b sc|bachelor of science|bachelors of science|bachelor s of science",
    ),
    (Level::Bachelor, "ba", "BA|b a|bachelor of arts"),
    (
        Level::Bachelor,
        "btech",
        "btech|b tech|bachelor of technology",
    ),
    (
        Level::Bachelor,
        "be",
        "BE|b e|beng|b eng|bachelor of engineering",
    ),
    (
        Level::Bachelor,
        "bca",
        "bca|b c a|bachelor of computer applications",
    ),
    (Level::Bachelor, "bcom", "bcom|b com|bachelor of commerce"),
    (
        Level::Bachelor,
        "bba",
        "bba|b b a|bachelor of business administration",
    ),
    (Level::Bachelor, "bed", "b ed|bachelor of education"),
    (Level::Bachelor, "bfa", "bfa|b f a|bachelor of fine arts"),
    (Level::Bachelor, "llb", "llb|ll b|bachelor of laws"),
    (Level::Bachelor, "mbbs", "mbbs|m b b s|bachelor of medicine"),
    (
        Level::Associate,
        "",
        "associates|associate s|associate degree|associate of|associate in",
    ),
    (Level::Diploma, "", "diploma"),
    (
        Level::Diploma,
        "pg",
        "postgraduate diploma|post graduate diploma|pg diploma|pgdm|pgd",
    ),
    (
        Level::School,
        "",
        "high school|high school diploma|secondary|secondary school",
    ),
    (
        Level::School,
        "12th",
        "12th|hsc|higher secondary|senior secondary",
    ),
    (Level::School, "10th", "10th|ssc|matriculation"),
];
/// The short names that count only in capitals.
const CODES: [&str; 8] = ["BA", "BE", "BS", "JD", "MA", "MD", "ME", "MS"];
/// The codes that are a state of the United States too, as in "Cambridge, MA 02139".
const STATES: [&str; 4] = ["MA", "MD", "ME", "MS"];
/// What an option may say beside the degree and still say no more than it.
const AROUND: [&str; 14] = [
    "a",
    "college",
    "degree",
    "degrees",
    "equivalent",
    "ged",
    "level",
    "of",
    "or",
    "postgraduate",
    "s",
    "the",
    "undergraduate",
    "university",
];
/// Stands where a degree was, so that the words around it do not meet.
const TAKEN: &str = ".";

/// The words of a text, each code in capitals and the rest in lowercase, with a space at each end.
fn said(text: &str) -> String {
    let is_shouted = !text.chars().any(char::is_lowercase);
    let mut said = String::from(" ");
    for (at, part) in text.split(',').enumerate() {
        let mut words: Vec<&str> = part
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect();
        let is_state = at > 0
            && words.first().is_some_and(|word| STATES.contains(word))
            && words
                .get(1)
                .is_none_or(|next| !next.starts_with(char::is_alphabetic));
        if is_state {
            words.remove(0);
        }
        for word in words {
            let is_plain_word = is_shouted && ["BE", "ME"].contains(&word);
            match CODES.contains(&word) && !is_plain_word {
                true => said.push_str(word),
                false => said.push_str(&word.to_lowercase()),
            }
            said.push(' ');
        }
    }
    said
}

/// The degrees that a text names, and the text without them.
fn read(text: &str) -> (Vec<(Level, &'static str)>, String) {
    let mut rest = said(text);
    let is_certificate = rest.contains(" certif") || rest.contains(" scrum ");
    let names = NAMES
        .iter()
        .filter(|(_, kind, _)| !is_certificate || !kind.is_empty());
    let mut names: Vec<_> = names
        .flat_map(|(level, kind, names)| names.split('|').map(|name| (name, (*level, *kind))))
        .collect();
    names.sort_by_key(|(name, _)| Reverse(name.len()));
    let mut found = Vec::new();
    for (name, degree) in names {
        let name = format!(" {name} ");
        if rest.contains(&name) {
            rest = rest.replace(&name, &format!(" {TAKEN} "));
            if !found.contains(&degree) {
                found.push(degree);
            }
        }
    }
    (found, rest)
}

fn single(found: &[(Level, &'static str)]) -> Option<Degree> {
    let (level, _) = *found.first()?;
    let kinds = found.iter().map(|(_, kind)| *kind);
    let is_1_level = found.iter().all(|(other, _)| *other == level);
    is_1_level.then(|| Degree {
        level,
        kinds: kinds.filter(|kind| !kind.is_empty()).collect(),
    })
}

/// Whether a text names a degree, or several.
pub(super) fn names_a_degree(text: &str) -> bool {
    !read(text).0.is_empty()
}

impl Degree {
    /// The degree that a text names, or `None` when it names none or 2 of different levels.
    pub fn of(text: &str) -> Option<Self> {
        single(&read(text).0)
    }

    /// Whether this degree is what `other` says too. An MBA is a master's, and a master's is no MBA.
    pub fn is_also(&self, other: &Self) -> bool {
        let shares_kind = || self.kinds.iter().any(|kind| other.kinds.contains(kind));
        self.level == other.level && (other.kinds.is_empty() || shares_kind())
    }

    /// The option that says this degree and no more: the one that names its kind, or else the one that names its
    /// level alone. "Master of Business Administration" is a master's too, and no option for an MS.
    pub fn among(&self, options: &[String]) -> Option<usize> {
        let alone = |option: &String| {
            let (found, rest) = read(option);
            let mut around = rest.split_whitespace();
            let says_more = around.any(|word| word != TAKEN && !AROUND.contains(&word));
            single(&found).filter(|other| !says_more && self.is_also(other))
        };
        let fitting = options.iter().enumerate();
        let fitting = fitting.filter_map(|(at, option)| Some((at, alone(option)?)));
        let best = fitting.min_by_key(|(_, option)| option.kinds.is_empty());
        best.map(|(at, _)| at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Level::{Associate, Bachelor, Diploma, Doctor, Master, School};

    fn named(text: &str) -> Option<(Level, Vec<&'static str>)> {
        Degree::of(text).map(|degree| (degree.level, degree.kinds))
    }

    #[test]
    fn a_text_names_1_degree_or_none() {
        for (text, level, kinds) in [
            (
                "MS Statistics · Sep 2014 – May 2016, University of Harbourtown, Harbourtown, US",
                Master,
                &["ms"][..],
            ),
            (
                "BE Civil Engineering · Jul 2008 – Apr 2012",
                Bachelor,
                &["be"],
            ),
            (
                "B.Tech in Geology, Pune Institute, 2009 - 2013",
                Bachelor,
                &["btech"],
            ),
            ("Master’s in Robotics, 2020", Master, &[]),
            (
                "BS Physics, MIT, Cambridge, MA 02139, 2018",
                Bachelor,
                &["bs"],
            ),
            ("PhD Physics, MIT, Cambridge, MA", Doctor, &["phd"]),
            (
                "Associate of Science, Harold Prairie College, 2012",
                Associate,
                &[],
            ),
            ("Diploma in Mechanical Engineering, 2012", Diploma, &[]),
            (
                "Post Graduate Diploma in Management, IIM, 2018",
                Diploma,
                &["pg"],
            ),
            ("High School Diploma, 2012", School, &[]),
            (
                "Higher Secondary (12th), Delhi Public School, 2008 - 2010",
                School,
                &["12th"],
            ),
            ("TO BE AWARDED: MBA, 2027", Master, &["mba"]),
        ] {
            assert_eq!(named(text), Some((level, kinds.to_vec())), "{text}");
        }
        for text in [
            "University of Riverbend, IN",
            "Certificate in Data Science, Boston, MA, 2021",
            "AWS Certified Solutions Architect Associate, 2021",
            "Certified Scrum Master, 2020",
            "ABOUT ME AND WHAT I WILL BE",
            "BS and MS in Statistics, 2013 - 2018",
            "Dean's List, 2018",
        ] {
            assert_eq!(named(text), None, "{text}");
        }
    }

    /// Each menu is a real one: Greenhouse's, Notion's on Ashby, a JazzHR form's, Medspeed's on Jobvite, 2 on
    /// Lever.
    #[test]
    fn a_degree_gets_no_option_that_says_another_or_more() {
        let greenhouse = "Associate's Degree|Bachelor's Degree|Doctor of Medicine (M.D.)|Doctor of Philosophy (Ph.D.)|Engineer's Degree|High School|Juris Doctor (J.D.)|Master of Business Administration (M.B.A.)|Master's Degree|Other";
        let notion = "Undergraduate/Bachelors|Master's|PhD|MBA|Other";
        let jazz = "GED or Equivalent|High School|Some College|College - Associates|College - Bachelor of Arts|College - Bachelor of Fine Arts|College - Bachelor of Science|College - Master of Arts|College - Master of Science|College - Master of Fine Arts|College - Doctor of Medicine";
        let medspeed = "High School/GED|Technical Degree|Associates Degree|Bachelor's Degree|Master's Degree|Doctorate Degree|Not Specified";
        let bradstreet = "High school diploma or equivalent earned|Associate degree earned|Bachelor's degree earned|Graduate degree earned|Currently pursuing a graduate degree|Other";
        let levels = "Secondary school or equivalent|BSc or BA|Advanced degree (MS, MA, JD, MD, PhD, etc.)|Decline to self-identify";
        for (menu, degree, option) in [
            (greenhouse, "MS Statistics", Some("Master's Degree")),
            (greenhouse, "M.Tech Robotics", Some("Master's Degree")),
            (
                greenhouse,
                "MBA, IIM Pune",
                Some("Master of Business Administration (M.B.A.)"),
            ),
            (
                greenhouse,
                "Master's in Public Policy",
                Some("Master's Degree"),
            ),
            (
                greenhouse,
                "PhD Physics",
                Some("Doctor of Philosophy (Ph.D.)"),
            ),
            (greenhouse, "Juris Doctor", Some("Juris Doctor (J.D.)")),
            (greenhouse, "Doctor of Dental Surgery", None),
            (greenhouse, "Diploma in Mechanical Engineering", None),
            (greenhouse, "Associate of Arts", Some("Associate's Degree")),
            (greenhouse, "High School Diploma", Some("High School")),
            (notion, "BA History", Some("Undergraduate/Bachelors")),
            (notion, "MS Statistics", Some("Master's")),
            (notion, "Master of Business Administration", Some("MBA")),
            (jazz, "MS Statistics", Some("College - Master of Science")),
            (jazz, "M.Tech Robotics", None),
            (jazz, "BSc Physics", Some("College - Bachelor of Science")),
            (jazz, "BE Civil Engineering", None),
            (medspeed, "PhD Physics", Some("Doctorate Degree")),
            (
                medspeed,
                "12th, Delhi Public School",
                Some("High School/GED"),
            ),
            (bradstreet, "MS Statistics", None),
            (bradstreet, "B.Tech Robotics", None),
            (levels, "BSc Physics", Some("BSc or BA")),
            (levels, "B.Tech Robotics", None),
            (levels, "MS Statistics", None),
        ] {
            let options: Vec<String> = menu.split('|').map(str::to_owned).collect();
            let picked = Degree::of(degree).and_then(|degree| degree.among(&options));
            assert_eq!(
                picked.map(|at| options[at].as_str()),
                option,
                "{degree} in {menu}"
            );
        }
    }
}
