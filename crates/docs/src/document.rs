//! The paragraphs of a word processor file, and how they become markdown blocks.

use std::collections::HashMap;

use crate::markdown::{
    Block, Run, after_bullet, common_size, heading, is_section_title, level_by_size, plain,
};

const MAX_STYLE_CHAIN: usize = 16;
pub(crate) const ITEM_BYTES: usize = 20;
const MAX_PAGE_LABEL: usize = 10;
pub(crate) const TAB: char = '\t';
pub(crate) const BREAK: char = '\n';

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Style {
    #[default]
    Text,
    Title,
    Heading(usize),
}

impl Style {
    pub fn named(name: &str) -> Self {
        let name = name.to_lowercase().replace("_20_", " ");
        if name == "title" {
            return Self::Title;
        }
        let level = name
            .strip_prefix("heading")
            .and_then(|level| level.trim().parse().ok());
        level.map_or(Self::Text, Self::Heading)
    }
}

/// A run's text holds a tab where the row moves to its next cell, and a line break where the line
/// ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Paragraph {
    pub style: Style,
    pub list: bool,
    pub page_number: bool,
    pub runs: Vec<(Run, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Paragraph(Paragraph),
    Row(Vec<Vec<Item>>),
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Look {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub size: Option<f64>,
}

impl Look {
    pub fn over(self, below: Self) -> Self {
        Self {
            bold: self.bold.or(below.bold),
            italic: self.italic.or(below.italic),
            size: self.size.or(below.size),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Definition {
    pub name: String,
    pub parent: Option<String>,
    pub look: Look,
    pub list: Option<bool>,
}

#[derive(Debug, Default)]
pub(crate) struct Styles(HashMap<String, Definition>);

impl Styles {
    pub fn size(&self) -> usize {
        self.0.len() * ITEM_BYTES
    }

    pub fn add(&mut self, id: String, definition: Definition) {
        self.0.insert(id, definition);
    }

    pub fn resolve(&self, id: &str) -> (Style, bool, Look) {
        let (mut style, mut list, mut look) = (Style::Text, None, Look::default());
        let mut next = self.0.get(id);
        for _ in 0..MAX_STYLE_CHAIN {
            let Some(definition) = next else {
                break;
            };
            if style == Style::Text {
                style = Style::named(&definition.name);
            }
            list = list.or(definition.list);
            look = look.over(definition.look);
            next = definition.parent.as_ref().and_then(|id| self.0.get(id));
        }
        (style, list == Some(true), look)
    }
}

#[derive(Default)]
pub(crate) struct Builder {
    items: Vec<Item>,
    open: Vec<Paragraph>,
    outer: Vec<Vec<Item>>,
    rows: Vec<Vec<Vec<Item>>>,
    size: usize,
}

impl Builder {
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn start_paragraph(&mut self) {
        self.size += ITEM_BYTES;
        self.open.push(Paragraph::default());
    }

    pub fn paragraph(&mut self) -> Option<&mut Paragraph> {
        self.open.last_mut()
    }

    pub fn push(&mut self, text: &str, look: Look, default_size: f64) {
        let Some(paragraph) = self.open.last_mut().filter(|_| !text.is_empty()) else {
            return;
        };
        self.size += text.len();
        let (bold, italic) = (look.bold == Some(true), look.italic == Some(true));
        let size = look.size.unwrap_or(default_size);
        match paragraph.runs.last_mut() {
            Some((run, last)) if (run.bold, run.italic, *last) == (bold, italic, size) => {
                run.text.push_str(text)
            }
            _ => {
                self.size += ITEM_BYTES;
                paragraph.runs.push((
                    Run {
                        text: text.to_owned(),
                        bold,
                        italic,
                    },
                    size,
                ));
            }
        }
    }

    pub fn end_paragraph(&mut self) {
        let written = self
            .open
            .pop()
            .filter(|paragraph| !paragraph.runs.is_empty());
        self.items.extend(written.map(Item::Paragraph));
    }

    pub fn start_row(&mut self) {
        self.rows.push(Vec::new());
    }

    pub fn start_cell(&mut self) {
        self.size += ITEM_BYTES;
        self.outer.push(std::mem::take(&mut self.items));
    }

    pub fn end_cell(&mut self) {
        let cell = std::mem::replace(&mut self.items, self.outer.pop().unwrap_or_default());
        if let Some(row) = self.rows.last_mut() {
            row.push(cell);
        }
    }

    pub fn end_row(&mut self) {
        self.items.extend(self.rows.pop().map(Item::Row));
    }

    pub fn take(&mut self) -> Vec<Item> {
        std::mem::take(&mut self.items)
    }
}

impl Paragraph {
    fn text(&self) -> String {
        self.runs.iter().map(|(run, _)| run.text.as_str()).collect()
    }

    fn size(&self) -> f64 {
        common_size(
            self.runs
                .iter()
                .map(|(run, size)| (*size, run.text.trim().chars().count())),
        )
    }

    fn is_page_number(&self) -> bool {
        self.page_number
            && self.text().chars().filter(|c| c.is_alphabetic()).count() <= MAX_PAGE_LABEL
    }
}

/// Adds a header or a footer. A file can hold 1 copy for the first page, 1 for the left pages and 1
/// for the rest.
pub(crate) fn add_once(parts: &mut Vec<Vec<Item>>, part: Vec<Item>) {
    if !parts.contains(&part) {
        parts.push(part);
    }
}

struct Levels {
    body: f64,
    largest: f64,
    shift: usize,
}

pub(crate) fn blocks(items: Vec<Item>) -> Vec<Block> {
    let mut all = Vec::new();
    paragraphs(&items, &mut all);
    let text = |paragraph: &&&Paragraph| !paragraph.text().trim().is_empty();
    let body = common_size(
        all.iter()
            .map(|paragraph| (paragraph.size(), paragraph.text().chars().count())),
    );
    let largest = all
        .iter()
        .filter(text)
        .map(|paragraph| paragraph.size())
        .fold(0.0, f64::max);
    let count = |style: Style| {
        all.iter()
            .filter(text)
            .filter(|paragraph| paragraph.style == style)
            .count()
    };
    let sized_title = all.iter().filter(text).any(|paragraph| {
        paragraph.style == Style::Text
            && !paragraph.list
            && level_by_size(paragraph.size(), body, largest) == Some(1)
    });
    let named = count(Style::Title) > 0 || sized_title || count(Style::Heading(1)) > 1;
    let levels = Levels {
        body,
        largest,
        shift: usize::from(named),
    };
    items
        .into_iter()
        .flat_map(|item| item_blocks(item, &levels))
        .collect()
}

fn paragraphs<'i>(items: &'i [Item], out: &mut Vec<&'i Paragraph>) {
    for item in items {
        match item {
            Item::Paragraph(paragraph) => out.push(paragraph),
            Item::Row(cells) => cells.iter().for_each(|cell| paragraphs(cell, out)),
        }
    }
}

fn item_blocks(item: Item, levels: &Levels) -> Vec<Block> {
    match item {
        Item::Paragraph(paragraph) => paragraph_blocks(&paragraph, levels),
        Item::Row(cells) => {
            let cells = cells.into_iter().map(|cell| {
                cell.into_iter()
                    .flat_map(|item| item_blocks(item, levels))
                    .collect()
            });
            row_blocks(cells.filter(|cell: &Vec<Block>| !cell.is_empty()).collect())
        }
    }
}

fn row_blocks(cells: Vec<Vec<Block>>) -> Vec<Block> {
    let line = |cell: &Vec<Block>| matches!(cell.first(), Some(Block::Paragraph(_)));
    if cells.iter().filter(|cell| cell.len() > 1).count() > 1 || !cells.iter().all(line) {
        return cells.into_iter().flatten().collect();
    }
    let mut row = Vec::new();
    let mut rest = Vec::new();
    for cell in cells {
        let mut blocks = cell.into_iter();
        if let Some(Block::Paragraph(cells)) = blocks.next() {
            row.extend(cells);
        }
        rest.extend(blocks);
    }
    rest.insert(0, Block::Paragraph(row));
    rest
}

fn paragraph_blocks(paragraph: &Paragraph, levels: &Levels) -> Vec<Block> {
    let runs: Vec<Run> = paragraph.runs.iter().map(|(run, _)| run.clone()).collect();
    let text = plain(&runs);
    if text.is_empty() || paragraph.is_page_number() {
        return Vec::new();
    }
    let level = match paragraph.style {
        Style::Title => Some(1),
        Style::Heading(level) => Some(level + levels.shift),
        Style::Text if paragraph.list => None,
        Style::Text => level_by_size(paragraph.size(), levels.body, levels.largest)
            .or_else(|| is_section_title(&text).then_some(2)),
    };
    if let Some(level) = level {
        return vec![heading(level, text)];
    }
    if paragraph.list {
        return vec![Block::Bullet(runs)];
    }
    split(&runs, BREAK)
        .into_iter()
        .map(|line| match after_bullet(plain(&line).as_str()) {
            Some(_) => Block::Bullet(without_mark(line)),
            None => Block::Paragraph(split(&line, TAB)),
        })
        .collect()
}

fn without_mark(mut runs: Vec<Run>) -> Vec<Run> {
    if let Some(run) = runs.iter_mut().find(|run| !run.text.trim().is_empty()) {
        let text = run.text.trim_start();
        run.text = text.chars().skip(1).collect();
    }
    runs
}

fn split(runs: &[Run], at: char) -> Vec<Vec<Run>> {
    let mut parts = vec![Vec::new()];
    for run in runs {
        for (index, text) in run.text.split(at).enumerate() {
            if index > 0 {
                parts.push(Vec::new());
            }
            if let Some(part) = parts.last_mut() {
                part.push(Run {
                    text: text.to_owned(),
                    ..run.clone()
                });
            }
        }
    }
    parts
}
