//! Puts a line that has Arabic or Hebrew in it into the order a person reads it.
//!
//! A PDF gives each glyph a place and no direction. From left to right, an Arabic line has its last
//! word first, while an email or a number inside it already stands in its own order. This turns the
//! steps of the Unicode Bidirectional Algorithm (<https://www.unicode.org/reports/tr9/>) back.

use unicode_normalization::char::is_combining_mark;

use super::text::Glyph;

const PAIRS: [(char, char); 4] = [('(', ')'), ('[', ']'), ('{', '}'), ('«', '»')];
/// How far apart 2 lines start or end that stand on the same edge, in points.
const SAME_EDGE: f64 = 1.0;
/// How far left of its letter a mark may start, for the size of the letter.
const MARK_SLACK: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Hebrew,
    Arabic,
    /// A letter that reads from left to right.
    Left,
    Digit,
    ArabicDigit,
    Other,
}

impl Kind {
    fn of(glyph: &Glyph) -> Self {
        let mut kinds = glyph.text.chars().map(Self::of_char);
        let letter = kinds.clone().find(|kind| kind.is_letter());
        letter
            .or_else(|| kinds.find(|kind| kind.is_digit()))
            .unwrap_or(Self::Other)
    }

    fn of_char(c: char) -> Self {
        match c {
            '\u{660}'..='\u{669}' | '\u{66b}' | '\u{66c}' => Self::ArabicDigit,
            _ if c.is_numeric() => Self::Digit,
            _ if !c.is_alphabetic() => Self::Other,
            '\u{590}'..='\u{5ff}' | '\u{7c0}'..='\u{85f}' | '\u{fb1d}'..='\u{fb4f}' => Self::Hebrew,
            '\u{600}'..='\u{7bf}'
            | '\u{860}'..='\u{8ff}'
            | '\u{fb50}'..='\u{fdff}'
            | '\u{fe70}'..='\u{feff}' => Self::Arabic,
            _ => Self::Left,
        }
    }

    fn is_right(self) -> bool {
        matches!(self, Self::Hebrew | Self::Arabic)
    }

    fn is_letter(self) -> bool {
        self.is_right() || self == Self::Left
    }

    fn is_digit(self) -> bool {
        matches!(self, Self::Digit | Self::ArabicDigit)
    }
}

pub(super) fn has_right_to_left(glyphs: &[Glyph]) -> bool {
    glyphs.iter().any(|glyph| Kind::of(glyph).is_right())
}

/// Where the lines of a page start and end. Lines of 1 direction share the edge they start from,
/// and end anywhere.
#[derive(Default)]
pub(super) struct Edges {
    left: Vec<f64>,
    right: Vec<f64>,
}

impl Edges {
    pub fn of(rows: &[Vec<Glyph>]) -> Self {
        let (mut left, mut right): (Vec<f64>, Vec<f64>) =
            rows.iter().map(|row| super::layout::drawn(row)).unzip();
        left.sort_by(f64::total_cmp);
        right.sort_by(f64::total_cmp);
        Self { left, right }
    }

    /// Whether a line with Arabic or Hebrew in it, from left to right here, starts at its right
    /// end. Where its edges don't tell, its 2 ends do, and then the most of its letters.
    pub fn starts_right(&self, row: &[Glyph]) -> bool {
        let (left, right) = super::layout::drawn(row);
        let shared = |edges: &[f64], at: f64| {
            edges.partition_point(|edge| *edge <= at + SAME_EDGE)
                - edges.partition_point(|edge| *edge < at - SAME_EDGE)
        };
        let (left, right) = (shared(&self.left, left), shared(&self.right, right));
        if left != right {
            return right > left;
        }
        let letters = row.iter().map(Kind::of).filter(|kind| kind.is_letter());
        let from_right: Vec<bool> = letters.map(Kind::is_right).collect();
        match (from_right.first(), from_right.last()) {
            (Some(first), Some(last)) if first == last => *first,
            _ => 2 * from_right.iter().filter(|is_right| **is_right).count() > from_right.len(),
        }
    }
}

/// Puts each mark into the glyph of the letter it stands on. A mark has a place and no width.
pub(super) fn with_marks(glyphs: Vec<Glyph>) -> Vec<Glyph> {
    let (marks, mut letters): (Vec<Glyph>, Vec<Glyph>) = glyphs
        .into_iter()
        .partition(|glyph| glyph.text.chars().all(is_combining_mark));
    for mark in marks {
        let slack = MARK_SLACK * mark.size;
        let after = letters.partition_point(|letter| letter.x0 <= mark.x0 + slack);
        match letters.get_mut(after.saturating_sub(1)) {
            Some(letter) => letter.text.push_str(&mark.text),
            None => letters.push(mark),
        }
    }
    letters
}

/// The glyphs of 1 line, which come from left to right, in the order they are read.
pub(super) fn reading_order(glyphs: &[Glyph], starts_right: bool) -> Vec<Glyph> {
    if starts_right {
        return from_right(glyphs);
    }
    let kinds: Vec<Kind> = glyphs.iter().map(Kind::of).collect();
    let mut ordered = Vec::with_capacity(glyphs.len());
    let mut at = 0;
    while at < glyphs.len() {
        let stop = kinds[at..].iter().position(|kind| *kind == Kind::Left);
        let stop = stop.map_or(glyphs.len(), |stop| at + stop);
        let first = (at..stop).find(|at| kinds[*at].is_right());
        let last = (at..stop).rfind(|at| kinds[*at].is_right());
        if let (Some(mut first), Some(last)) = (first, last) {
            let brackets = glyphs[first..=last]
                .iter()
                .filter(|glyph| is_bracket(glyph));
            if brackets.count() % 2 == 1 && first > at && is_bracket(&glyphs[first - 1]) {
                first -= 1;
            }
            ordered.extend_from_slice(&glyphs[at..first]);
            ordered.extend(from_right(&glyphs[first..=last]));
            at = last + 1;
        }
        let end = (stop + 1).min(glyphs.len());
        ordered.extend_from_slice(&glyphs[at..end]);
        at = end;
    }
    ordered
}

/// Reads from the right end to the left one. Latin words and numbers keep their own order.
fn from_right(glyphs: &[Glyph]) -> Vec<Glyph> {
    let kinds: Vec<Kind> = glyphs.iter().map(Kind::of).collect();
    let mut before = kinds.clone();
    for at in (1..before.len()).rev() {
        if !before[at - 1].is_letter() {
            before[at - 1] = before[at];
        }
    }
    let mut pieces: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < glyphs.len() {
        let end = latin_end(glyphs, &kinds, at)
            .or_else(|| number_end(glyphs, &kinds, before[at], at))
            .unwrap_or(at + 1);
        pieces.push((at, end));
        at = end;
    }
    let mut ordered = Vec::with_capacity(glyphs.len());
    let mut brackets = Vec::new();
    for (start, end) in pieces.into_iter().rev() {
        if is_bracket(&glyphs[start]) && end == start + 1 {
            brackets.push(ordered.len());
        }
        ordered.extend_from_slice(&glyphs[start..end]);
    }
    for at in brackets {
        turn(&mut ordered, at);
    }
    ordered
}

/// The end of the text from here that reads from left to right: a Latin letter, or a number right
/// before one such as in "3D", up to the last letter, number or closed bracket.
fn latin_end(glyphs: &[Glyph], kinds: &[Kind], start: usize) -> Option<usize> {
    let first = kinds[start..].iter().find(|kind| **kind != Kind::Digit)?;
    if *first != Kind::Left {
        return None;
    }
    let (mut end, mut open) = (start, 0_usize);
    for (at, kind) in kinds.iter().enumerate().skip(start) {
        match kind {
            Kind::Left | Kind::Digit => end = at + 1,
            Kind::Other => match pair(&glyphs[at]) {
                Some((_, true)) => open += 1,
                Some((_, false)) if open == 0 => break,
                Some((_, false)) => {
                    open -= 1;
                    end = at + 1;
                }
                None => {}
            },
            Kind::Hebrew | Kind::Arabic | Kind::ArabicDigit => break,
        }
    }
    Some(end)
}

/// The end of the number that starts here, when `before` is the letter read before it. After an
/// Arabic letter, a dash or a percent sign is not part of the number, so "85%" stands there with
/// its sign on the left.
fn number_end(glyphs: &[Glyph], kinds: &[Kind], before: Kind, start: usize) -> Option<usize> {
    let is = |at: usize, signs: &str| {
        let mut chars = glyphs
            .get(at)
            .into_iter()
            .flat_map(|glyph| glyph.text.chars());
        chars.next().is_some_and(|c| signs.contains(c)) && chars.next().is_none()
    };
    let is_digit = |at: usize| kinds.get(at).is_some_and(|kind| kind.is_digit());
    let is_unit = |at: usize| is(at, "%‰٪°#$€£¥₹₪");
    let first = if is_unit(start) { start + 1 } else { start };
    if !is_digit(first) {
        return None;
    }
    let is_arabic = kinds[first] == Kind::ArabicDigit || before == Kind::Arabic;
    if is_arabic && first > start {
        return None;
    }
    let mut end = first + 1;
    loop {
        let joins = is(end, ",.:/،\u{a0}") || !is_arabic && is(end, "+-\u{2212}");
        if is_digit(end) {
            end += 1;
        } else if joins && is_digit(end + 1) {
            end += 2;
        } else {
            break;
        }
    }
    Some(if !is_arabic && is_unit(end) {
        end + 1
    } else {
        end
    })
}

/// The bracket's place in [`PAIRS`], and whether it opens.
fn pair(glyph: &Glyph) -> Option<(usize, bool)> {
    let mut chars = glyph.text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let at = PAIRS
        .iter()
        .position(|(open, close)| c == *open || c == *close)?;
    Some((at, PAIRS[at].0 == c))
}

fn is_bracket(glyph: &Glyph) -> bool {
    pair(glyph).is_some()
}

/// Some tools name a bracket by its shape on the page, and the shape is turned in Arabic text. A
/// bracket behind a space opens, and 1 in front of a space closes.
fn turn(glyphs: &mut [Glyph], at: usize) {
    let is_free = |at: Option<usize>| {
        let glyph = at.and_then(|at| glyphs.get(at));
        glyph.is_none_or(|glyph| glyph.text.trim().is_empty())
    };
    let opens = match (is_free(at.checked_sub(1)), is_free(Some(at + 1))) {
        (true, false) => true,
        (false, true) => false,
        _ => return,
    };
    if let Some((of, _)) = pair(&glyphs[at]) {
        let (open, close) = PAIRS[of];
        glyphs[at].text = if opens { open } else { close }.to_string();
    }
}
