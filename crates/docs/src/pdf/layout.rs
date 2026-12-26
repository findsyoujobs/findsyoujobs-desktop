//! Rebuilds a resume's blocks from the places of its glyphs, because a PDF has no paragraphs.
//!
//! A page's glyphs become lines, with a space or a cell mark in each gap. Lines that repeat at the
//! same height on 2 pages stay once, and page numbers go. The rest splits into groups where the
//! text jumps, and sizes, bold text and bullets give each line its block.

use std::collections::{HashMap, HashSet};

use unicode_normalization::UnicodeNormalization;

use super::direction::{Edges, has_right_to_left, reading_order, with_marks};
use super::text::{Dot, Glyph, PageText};
use crate::ImportError;
use crate::limits::Deadline;
use crate::markdown::{
    BULLETS, Block, Run, after_bullet, common_size, heading, is_section_title, level_by_size,
    plain, readable,
};

const BOLD_SHARE: f64 = 0.75;
const PARAGRAPH_GAP: f64 = 1.6;
const MAX_PARAGRAPH_GAP: f64 = 2.2;
const BLOCK_GAP: f64 = 4.0;
const WORD_GAP: f64 = 0.15;
const WORD_GAP_POINTS: f64 = 2.5;
const CELL_GAP: f64 = 0.7;
const WIDE_CELL_GAP: f64 = 1.5;
const WRAP_WIDTH: f64 = 12.0;
const EDGE_ZONE: f64 = 0.12;
const CELL: &str = "\t";
const CJK_NO_START: &str = "、。，．）」』】！？ー々ぁぃぅぇぉっゃゅょァィゥェォッャュョ";
/// Where something starts and where it ends, on 1 axis.
type Extent = (f64, f64);

fn extent(parts: impl IntoIterator<Item = Extent>) -> Extent {
    parts.into_iter().fold((f64::MAX, f64::MIN), |whole, part| {
        (whole.0.min(part.0), whole.1.max(part.1))
    })
}

fn width((start, end): Extent) -> f64 {
    end - start
}

/// The same extent on an axis that grows the way the line reads.
fn along((start, end): Extent, starts_right: bool) -> Extent {
    if starts_right {
        (-end, -start)
    } else {
        (start, end)
    }
}

/// From the first letter of a row to its last one, without the spaces around them.
pub(super) fn drawn(row: &[Glyph]) -> Extent {
    let letters = row.iter().filter(|glyph| glyph.text != " ");
    extent(letters.map(|glyph| (glyph.x0, glyph.x1)))
}

fn middle((start, end): Extent) -> f64 {
    f64::midpoint(start, end)
}

#[derive(Clone, Debug)]
struct Cell {
    runs: Vec<Run>,
    x: Extent,
}

#[derive(Clone, Debug)]
struct Line {
    cells: Vec<Cell>,
    y: f64,
    size: f64,
    first_word: f64,
    bullet: bool,
    bold: bool,
    starts_right: bool,
}

impl Line {
    fn x(&self) -> Extent {
        extent(self.cells.iter().map(|cell| cell.x))
    }

    fn text(&self) -> String {
        self.cells
            .iter()
            .map(|cell| plain(&cell.runs))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

struct Flow {
    lines: Vec<Line>,
    edges: Extent,
    spacing: f64,
}

impl Flow {
    fn new(lines: Vec<Line>, edges: Extent) -> Self {
        let gaps = lines
            .windows(2)
            .filter(|pair| pair[0].size == pair[1].size)
            .map(|pair| (pair[1].y - pair[0].y) / pair[1].size);
        let spacing = gaps.fold(f64::MAX, f64::min);
        Self {
            lines,
            edges,
            spacing: (1.1 * spacing).clamp(PARAGRAPH_GAP, MAX_PARAGRAPH_GAP),
        }
    }
}

pub(crate) struct Layout {
    pages: Vec<Vec<Line>>,
    heights: Vec<f64>,
}

impl Layout {
    pub fn new() -> Self {
        Self {
            pages: Vec::new(),
            heights: Vec::new(),
        }
    }

    pub fn page(&mut self, page: PageText, deadline: &Deadline) -> Result<usize, ImportError> {
        self.heights.push(page.height);
        let lines = page_lines(page, deadline)?;
        let words = lines.iter().map(|line| words(&line.text())).sum();
        self.pages.push(lines);
        Ok(words)
    }

    pub fn blocks(mut self, hyphenated: bool) -> Vec<Block> {
        drop_running_lines(&mut self.pages, &self.heights);
        let body = body_size(&self.pages);
        let title = self
            .pages
            .iter()
            .flatten()
            .map(|line| line.size)
            .fold(0.0, f64::max);
        let mut flows = Vec::new();
        for page in self.pages {
            let edges = extent(page.iter().map(Line::x));
            flows.extend(group(page).into_iter().map(|lines| Flow::new(lines, edges)));
        }
        assemble(flows, body, title, hyphenated)
    }
}

fn words(text: &str) -> usize {
    let cjk = text.chars().filter(|c| is_cjk(*c)).count();
    cjk + text
        .split_whitespace()
        .filter(|word| !word.contains(|c| is_cjk(c) || c == char::REPLACEMENT_CHARACTER))
        .count()
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
}

fn page_lines(page: PageText, deadline: &Deadline) -> Result<Vec<Line>, ImportError> {
    let mut rows: Vec<Vec<Glyph>> = Vec::new();
    for mut glyph in page.glyphs {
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
    let edges = Edges::of(&rows);
    let mut lines = Vec::new();
    for row in rows {
        deadline.check()?;
        lines.extend(line(row, &edges));
    }
    attach_dots(&mut lines, &page.dots, deadline)?;
    Ok(lines)
}

fn same_baseline(a: &Glyph, b: &Glyph) -> bool {
    (a.y - b.y).abs() <= (0.35 * a.size.max(b.size)).max(2.0)
}

fn line(mut glyphs: Vec<Glyph>, edges: &Edges) -> Option<Line> {
    glyphs.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    let is_mixed = has_right_to_left(&glyphs);
    if is_mixed {
        glyphs = with_marks(glyphs);
    }
    let starts_right = is_mixed && edges.starts_right(&glyphs);
    let glyphs = drop_doubles(glyphs);
    let size = common_size(
        glyphs
            .iter()
            .map(|glyph| (glyph.size, glyph.text.trim().chars().count())),
    );
    let y = glyphs.first()?.y;
    let mut items = separate(glyphs, size);
    if is_mixed {
        items = read(&items, starts_right);
    }
    let bullet = strip_bullet(&mut items);
    let first_word = first_word(&items);
    let cells = join_separators(
        items
            .split(|glyph| glyph.text == CELL)
            .filter_map(cell)
            .collect(),
    );
    let bold = cells
        .iter()
        .all(|cell| cell.runs.iter().all(|run| run.bold));
    (!cells.is_empty()).then_some(Line {
        cells,
        y,
        size,
        first_word,
        bullet,
        bold,
        starts_right,
    })
}

/// The cells of a line in the order they are read, and the glyphs of each in theirs.
fn read(items: &[Glyph], starts_right: bool) -> Vec<Glyph> {
    let mut cells: Vec<&[Glyph]> = items.split_inclusive(|glyph| glyph.text == CELL).collect();
    if starts_right {
        cells.reverse();
    }
    let mut ordered = Vec::with_capacity(items.len());
    for cell in cells {
        let (mark, glyphs) = match cell.split_last() {
            Some((mark, glyphs)) if mark.text == CELL => (Some(mark), glyphs),
            _ => (None, cell),
        };
        ordered.extend(reading_order(glyphs, starts_right));
        ordered.extend(mark.cloned());
    }
    ordered
}

fn body_size(pages: &[Vec<Line>]) -> f64 {
    common_size(
        pages
            .iter()
            .flatten()
            .map(|line| (line.size, line.text().chars().count())),
    )
}

/// Some tools print bold text by drawing it twice, a hair apart.
fn drop_doubles(glyphs: Vec<Glyph>) -> Vec<Glyph> {
    let mut out: Vec<Glyph> = Vec::with_capacity(glyphs.len());
    for glyph in glyphs {
        match out.last_mut() {
            Some(last)
                if last.text == glyph.text
                    && glyph.text != " "
                    && (last.x0 - glyph.x0).abs() <= 0.15 * glyph.size =>
            {
                last.bold = true;
            }
            _ => out.push(glyph),
        }
    }
    out
}

fn distance(a: &Glyph, b: &Glyph) -> f64 {
    (b.x0 - a.x1).max(a.x0 - b.x1).max(0.0)
}

fn separate(glyphs: Vec<Glyph>, size: f64) -> Vec<Glyph> {
    let mut drawn: Vec<(Glyph, bool)> = Vec::with_capacity(glyphs.len());
    let mut spaced = false;
    for glyph in glyphs {
        if glyph.text == " " {
            spaced = true;
        } else {
            drawn.push((glyph, std::mem::take(&mut spaced)));
        }
    }
    let gaps: Vec<(f64, bool)> = drawn
        .windows(2)
        .map(|pair| (distance(&pair[0].0, &pair[1].0) / size, pair[1].1))
        .collect();
    let mut sorted: Vec<f64> = gaps.iter().map(|(gap, _)| *gap).chain([0.0, 0.0]).collect();
    sorted.sort_by(f64::total_cmp);
    let tracking = sorted[sorted.len() / 2];
    let word_gap = WORD_GAP.min(WORD_GAP_POINTS / size).max(1.6 * tracking);
    let is_space = |(gap, spaced): &(f64, bool)| *spaced || *gap >= word_gap;
    let spaces: Vec<f64> = gaps
        .iter()
        .filter(|gap| is_space(gap))
        .map(|(gap, _)| *gap)
        .collect();
    let narrowest = match spaces[..] {
        [_] => 0.0,
        _ => spaces.iter().copied().fold(f64::MAX, f64::min),
    };
    let cell_gap = CELL_GAP
        .max(2.2 * narrowest)
        .min(WIDE_CELL_GAP.max(2.2 * tracking));
    let marks = gaps
        .iter()
        .map(|gap| is_space(gap).then_some(if gap.0 >= cell_gap { CELL } else { " " }));
    let mut out = Vec::with_capacity(drawn.len());
    for ((glyph, _), mark) in drawn.iter().zip([None].into_iter().chain(marks)) {
        out.extend(mark.map(|mark| Glyph {
            text: mark.to_owned(),
            ..glyph.clone()
        }));
        out.push(glyph.clone());
    }
    out
}

fn strip_bullet(items: &mut Vec<Glyph>) -> bool {
    let start: String = items
        .iter()
        .take(2)
        .map(|glyph| glyph.text.as_str())
        .collect::<String>()
        + "x";
    let bullet = after_bullet(&start).is_some();
    if bullet {
        items.remove(0);
    }
    bullet
}

fn first_word(items: &[Glyph]) -> f64 {
    let Some(first) = items.first() else {
        return 0.0;
    };
    let word: Vec<&Glyph> = if first.text.contains(is_cjk) {
        let closes = |glyph: &&Glyph| glyph.text.starts_with(|c| CJK_NO_START.contains(c));
        std::iter::once(first)
            .chain(items.iter().skip(1).take_while(closes))
            .collect()
    } else {
        items
            .iter()
            .take_while(|glyph| glyph.text != " " && glyph.text != CELL)
            .collect()
    };
    width(extent(word.iter().map(|glyph| (glyph.x0, glyph.x1))))
}

fn cell(glyphs: &[Glyph]) -> Option<Cell> {
    let letters = |glyph: &Glyph| glyph.text.chars().filter(|c| c.is_alphanumeric()).count();
    let heavy: usize = glyphs.iter().filter(|glyph| glyph.bold).map(letters).sum();
    let all: usize = glyphs.iter().map(letters).sum();
    let whole = heavy as f64 >= BOLD_SHARE * all.max(1) as f64;
    let mut runs: Vec<Run> = Vec::new();
    let mut bold = whole;
    for glyph in glyphs {
        if glyph.text != " " {
            bold = glyph.bold || whole;
        }
        match runs.last_mut() {
            Some(run) if run.bold == bold => run.text.push_str(&glyph.text),
            _ => runs.push(Run::new(glyph.text.as_str(), bold)),
        }
    }
    for run in &mut runs {
        run.text = run.text.nfc().collect();
    }
    let x = extent(glyphs.iter().map(|glyph| (glyph.x0, glyph.x1)));
    (!plain(&runs).is_empty()).then_some(Cell { runs, x })
}

fn join_separators(cells: Vec<Cell>) -> Vec<Cell> {
    let lone = |cell: &Cell| {
        let text = plain(&cell.runs);
        text.chars().count() == 1 && (BULLETS.contains(&text) || "|/-–—,".contains(&text))
    };
    let mut out: Vec<Cell> = Vec::new();
    let mut join = false;
    for cell in cells {
        let separator = lone(&cell);
        match out.last_mut() {
            Some(last) if join || separator => {
                last.runs.push(Run::new(" ", false));
                last.runs.extend(cell.runs);
                last.x = extent([last.x, cell.x]);
            }
            _ => out.push(cell),
        }
        join = separator;
    }
    out
}

fn attach_dots(lines: &mut [Line], dots: &[Dot], deadline: &Deadline) -> Result<(), ImportError> {
    for line in lines.iter_mut().filter(|line| !line.bullet) {
        deadline.check()?;
        let (start, _) = along(line.x(), line.starts_right);
        line.bullet = dots.iter().any(|dot| {
            let (width, height) = (dot.x1 - dot.x0, dot.y1 - dot.y0);
            let middle = f64::midpoint(dot.y0, dot.y1);
            let (_, end) = along((dot.x0, dot.x1), line.starts_right);
            let away = start - end;
            (0.1..0.8).contains(&(width / line.size))
                && (0.6..1.7).contains(&(width / height))
                && (0.0..0.8).contains(&((line.y - middle) / line.size))
                && (0.0..2.5).contains(&(away / line.size))
        });
    }
    Ok(())
}

fn drop_running_lines(pages: &mut [Vec<Line>], heights: &[f64]) {
    let count = pages.len();
    let keys = |line: &Line, page: usize| {
        let height = heights[page];
        let edge = !(EDGE_ZONE..1.0 - EDGE_ZONE).contains(&(line.y / height));
        let y = (line.y / 4.0).round() as i64;
        let text = line.text();
        let numbered = without_number(&text, page + 1);
        edge.then_some([(false, y, text), (true, y, numbered)])
    };
    let mut seen: HashMap<(bool, i64, String), usize> = HashMap::new();
    for (index, page) in pages.iter().enumerate() {
        for key in page.iter().filter_map(|line| keys(line, index)).flatten() {
            *seen.entry(key).or_default() += 1;
        }
    }
    let mut kept = HashSet::new();
    for (index, page) in pages.iter_mut().enumerate() {
        page.retain(|line| {
            let Some(keys) = keys(line, index) else {
                return true;
            };
            let repeats = keys
                .iter()
                .any(|key| seen.get(key).is_some_and(|times| *times > 1));
            let known = keys.iter().any(|key| kept.contains(key));
            kept.extend(keys);
            !is_page_number(&line.text(), index + 1, count, repeats) && !known
        });
    }
}

fn without_number(text: &str, page: usize) -> String {
    let page = page.to_string();
    let mut out = String::new();
    for part in text.split_inclusive(|c: char| !c.is_ascii_digit()) {
        let number = part.trim_end_matches(|c: char| !c.is_ascii_digit());
        out.push_str(if number == page { "#" } else { number });
        out.push_str(&part[number.len()..]);
    }
    out
}

fn is_page_number(text: &str, page: usize, count: usize, repeats: bool) -> bool {
    let numbers: Vec<usize> = text
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|number| number.parse().ok())
        .collect();
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    match numbers[..] {
        [number] => repeats && number == page && letters <= 6,
        [number, total] => number == page && total == count && letters <= 10,
        _ => false,
    }
}

fn group(lines: Vec<Line>) -> Vec<Vec<Line>> {
    let mut groups: Vec<Vec<Line>> = Vec::new();
    let mut x = (0.0, 0.0);
    for line in lines {
        let next = groups.last_mut().filter(|group| {
            group.last().is_some_and(|last| {
                let down = (line.y - last.y) / line.size.max(last.size);
                (0.0..BLOCK_GAP).contains(&down) && overlap(line.x(), x)
            })
        });
        match next {
            Some(group) => {
                x = extent([x, line.x()]);
                group.push(line);
            }
            None => {
                x = line.x();
                groups.push(vec![line]);
            }
        }
    }
    groups
}

fn overlap(a: Extent, b: Extent) -> bool {
    a.0 <= b.1 && b.0 <= a.1
}

struct Open {
    level: Option<usize>,
    bullet: bool,
    cells: Vec<Cell>,
    last: Line,
    at: usize,
    edges: Extent,
}

fn assemble(flows: Vec<Flow>, body: f64, title: f64, hyphenated: bool) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut open: Option<Open> = None;
    for flow in flows {
        for line in flow.lines {
            let level = level(&line, body, title);
            if let Some(current) = open.as_mut()
                && let Some(cell) = continued(current, &line, level, flow.spacing)
            {
                append(&mut current.cells[cell], &line, hyphenated);
                current.last = line;
                current.at = cell;
                continue;
            }
            blocks.extend(open.take().map(close));
            open = Some(Open {
                level,
                bullet: line.bullet,
                cells: line.cells.clone(),
                last: line,
                at: 0,
                edges: flow.edges,
            });
        }
    }
    blocks.extend(open.map(close));
    blocks
}

fn level(line: &Line, body: f64, title: f64) -> Option<usize> {
    if line.bullet {
        return None;
    }
    let named = || (line.cells.len() == 1 && is_section_title(&line.text())).then_some(2);
    level_by_size(line.size, body, title).or_else(named)
}

fn continued(open: &Open, line: &Line, level: Option<usize>, spacing: f64) -> Option<usize> {
    let last = &open.last;
    let near = line.y - last.y <= spacing * line.size;
    let same = open.level == level && !line.bullet && (last.size - line.size).abs() <= 0.5;
    if !same || !near || line.cells.len() > 1 {
        return None;
    }
    if level == Some(1) {
        return Some(open.at);
    }
    let apart = |a: f64, b: f64| (a - b).abs();
    let along = |x: Extent| along(x, last.starts_right);
    let x = along(line.x());
    let word = line.first_word + 0.25 * line.size;
    let lower = line.text().chars().next().is_some_and(char::is_lowercase);
    let at = last.cells.iter().position(|cell| {
        let (start, end) = along(cell.x);
        let aligned =
            apart(x.0, start) <= 0.6 * line.size || apart(middle(x), middle((start, end))) <= 1.0;
        let room = along(open.edges).1 - end;
        let bold = cell.runs.iter().all(|run| run.bold);
        let wide = width(cell.x) >= WRAP_WIDTH * line.size;
        room <= word && aligned && bold == line.bold && (wide || lower)
    })?;
    (!is_contact(&last.text()) && !is_contact(&line.text())).then_some(open.at + at)
}

fn is_contact(text: &str) -> bool {
    text.split_whitespace().count() <= 3
        && (text.contains(['@', '+'])
            || text.contains("www.")
            || text.contains("://")
            || text.contains(".com"))
}

fn append(cell: &mut Cell, line: &Line, hyphenated: bool) {
    let before = cell
        .runs
        .last()
        .and_then(|run| run.text.chars().last())
        .unwrap_or(' ');
    let after = line.text().chars().next().unwrap_or(' ');
    let hyphen = before == '-' && after.is_lowercase();
    if hyphen
        && hyphenated
        && let Some(run) = cell.runs.last_mut()
    {
        run.text.pop();
    }
    if !(hyphen || before == '\u{ad}' || is_cjk(before) && is_cjk(after)) {
        cell.runs.push(Run::new(" ", false));
    }
    cell.runs
        .extend(line.cells.iter().flat_map(|cell| cell.runs.clone()));
}

fn close(open: Open) -> Block {
    let runs = || {
        open.cells
            .iter()
            .enumerate()
            .flat_map(|(at, cell)| {
                let mark = (at > 0).then(|| Run::new(crate::markdown::CELL_SEPARATOR, false));
                mark.into_iter().chain(cell.runs.clone())
            })
            .collect::<Vec<_>>()
    };
    match open.level {
        Some(level) => heading(level, plain(&runs())),
        None if open.bullet => Block::Bullet(runs()),
        None => Block::Paragraph(open.cells.into_iter().map(|cell| cell.runs).collect()),
    }
}
