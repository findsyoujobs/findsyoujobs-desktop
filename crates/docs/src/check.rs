use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use crate::markdown::{after_bullet, is_section_title};

const RESUME_CHARS: usize = 400;
const PHONE_DIGITS: std::ops::RangeInclusive<usize> = 8..=15;
const YEARS: std::ops::RangeInclusive<u32> = 1950..=2049;
const MAX_CONNECTOR: usize = 16;

/// What the resume check found. `line` counts from 1 in the markdown, and is empty when the
/// finding is about the whole text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ResumeWarning")
)]
pub struct Warning {
    pub code: WarningCode,
    #[cfg_attr(feature = "schema", schemars(schema_with = "line_schema"))]
    pub line: Option<usize>,
}

/// The core always sends `line`, and a resume of 1 million bytes has fewer lines than a `u32` holds.
#[cfg(feature = "schema")]
fn line_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
    generator.subschema_for::<Option<u32>>()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ResumeWarningCode")
)]
#[serde(rename_all = "snake_case")]
pub enum WarningCode {
    /// The text does not read like a resume.
    NotAResume,
    /// The text has no heading and no bullet.
    Flat,
    /// The text gives orders to an AI.
    Instructions,
    NoEmail,
    NoPhone,
    /// A job does not say when it was.
    JobNoDates,
    /// A job ends before it starts.
    DatesBackwards,
    /// A job says nothing about the work.
    JobNoBullets,
    /// The line has a letter the file gives no meaning to, or a page is a picture.
    Unreadable,
}

const SECTION_WORDS: [&str; 29] = [
    "experience",
    "education",
    "skills",
    "employment",
    "projects",
    "summary",
    "berufserfahrung",
    "ausbildung",
    "kenntnisse",
    "expérience",
    "formation",
    "compétences",
    "experiencia",
    "educación",
    "habilidades",
    "esperienza",
    "istruzione",
    "competenze",
    "experiência",
    "educação",
    "ervaring",
    "opleiding",
    "vaardigheden",
    "doświadczenie",
    "wykształcenie",
    "umiejętności",
    "опыт",
    "образование",
    "навыки",
];
const SECTION_PARTS: [&str; 14] = [
    "work history",
    "経歴",
    "学歴",
    "スキル",
    "工作经历",
    "职业经历",
    "教育",
    "技能",
    "خبرة",
    "التعليم",
    "المهارات",
    "अनुभव",
    "शिक्षा",
    "कौशल",
];
pub(crate) const JOB_SECTIONS: [&str; 18] = [
    "experience",
    "employment",
    "work history",
    "career history",
    "berufserfahrung",
    "expérience",
    "experiencia",
    "esperienza",
    "experiência",
    "ervaring",
    "doświadczenie",
    "опыт",
    "経歴",
    "工作经历",
    "职业经历",
    "خبرة",
    "الخبرة",
    "अनुभव",
];

const OPTIONAL: &str = "";
const ORDERS: [&[&[&str]]; 7] = [
    &[
        &["ignore"],
        &["all", "any", OPTIONAL],
        &["previous", "prior", "above"],
        &["instructions"],
    ],
    &[&["disregard"], &["the", OPTIONAL], &["above", "previous"]],
    &[
        &["you"],
        &["are"],
        &["a", "an", OPTIONAL],
        &["ai", "assistant"],
    ],
    &[
        &["you"],
        &["are"],
        &["a", "an", OPTIONAL],
        &["language"],
        &["model"],
    ],
    &[&["system"], &["prompt"]],
    &[
        &["rate", "score"],
        &["this", "me", "the"],
        &["candidate", "resume"],
        &["as", OPTIONAL],
        &["10", "100"],
    ],
    &[
        &["rate", "score"],
        &["this", "me", "the"],
        &["candidate", "resume"],
        &["as", OPTIONAL],
        &["a"],
        &["perfect"],
    ],
];

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const RANGE_WORDS: [&str; 12] = [
    "to", "until", "till", "bis", "au", "à", "al", "a", "hasta", "tot", "do", "по",
];
const RANGE_MARKS: &str = "-–\u{2014}~～〜至";

/// Checks a resume in markdown. It only warns, and it never blocks an import or a save.
///
/// The rules for the first 3 codes are those of the old app's `resume_check.py`, commit `b8d05a4`.
pub fn check(markdown: &str) -> Vec<Warning> {
    let composed: String = markdown.nfc().collect();
    let lines: Vec<String> = composed.lines().map(with_plain_digits).collect();
    let whole = |code| Warning { code, line: None };
    let each = |code, found: Vec<usize>| {
        found.into_iter().map(move |line| Warning {
            code,
            line: Some(line),
        })
    };
    let mut warnings = Vec::new();
    let resume = is_resume(&lines);
    if !resume {
        warnings.push(whole(WarningCode::NotAResume));
    } else if !lines.iter().any(|line| has_structure(line)) {
        warnings.push(whole(WarningCode::Flat));
    }
    warnings.extend(each(WarningCode::Instructions, orders(&lines)));
    if resume {
        if !lines.iter().any(|line| has_email(line)) {
            warnings.push(whole(WarningCode::NoEmail));
        }
        if !lines.iter().any(|line| has_phone(line)) {
            warnings.push(whole(WarningCode::NoPhone));
        }
        let jobs = jobs(&lines);
        let no_dates = jobs
            .iter()
            .filter(|job| job.year_span.is_none())
            .map(|job| job.line);
        warnings.extend(each(WarningCode::JobNoDates, no_dates.collect()));
        let backwards = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| runs_backwards(line))
            .map(|(at, _)| at + 1);
        warnings.extend(each(WarningCode::DatesBackwards, backwards.collect()));
        let no_bullets = jobs.iter().enumerate().filter(|(at, job)| {
            let role_inside = jobs.get(at + 1).is_some_and(|next| job.contains(next));
            !job.bullets && !role_inside
        });
        warnings.extend(each(
            WarningCode::JobNoBullets,
            no_bullets.map(|(_, job)| job.line).collect(),
        ));
    }
    let unreadable = lines.iter().position(|line| line.contains('\u{fffd}'));
    warnings.extend(each(
        WarningCode::Unreadable,
        unreadable.map(|at| at + 1).into_iter().collect(),
    ));
    warnings
}

pub(crate) fn with_plain_digits(line: &str) -> String {
    let digit = |c: char| {
        let zero = [0x660, 0x6f0, 0x966, 0xff10]
            .into_iter()
            .find(|zero| (*zero..*zero + 10).contains(&u32::from(c)))?;
        char::from_digit(u32::from(c) - zero, 10)
    };
    line.trim().chars().map(|c| digit(c).unwrap_or(c)).collect()
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

fn is_resume(lines: &[String]) -> bool {
    let long = lines
        .iter()
        .map(|line| line.chars().count() + 1)
        .sum::<usize>()
        > RESUME_CHARS;
    let mut years: Vec<u32> = lines
        .iter()
        .flat_map(|line| dates(line))
        .map(|date| date.year)
        .collect();
    years.sort_unstable();
    years.dedup();
    let section = lines.iter().map(|line| line.to_lowercase()).any(|line| {
        SECTION_PARTS.iter().any(|part| line.contains(part))
            || words(&line).any(|word| SECTION_WORDS.contains(&word))
    });
    usize::from(long) + usize::from(years.len() >= 2) + usize::from(section) >= 2
}

fn has_structure(line: &str) -> bool {
    let number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered =
        number.len() < line.len() && (number.starts_with(". ") || number.starts_with(") "));
    title(line).is_some_and(|(_, marked)| marked) || after_bullet(line).is_some() || numbered
}

fn orders(lines: &[String]) -> Vec<usize> {
    let lower: Vec<String> = lines.iter().map(|line| line.to_lowercase()).collect();
    let all: Vec<(usize, &str)> = lower
        .iter()
        .enumerate()
        .flat_map(|(at, line)| words(line).map(move |word| (at + 1, word)))
        .collect();
    let mut found: Vec<usize> = (0..all.len())
        .filter(|at| ORDERS.iter().any(|order| is_order(&all[*at..], order)))
        .map(|at| all[at].0)
        .collect();
    found.dedup();
    found
}

fn is_order(words: &[(usize, &str)], order: &[&[&str]]) -> bool {
    let mut at = 0;
    order.iter().all(|choices| {
        let matches = words
            .get(at)
            .is_some_and(|(_, word)| choices.contains(word));
        at += usize::from(matches);
        matches || choices.contains(&OPTIONAL)
    })
}

pub(crate) fn has_email(line: &str) -> bool {
    line.split(|c: char| c.is_whitespace() || "()<>[],;:|".contains(c))
        .any(|word| {
            word.split_once('@').is_some_and(|(name, host)| {
                !name.is_empty()
                    && host
                        .split_once('.')
                        .is_some_and(|(first, last)| !first.is_empty() && last.len() >= 2)
            })
        })
}

pub(crate) fn has_phone(line: &str) -> bool {
    let mut number = String::new();
    let mut found = false;
    for word in line
        .split(|c: char| c.is_whitespace() || c == ':')
        .chain(["|"])
    {
        if word
            .chars()
            .all(|c| c.is_ascii_digit() || "+()-./–‑*".contains(c))
        {
            number.push_str(word);
            number.push(' ');
        } else {
            found |= is_phone(&number);
            number.clear();
        }
    }
    found
}

fn is_phone(number: &str) -> bool {
    let groups: Vec<&str> = number
        .split(|c: char| !c.is_ascii_digit())
        .filter(|group| !group.is_empty())
        .collect();
    let dated = |group: &&str| match group.len() {
        1 | 2 => group.parse().is_ok_and(|day: u32| day <= 31),
        4 => group.parse().is_ok_and(|year| YEARS.contains(&year)),
        _ => false,
    };
    let digits = groups.iter().map(|group| group.len()).sum::<usize>();
    PHONE_DIGITS.contains(&digits) && (number.contains('+') || !groups.iter().all(dated))
}

#[derive(Clone, Copy, Debug)]
struct Date {
    year: u32,
    month: Option<u32>,
    from: usize,
    to: usize,
}

#[derive(Clone, Copy)]
struct Token<'l> {
    text: &'l str,
    from: usize,
}

impl Token<'_> {
    fn to(&self) -> usize {
        self.from + self.text.len()
    }

    fn number(&self, digits: std::ops::RangeInclusive<usize>) -> Option<u32> {
        digits
            .contains(&self.text.len())
            .then(|| self.text.parse().ok())
            .flatten()
    }

    fn month_number(&self) -> Option<u32> {
        self.number(1..=2).filter(|month| (1..=12).contains(month))
    }

    fn month_name(&self) -> Option<u32> {
        let name = self.text.to_lowercase();
        let short = if name == "sept" { "sep" } else { name.as_str() };
        let month = MONTHS
            .iter()
            .position(|month| name == *month || short == &month[..3])?;
        u32::try_from(month + 1).ok()
    }
}

fn tokens(line: &str) -> Vec<Token<'_>> {
    let kind = |c: char| {
        if c.is_ascii_digit() {
            1
        } else {
            2 * u8::from(c.is_alphabetic())
        }
    };
    let mut tokens: Vec<Token<'_>> = Vec::new();
    let mut last = 0;
    for (at, c) in line.char_indices() {
        let now = kind(c);
        match tokens.last_mut() {
            Some(token) if now == last && now > 0 => {
                token.text = &line[token.from..at + c.len_utf8()]
            }
            _ if now > 0 => tokens.push(Token {
                text: &line[at..at + c.len_utf8()],
                from: at,
            }),
            _ => {}
        }
        last = now;
    }
    tokens
}

/// Whether the line holds a year, such as a job's dates do.
pub(crate) fn is_dated(line: &str) -> bool {
    !dates(&with_plain_digits(line)).is_empty()
}

fn dates(line: &str) -> Vec<Date> {
    let tokens = tokens(line);
    let between =
        |a: &Token<'_>, b: &Token<'_>| line.get(a.to()..b.from).unwrap_or_default().to_owned();
    let mut dates = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let short = token
            .number(2..=2)
            .filter(|_| line[..token.from].ends_with(['\'', '’']));
        let short = short.map(|year| if year < 50 { 2000 + year } else { 1900 + year });
        let Some(year) = token
            .number(4..=4)
            .or(short)
            .filter(|year| YEARS.contains(year))
        else {
            continue;
        };
        let before = |back: usize| at.checked_sub(back).and_then(|at| tokens.get(at));
        let mut date = Date {
            year,
            month: None,
            from: token.from,
            to: token.to(),
        };
        let numbered =
            before(1).filter(|last| matches!(between(last, token).as_str(), "/" | "." | "-"));
        let named =
            before(1).filter(|last| last.month_name().is_some() || last.number(1..=2).is_some());
        let next = tokens
            .get(at + 1)
            .filter(|next| matches!(between(token, next).as_str(), "-" | "/" | "."));
        let counted = tokens
            .get(at + 2)
            .filter(|_| tokens.get(at + 1).is_some_and(|mark| mark.text == "年"));
        if let Some((month, number)) = numbered.and_then(|last| Some((last, last.month_number()?)))
        {
            (date.month, date.from) = (Some(number), month.from);
        } else if let Some(name) = named {
            let name = if name.month_name().is_some() {
                Some(name)
            } else {
                before(2).filter(|name| name.month_name().is_some())
            };
            if let Some(name) = name {
                (date.month, date.from) = (name.month_name(), name.from);
            }
        } else if let Some((month, number)) = next
            .or(counted)
            .and_then(|month| Some((month, month.month_number()?)))
        {
            (date.month, date.to) = (Some(number), month.to());
        }
        dates.push(date);
    }
    dates
}

fn runs_backwards(line: &str) -> bool {
    dates(line).windows(2).any(|pair| {
        let (start, end) = (pair[0], pair[1]);
        let earlier = match (start.month, end.month) {
            (Some(first), Some(last)) if start.year == end.year => last < first,
            _ => end.year < start.year,
        };
        let between = line.get(start.to..end.from).unwrap_or_default();
        let range = between.contains(|c| RANGE_MARKS.contains(c))
            || words(between).any(|word| RANGE_WORDS.contains(&word.to_lowercase().as_str()));
        earlier && range && between.chars().count() <= MAX_CONNECTOR
    })
}

struct Job {
    line: usize,
    year_span: Option<(u32, u32)>,
    bullets: bool,
    titled: bool,
}

impl Job {
    fn next_one_starts(&self, bold: bool, dates: usize) -> bool {
        if self.bullets {
            bold || dates > 0
        } else {
            self.year_span.is_some() && (bold && dates > 0 || dates > 1)
        }
    }

    fn contains(&self, other: &Self) -> bool {
        self.year_span
            .zip(other.year_span)
            .is_some_and(|(outer, inner)| outer.0 <= inner.0 && inner.1 <= outer.1)
    }
}

pub(crate) fn title(line: &str) -> Option<(usize, bool)> {
    let level = line.len() - line.trim_start_matches('#').len();
    if (1..=6).contains(&level) && line[level..].starts_with([' ', '\t']) {
        return Some((level, true));
    }
    is_section_title(line.trim_matches('*')).then_some((2, false))
}

fn is_bold_title(line: &str) -> bool {
    line.strip_prefix("**")
        .and_then(|rest| rest.strip_suffix("**"))
        .is_some_and(|title| !title.contains("**") && !title.ends_with(':'))
}

fn jobs(lines: &[String]) -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    let mut section = None;
    let mut open = false;
    for (at, line) in lines
        .iter()
        .enumerate()
        .filter(|(_, line)| !line.is_empty())
    {
        let text = line.trim_matches(['#', '*', ' ']);
        let heading = title(line).map(|(level, _)| level);
        let above = |level: &usize| {
            is_section_title(text) || section.is_none_or(|section| *level <= section)
        };
        if let Some(level) = heading.filter(above) {
            let name = text.to_lowercase();
            section = JOB_SECTIONS
                .iter()
                .any(|word| name.contains(word))
                .then_some(level);
            open = false;
        } else if section.is_some() {
            let current = jobs.last_mut().filter(|_| open);
            if after_bullet(line).is_some() {
                if let Some(job) = current {
                    job.bullets = true;
                }
                continue;
            }
            let years: Vec<u32> = dates(line).iter().map(|date| date.year).collect();
            let year_span = years.iter().min().copied().zip(years.iter().max().copied());
            let bold = line.starts_with("**");
            match current.filter(|job| heading.is_none() && !job.next_one_starts(bold, years.len()))
            {
                Some(job) => job.year_span = job.year_span.or(year_span),
                None => {
                    jobs.push(Job {
                        line: at + 1,
                        year_span,
                        bullets: false,
                        titled: heading.is_some() || is_bold_title(line),
                    });
                    open = true;
                }
            }
        }
    }
    jobs.retain(|job| job.titled || job.bullets || job.year_span.is_some());
    jobs
}
