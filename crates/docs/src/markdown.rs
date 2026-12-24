pub(crate) const BULLETS: &str = "•●▪◦‣○·■□➢➤►✓✔❖◆⁃∙";
pub(crate) const CELL_SEPARATOR: &str = " · ";
const LINE_BULLETS: &str = "-–—*o";
pub(crate) const MAX_LEVEL: usize = 3;

const SECTION_NOUNS: [&str; 73] = [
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
}

impl Run {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Block {
    Heading(usize, String),
    Bullet(Vec<Run>),
    Paragraph(Vec<Vec<Run>>),
}

pub(crate) fn plain(runs: &[Run]) -> String {
    let joined: String = runs.iter().map(|run| run.text.as_str()).collect();
    joined
        .replace('\u{ad}', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn render(blocks: &[Block]) -> String {
    let mut out = String::new();
    let mut in_list = false;
    for block in blocks {
        let (mark, text) = match block {
            Block::Heading(level, text) => {
                ("#".repeat(*level) + " ", plain(&[Run::new(text.as_str())]))
            }
            Block::Bullet(runs) => ("- ".to_owned(), plain(runs)),
            Block::Paragraph(cells) => {
                let cells: Vec<String> = cells
                    .iter()
                    .map(|cell| plain(cell))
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
