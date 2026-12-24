use super::text::Glyph;
use crate::ImportError;
use crate::limits::Deadline;
use crate::markdown::readable;

const WORD_GAP: f64 = 0.15;
const WORD_GAP_POINTS: f64 = 2.5;

/// The lines of a page, in the order the page draws them. The glyphs of 1 line stand on 1 baseline.
pub(crate) fn lines(glyphs: Vec<Glyph>, deadline: &Deadline) -> Result<Vec<String>, ImportError> {
    let mut rows: Vec<Vec<Glyph>> = Vec::new();
    for mut glyph in glyphs {
        glyph.text = readable(&glyph.text);
        if glyph.text.is_empty() {
            continue;
        }
        match rows.last_mut() {
            Some(row) if row.last().is_some_and(|last| same_baseline(last, &glyph)) => {
                row.push(glyph)
            }
            _ => rows.push(vec![glyph]),
        }
    }
    rows.into_iter()
        .map(|row| deadline.check().map(|()| line(row)))
        .collect()
}

pub(crate) fn words(text: &str) -> usize {
    let cjk = text.chars().filter(|c| is_cjk(*c)).count();
    cjk + text
        .split_whitespace()
        .filter(|word| !word.contains(|c| is_cjk(c) || c == char::REPLACEMENT_CHARACTER))
        .count()
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

fn same_baseline(a: &Glyph, b: &Glyph) -> bool {
    (a.y - b.y).abs() <= (0.35 * a.size.max(b.size)).max(2.0)
}

fn line(mut glyphs: Vec<Glyph>) -> String {
    glyphs.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let mut line = String::new();
    let mut end = f64::MAX;
    for glyph in glyphs {
        if glyph.x0 - end >= WORD_GAP_POINTS.min(WORD_GAP * glyph.size) {
            line.push(' ');
        }
        line.push_str(&glyph.text);
        end = glyph.x1;
    }
    line
}
