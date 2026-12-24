use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

pub(crate) const BULLETS: &str = "•●▪◦‣○·■□➢➤►✓✔❖◆⁃∙";
const SYMBOL_BULLETS: &str =
    "\u{f0b7}\u{f0a7}\u{f0d8}\u{f076}\u{f0fc}\u{f06e}\u{f071}\u{f0e8}\u{f0a8}";
pub(crate) const CELL_SEPARATOR: &str = " · ";
const LINE_BULLETS: &str = "-–—*o";
pub(crate) const MAX_LEVEL: usize = 3;
const MAX_HEADING_CHARS: usize = 100;
/// From the old app's `pdf_markdown.py`, commit `b8d05a4`, like the 0.75, 1.6 and 15 words of the
/// PDF path.
const TITLE_RATIO: f64 = 1.45;
const HEADING_RATIO: f64 = 1.12;

const SECTION_NOUNS: [&str; 90] = [
    "experience",
    "education",
    "skills",
    "employment",
    "history",
    "projects",
    "summary",
    "profile",
    "objective",
    "certifications",
    "certificates",
    "certification",
    "awards",
    "honors",
    "honours",
    "achievements",
    "publications",
    "languages",
    "interests",
    "hobbies",
    "volunteering",
    "references",
    "contact",
    "about",
    "activities",
    "training",
    "competencies",
    "courses",
    "coursework",
    "strengths",
    "berufserfahrung",
    "ausbildung",
    "kenntnisse",
    "sprachen",
    "profil",
    "expérience",
    "expériences",
    "formation",
    "compétences",
    "langues",
    "experiencia",
    "educación",
    "habilidades",
    "idiomas",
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
    "経歴",
    "職務経歴",
    "学歴",
    "スキル",
    "工作经历",
    "职业经历",
    "教育",
    "技能",
    "خبرة",
    "الخبرة",
    "التعليم",
    "المهارات",
    "अनुभव",
    "शिक्षा",
    "कौशल",
    "zusammenfassung",
    "resumen",
    "résumé",
    "riepilogo",
    "sommario",
    "resumo",
    "samenvatting",
    "podsumowanie",
    "резюме",
    "概要",
    "職務要約",
    "自己紹介",
    "个人简介",
    "简介",
    "الملخص",
    "ملخص",
    "सारांश",
];
const SECTION_QUALIFIERS: [&str; 34] = [
    "work",
    "professional",
    "relevant",
    "technical",
    "key",
    "core",
    "career",
    "additional",
    "other",
    "selected",
    "personal",
    "academic",
    "volunteer",
    "industry",
    "extracurricular",
    "me",
    "information",
    "details",
    "background",
    "and",
    "of",
    "&",
    "leadership",
    "side",
    "soft",
    "laboral",
    "profesional",
    "professionnelle",
    "professionnelles",
    "lavorativa",
    "profissional",
    "zawodowe",
    "работы",
    "e",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

impl Run {
    pub fn new(text: impl Into<String>, bold: bool) -> Self {
        Self {
            text: text.into(),
            bold,
            italic: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    Heading(usize, String),
    Bullet(Vec<Run>),
    Paragraph(Vec<Vec<Run>>),
}

pub(crate) fn readable(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            _ if SYMBOL_BULLETS.contains(c) => out.push('•'),
            '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10ffff}' | '\u{200b}' | '\u{feff}' => {}
            '\u{fb00}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' => out.extend(c.nfkc()),
            _ if c.is_whitespace() => out.push(' '),
            _ if c.is_control() => {}
            _ => out.push(c),
        }
    }
    out
}

pub(crate) fn plain(runs: &[Run]) -> String {
    let joined: String = runs.iter().map(|run| run.text.as_str()).collect();
    joined
        .replace('\u{ad}', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn inline(runs: &[Run]) -> String {
    let mut merged: Vec<Run> = Vec::new();
    for run in runs {
        let blank = run.text.trim().is_empty();
        match merged.last_mut() {
            Some(last) if (last.bold, last.italic) == (run.bold, run.italic) || blank => {
                last.text.push_str(&run.text)
            }
            _ => merged.push(run.clone()),
        }
    }
    let mut out = String::new();
    for run in merged {
        let text = run.text.trim();
        let mark = match (run.bold, run.italic) {
            _ if text.is_empty() => "",
            (true, _) => "**",
            (false, true) => "*",
            (false, false) => "",
        };
        let (lead, rest) = run
            .text
            .split_at(run.text.len() - run.text.trim_start().len());
        let tail = &rest[text.len()..];
        out.push_str(&format!("{lead}{mark}{text}{mark}{tail}"));
    }
    plain(&[Run::new(out, false)])
}

pub(crate) fn render(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut in_list = false;
    for block in blocks {
        let (mark, text) = match block {
            Block::Heading(level, text) => (
                "#".repeat(*level) + " ",
                plain(&[Run::new(text.as_str(), false)]),
            ),
            Block::Bullet(runs) => ("- ".to_owned(), inline(runs)),
            Block::Paragraph(cells) => {
                let cells: Vec<String> = cells
                    .iter()
                    .map(|cell| inline(cell))
                    .filter(|cell| !cell.is_empty())
                    .collect();
                (String::new(), cells.join(CELL_SEPARATOR))
            }
        };
        if text.is_empty() {
            continue;
        }
        let bullet = matches!(block, Block::Bullet(_));
        if !out.is_empty() {
            out.push_str(if bullet && in_list { "\n" } else { "\n\n" });
        }
        out.push_str(&mark);
        out.push_str(&text);
        in_list = bullet;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

pub(crate) fn after_bullet(line: &str) -> Option<&str> {
    let mut chars = line.chars();
    let mark = chars.next()?;
    let rest = chars.as_str();
    if BULLETS.contains(mark)
        || (LINE_BULLETS.contains(mark) && rest.starts_with(char::is_whitespace))
    {
        return Some(rest.trim_start()).filter(|rest| !rest.is_empty());
    }
    None
}

pub(crate) fn is_section_title(line: &str) -> bool {
    let lower = line.trim().trim_end_matches(':').to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || c == '/')
        .filter(|word| !word.is_empty())
        .collect();
    let noun = |word: &&str| SECTION_NOUNS.contains(word);
    (1..=5).contains(&words.len())
        && words.iter().any(noun)
        && words
            .iter()
            .all(|word| noun(word) || SECTION_QUALIFIERS.contains(word))
}

pub(crate) fn heading(level: usize, text: String) -> Block {
    if text.chars().count() > MAX_HEADING_CHARS {
        Block::Paragraph(vec![vec![Run::new(text, false)]])
    } else {
        Block::Heading(level.min(MAX_LEVEL), text)
    }
}

pub(crate) fn level_by_size(size: f64, body: f64, largest: f64) -> Option<usize> {
    if size >= TITLE_RATIO * body && size >= largest {
        Some(1)
    } else {
        (size >= HEADING_RATIO * body).then_some(2)
    }
}

pub(crate) fn common_size(sizes: impl Iterator<Item = (f64, usize)>) -> f64 {
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for (size, chars) in sizes {
        *counts.entry((size * 10.0).round() as i64).or_default() += chars;
    }
    counts
        .into_iter()
        .max_by_key(|(size, chars)| (*chars, *size))
        .map_or(1.0, |(size, _)| size as f64 / 10.0)
}
