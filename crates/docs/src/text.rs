use crate::markdown::{Block, MAX_LEVEL, Run, after_bullet, is_section_title};

const MAX_NAME_WORDS: usize = 5;

pub(crate) fn blocks(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let name = blocks.is_empty() && is_name(line);
        blocks.push(match (written_heading(line), after_bullet(line)) {
            (Some(heading), _) => heading,
            (None, Some(rest)) => Block::Bullet(vec![Run::new(rest, false)]),
            (None, None) if name => Block::Heading(1, line.to_owned()),
            (None, None) if is_section_title(line) => Block::Heading(2, line.to_owned()),
            (None, None) => Block::Paragraph(vec![vec![Run::new(line, false)]]),
        });
    }
    blocks
}

fn written_heading(line: &str) -> Option<Block> {
    let title = line.trim_start_matches('#');
    let level = line.len() - title.len();
    ((1..=6).contains(&level) && title.starts_with(' '))
        .then(|| Block::Heading(level.min(MAX_LEVEL), title.trim().to_owned()))
}

fn is_name(line: &str) -> bool {
    line.split_whitespace().count() <= MAX_NAME_WORDS
        && !line.contains(|c: char| c.is_numeric() || "@:!?".contains(c))
        && !line.ends_with('.')
        && after_bullet(line).is_none()
        && !is_section_title(line)
}
