pub(crate) const BULLETS: &str = "•●▪◦‣○·■□➢➤►✓✔❖◆⁃∙";
const LINE_BULLETS: &str = "-–—*o";

/// Starts from the 13 languages of the old app's `resume_check.py`, commit `b8d05a4`.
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
