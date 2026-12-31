//! What a resume is made of: its name and contact, its sections, the jobs in them and their lines.

use crate::check::{JOB_SECTIONS, has_email, has_phone, is_dated, title};
use crate::markdown::{CELL_SEPARATOR, is_section_title};
use crate::page::item;

const SKILL_WORDS: [&str; 34] = [
    "skill",
    "competenc",
    "technolog",
    "tools",
    "stack",
    "framework",
    "database",
    "platform",
    "programming",
    "software",
    "languages",
    "interests",
    "strengths",
    "kenntnisse",
    "sprachen",
    "fähigkeiten",
    "compétence",
    "langues",
    "habilidades",
    "idiomas",
    "competenze",
    "lingue",
    "competência",
    "vaardigheden",
    "talen",
    "umiejętności",
    "języki",
    "навыки",
    "языки",
    "スキル",
    "技能",
    "المهارات",
    "اللغات",
    "कौशल",
];
/// An item that says how well the item before it is known means nothing alone.
const LEVELS: [&str; 14] = [
    "native",
    "fluent",
    "bilingual",
    "basic",
    "beginner",
    "elementary",
    "intermediate",
    "advanced",
    "expert",
    "proficient",
    "conversational",
    "working",
    "familiar",
    "learning",
];
const SEPARATORS: [(&str, &str); 8] = [
    (";", "; "),
    ("|", " | "),
    ("•", " • "),
    ("·", CELL_SEPARATOR),
    ("、", "、"),
    ("，", "，"),
    ("،", "، "),
    (",", ", "),
];
const YEARS: [&str; 4] = ["year", "years", "yrs", "yr"];
pub(super) const EDUCATION: [&str; 16] = [
    "education",
    "academic",
    "ausbildung",
    "studium",
    "formation",
    "educación",
    "istruzione",
    "formazione",
    "educação",
    "formação",
    "opleiding",
    "wykształcenie",
    "образование",
    "学歴",
    "教育",
    "शिक्षा",
];
const SUMMARY: [&str; 24] = [
    "summary",
    "profil",
    "objective",
    "about",
    "zusammenfassung",
    "über mich",
    "resumen",
    "perfil",
    "résumé",
    "à propos",
    "riepilogo",
    "sommario",
    "resumo",
    "samenvatting",
    "podsumowanie",
    "резюме",
    "о себе",
    "概要",
    "要約",
    "自己紹介",
    "简介",
    "الملخص",
    "نبذة",
    "सारांश",
];
const TAB: usize = 4;
const NESTED: usize = 2;
const NESTED_ITEM: &str = "\n  - ";
const MOST_LABEL_WORDS: usize = 4;
const MOST_ITEM_WORDS: usize = 6;
const LEAST_SENTENCE_WORDS: usize = 3;
const LEAST_LAST_WORD: usize = 3;
const SHORTENED: [&str; 16] = [
    "asst", "assoc", "dept", "univ", "prof", "engg", "corp", "approx", "govt", "natl", "intl",
    "inc", "ltd", "mgr", "est", "misc",
];

pub(super) struct Outline {
    /// The name, the contact and all else above the first section.
    pub header: Vec<String>,
    pub sections: Vec<Section>,
}

pub(super) struct Section {
    /// The line as the resume has it.
    pub title: String,
    /// It holds a way to reach someone, so it stays whole.
    is_contact: bool,
    /// It tells who the candidate is, so all of it stays or none.
    pub is_summary: bool,
    pub groups: Vec<Group>,
}

/// A job, a degree or a project, or the lines of a section that has none.
pub(super) struct Group {
    /// The lines that say what it is, such as the employer, the title and the dates.
    pub head: Vec<String>,
    /// It stays, in its place among the others of its section.
    pub is_kept: bool,
    /// It stays and tells of work, so it stands empty without a line under it.
    pub is_job: bool,
    pub lines: Vec<Line>,
}

pub(super) struct Line {
    pub text: String,
    pub is_bullet: bool,
    pub parts: Parts,
}

/// The pieces of a line that may be left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Parts {
    Whole,
    /// Only neighbours stay, in their order, so an "it" never points at another thing.
    Sentences(Vec<String>),
    Items {
        /// With its colon, such as "Languages:". Empty when the line has none.
        label: String,
        separator: &'static str,
        items: Vec<String>,
    },
}

impl Parts {
    pub fn all(&self) -> &[String] {
        match self {
            Self::Whole => &[],
            Self::Sentences(parts) | Self::Items { items: parts, .. } => parts,
        }
    }
}

impl Section {
    /// Whether its groups tell a history, whose order is a fact.
    pub fn is_ordered(&self) -> bool {
        self.groups.iter().any(|group| group.is_kept)
    }

    /// The lines that name the group at this place. The headings over it come first, such as the employer
    /// of a second title.
    pub fn head_of(&self, at: usize) -> Vec<&str> {
        let own = self.groups.get(at).map(|group| &group.head);
        let own = own.into_iter().flatten();
        let mut level = own.clone().next().and_then(|line| heading(line));
        let before = self.groups.iter().take(at).flat_map(|group| &group.head);
        let mut head: Vec<&str> = before
            .rev()
            .filter(|line| {
                let is_over = heading(line) < level && heading(line).is_some();
                if is_over {
                    level = heading(line);
                }
                is_over
            })
            .map(|line| bare(line))
            .collect();
        head.reverse();
        head.extend(own.map(|line| bare(line)));
        head
    }
}

/// The lines that are not blank and no rule. A list item holds its wrapped lines and the items
/// nested under it, because they may mean nothing without it.
pub(super) fn lines(markdown: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut open_item = None;
    for raw in markdown.lines() {
        let line = raw.trim();
        let start = raw.chars().take_while(|c| c.is_whitespace());
        let indent: usize = start.map(|c| if c == '\t' { TAB } else { 1 }).sum();
        let is_rule = !line.is_empty() && line.chars().all(|c| "-*_ ".contains(c));
        let is_item = item(line).is_some();
        match (lines.last_mut(), open_item) {
            _ if line.is_empty() => {}
            _ if is_rule => open_item = None,
            (Some(last), Some(at)) if is_item && indent >= at + NESTED => {
                last.push_str(NESTED_ITEM);
                last.push_str(item(line).map_or(line, |(_, point)| point));
            }
            (Some(last), Some(_)) if !is_item && indent >= NESTED => {
                last.push(' ');
                last.push_str(line);
            }
            _ => {
                open_item = is_item.then_some(indent);
                lines.push(line.to_owned());
            }
        }
    }
    lines
}

fn is_contact(line: &str) -> bool {
    has_email(line) || has_phone(line)
}

fn heading(line: &str) -> Option<usize> {
    title(line).map(|(level, _)| level)
}

pub(super) fn bare(line: &str) -> &str {
    line.trim_matches(['#', '*', ' ', '\t'])
}

pub(super) fn name(markdown: &str) -> Option<String> {
    let lines = match Outline::read(markdown) {
        Some(outline) => outline.header,
        None => lines(markdown),
    };
    let lines = lines.iter().filter(|line| !is_contact(line));
    let lines: Vec<&String> = lines.collect();
    let titled = lines.iter().find(|line| heading(line).is_some());
    let name = bare(titled.or(lines.first())?);
    (!name.is_empty()).then(|| name.to_owned())
}

impl Outline {
    /// `None` when the resume has no section.
    pub fn read(markdown: &str) -> Option<Self> {
        let lines = lines(markdown);
        let headings: Vec<(usize, usize, bool)> = lines
            .iter()
            .enumerate()
            .filter_map(|(at, line)| Some((at, heading(line)?, is_section_title(bare(line)))))
            .collect();
        let named = headings.iter().find(|(_, _, is_section)| *is_section);
        let level = match named {
            Some((_, level, _)) => *level,
            None => headings.iter().skip(1).map(|(_, level, _)| *level).min()?,
        };
        let is_first = |at: usize| headings.first().is_some_and(|(first, ..)| *first == at);
        let starts: Vec<usize> = headings
            .iter()
            .filter(|(at, of, is_section)| *of <= level && (*is_section || !is_first(*at)))
            .map(|(at, ..)| *at)
            .collect();
        let ends = starts.iter().skip(1).copied().chain([lines.len()]);
        let mut sections: Vec<Section> = starts
            .iter()
            .zip(ends)
            .map(|(start, end)| Section::read(&lines[*start], &lines[*start + 1..end]))
            .collect();
        let mut header = lines[..*starts.first()?].to_vec();
        while sections.first().is_some_and(|section| section.is_contact) {
            let section = sections.remove(0);
            header.push(section.title);
            header.extend(section.groups.into_iter().flat_map(|group| group.head));
        }
        Some(Self { header, sections })
    }
}

impl Section {
    fn read(title: &str, lines: &[String]) -> Self {
        let name = bare(title).to_lowercase();
        let title = title.to_owned();
        let is_work = JOB_SECTIONS.iter().any(|word| name.contains(word));
        if !is_work && lines.iter().any(|line| is_contact(line)) {
            let whole = Group {
                head: lines.to_vec(),
                is_kept: true,
                is_job: false,
                lines: Vec::new(),
            };
            return Self {
                title,
                is_contact: true,
                is_summary: false,
                groups: vec![whole],
            };
        }
        let is_education = EDUCATION.iter().any(|word| name.contains(word));
        let is_history = is_work || is_education;
        let is_skills = has_skill_word(&name);
        let mut groups: Vec<Group> = Vec::new();
        for line in lines {
            let point = item(line).map(|(_, point)| point);
            let is_new = match groups.last() {
                None => true,
                Some(_) if point.is_some() => false,
                Some(open) => {
                    let above = open.head.last().and_then(|last| heading(last));
                    let is_deeper = heading(line) > above;
                    !open.lines.is_empty() || heading(line).is_some() && !is_deeper
                }
            };
            if is_new {
                groups.push(Group {
                    head: Vec::new(),
                    is_kept: false,
                    is_job: false,
                    lines: Vec::new(),
                });
            }
            if let Some(open) = groups.last_mut() {
                match point {
                    Some(point) => open.lines.push(Line::read(point, true, is_skills)),
                    None => open.head.push(line.clone()),
                }
            }
        }
        for group in &mut groups {
            let is_table = group.head.iter().any(|line| line.starts_with('|'));
            let is_label = |line: &String| {
                heading(line).is_some() || line.ends_with([':', '：']) || is_bold(line)
            };
            let has_label = group.head.iter().any(is_label);
            group.is_kept = is_history || is_table || group.head.iter().any(|line| is_dated(line));
            group.is_job = group.is_kept && !is_education;
            if !group.is_kept && !has_label && group.lines.is_empty() {
                let head = std::mem::take(&mut group.head);
                let free = head.iter().map(|line| Line::read(line, false, is_skills));
                group.lines = free.collect();
            }
        }
        Self {
            title,
            is_contact: false,
            is_summary: SUMMARY.iter().any(|word| name.contains(word))
                && !is_skills
                && !groups.iter().any(|group| group.is_kept),
            groups,
        }
    }
}

fn is_bold(line: &str) -> bool {
    line.starts_with("**") && line.ends_with("**")
}

fn has_skill_word(text: &str) -> bool {
    let text = text.to_lowercase();
    SKILL_WORDS.iter().any(|word| text.contains(word))
}

impl Line {
    fn read(text: &str, is_bullet: bool, is_skills: bool) -> Self {
        let parts = if text.contains('\n') {
            Parts::Whole
        } else {
            items(text, is_skills).unwrap_or_else(|| sentences(text))
        };
        Self {
            text: text.to_owned(),
            is_bullet,
            parts,
        }
    }
}

/// The items of a list of skills. A line outside a skills section is one only if its label says so.
fn items(text: &str, is_skills: bool) -> Option<Parts> {
    let (label, rest) = split_label(text);
    if !(is_skills || has_skill_word(label)) {
        return None;
    }
    let (items, separator) = SEPARATORS.iter().find_map(|(mark, joined)| {
        let items = split_outside_brackets(rest, mark);
        (items.len() > 1).then_some((items, *joined))
    })?;
    let last = items.len() - 1;
    let items: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(at, item)| {
            let item = item.trim();
            let item = item.strip_prefix("and ").unwrap_or(item);
            let item = if at == last {
                item.trim_end_matches(['.', '。'])
            } else {
                item
            };
            item.to_owned()
        })
        .collect();
    let stands_alone = |item: &String| {
        let words = item.split_whitespace().count();
        (1..=MOST_ITEM_WORDS).contains(&words)
            && !item.starts_with(|c: char| c.is_numeric())
            && !LEVELS.contains(&item.to_lowercase().as_str())
            && !item
                .split_whitespace()
                .any(|word| YEARS.contains(&word.to_lowercase().as_str()))
            && item.matches('*').count().is_multiple_of(2)
    };
    items.iter().all(stands_alone).then(|| Parts::Items {
        label: label.to_owned(),
        separator,
        items,
    })
}

fn split_label(text: &str) -> (&str, &str) {
    let Some(at) = text.find([':', '：']) else {
        return ("", text);
    };
    let colon = text[at..].chars().next().map_or(1, char::len_utf8);
    let mut end = at + colon;
    if text[end..].starts_with("**") {
        end += 2;
    }
    let label = &text[..end];
    if label.split_whitespace().count() > MOST_LABEL_WORDS || text[end..].starts_with("//") {
        return ("", text);
    }
    (label, text[end..].trim())
}

pub(super) fn split_outside_brackets<'t>(text: &'t str, mark: &str) -> Vec<&'t str> {
    let mut depth = 0_i32;
    let mut parts = Vec::new();
    let mut from = 0;
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '（' => depth += 1,
            ')' | ']' | '）' => depth -= 1,
            _ => {}
        }
        let after = text.get(at + mark.len()..).unwrap_or_default();
        let is_number = mark == "," && after.starts_with(|c: char| c.is_numeric());
        if depth <= 0 && at >= from && text[at..].starts_with(mark) && !is_number {
            parts.push(&text[from..at]);
            from = at + mark.len();
        }
    }
    let last = &text[from..];
    if !last.trim().is_empty() {
        parts.push(last);
    }
    parts
}

fn sentences(text: &str) -> Parts {
    let mut parts = Vec::new();
    let mut from = 0;
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        let after = &text[end..];
        let ends = match c {
            '。' | '！' | '？' | '।' => true,
            '.' | '!' | '?' => is_sentence_end(&text[from..at], after),
            _ => false,
        };
        if ends && !after.trim().is_empty() {
            parts.push(text[from..end].trim().to_owned());
            from = end;
        }
    }
    parts.push(text[from..].trim().to_owned());
    let is_whole = |part: &String| part.matches('*').count().is_multiple_of(2);
    if parts.len() > 1 && parts.iter().all(is_whole) {
        Parts::Sentences(parts)
    } else {
        Parts::Whole
    }
}

fn is_sentence_end(before: &str, after: &str) -> bool {
    let last = before.split_whitespace().next_back().unwrap_or_default();
    let letters = last
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    let next = after.trim_start().chars().next();
    after.starts_with(' ')
        && next.is_some_and(|c| c.is_alphanumeric() && !c.is_lowercase())
        && before.split_whitespace().count() >= LEAST_SENTENCE_WORDS
        && (letters.chars().count() >= LEAST_LAST_WORD || letters.chars().any(char::is_numeric))
        && !letters.contains('.')
        && !SHORTENED.contains(&letters.as_str())
}
