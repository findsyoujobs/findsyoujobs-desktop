//! Reads a tailored resume against the candidate's own, line by line.

use serde::Serialize;

use super::outline::{Line, Outline, Parts, bare, lines, split_outside_brackets};
use super::{Finding, FindingCode, Master, alias, joined};
use crate::page::item;

/// What a tailored resume does differently from the candidate's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Changes {
    /// The candidate's own resume doesn't say this in this place.
    pub added: Vec<String>,
    /// These stand above a line they stood below.
    pub moved_up: Vec<String>,
    pub shortened: Vec<Shortened>,
    pub left_out: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Shortened {
    pub before: String,
    pub after: String,
}

/// What `tailored` does differently from `master`, both in markdown.
pub fn changes(master: &str, tailored: &str) -> Changes {
    let outline = Outline::read(master).unwrap_or_else(|| Outline {
        header: lines(master),
        sections: Vec::new(),
    });
    Walk::over(&outline, tailored).changes()
}

impl Master {
    /// What the resume says that the candidate's own does not, and which of the lines that always
    /// stay are gone or out of their order. Empty when every line is the candidate's own.
    pub fn check(&self, tailored: &str) -> Vec<Finding> {
        let walk = Walk::over(&self.0, tailored);
        let added = walk.changes().added.into_iter();
        let added = added.map(|text| Finding::new(FindingCode::NotInResume, text));
        let missing = walk.missing().into_iter();
        added
            .chain(missing.map(|text| Finding::new(FindingCode::Missing, text)))
            .collect()
    }
}

/// The line's place in its group, and its words now if it is shortened.
type Placed = (usize, Option<String>);

/// Where each line of the tailored resume stands in the candidate's own.
struct Walk<'m> {
    master: &'m Outline,
    header: Vec<usize>,
    sections: Vec<usize>,
    /// The groups of each section, in the order they came.
    groups: Vec<Vec<usize>>,
    /// The lines of each group, in the order they came.
    lines: Vec<Vec<Vec<Placed>>>,
    added: Vec<String>,
}

impl<'m> Walk<'m> {
    fn over(master: &'m Outline, tailored: &str) -> Self {
        let sections = &master.sections;
        let mut walk = Self {
            master,
            header: Vec::new(),
            sections: Vec::new(),
            groups: vec![Vec::new(); sections.len()],
            lines: sections
                .iter()
                .map(|section| vec![Vec::new(); section.groups.len()])
                .collect(),
            added: Vec::new(),
        };
        let texts = lines(tailored);
        let mut at = 0;
        while let Some(text) = texts.get(at) {
            let taken = walk.take(&texts[at..]);
            if taken == 0 {
                walk.added.push(shown(text).to_owned());
            }
            at += taken.max(1);
        }
        walk
    }

    /// Finds the place of the next lines, and says how many it placed.
    fn take(&mut self, texts: &[String]) -> usize {
        let text = &texts[0];
        let header = &self.master.header;
        if self.sections.is_empty()
            && let Some(at) = find(header, &self.header, |line| line == text)
        {
            self.header.push(at);
            return 1;
        }
        let sections = &self.master.sections;
        if let Some(at) = find(sections, &self.sections, |section| section.title == *text) {
            self.sections.push(at);
            return 1;
        }
        let Some(&section) = self.sections.last() else {
            return 0;
        };
        let groups = &sections[section].groups;
        let next = find(groups, &self.groups[section], |group| {
            !group.head.is_empty() && texts.starts_with(&group.head)
        });
        if let Some(at) = next {
            self.groups[section].push(at);
            return groups[at].head.len();
        }
        let has_no_head = |at: usize| groups[at].head.is_empty();
        let open = self.groups[section].last().copied();
        let headless = (0..groups.len()).filter(|at| has_no_head(*at) && Some(*at) != open);
        for group in open.into_iter().chain(headless) {
            let taken: Vec<usize> = self.lines[section][group]
                .iter()
                .map(|(at, _)| *at)
                .collect();
            let of = &groups[group].lines;
            let words = item(text).map_or(text.as_str(), |(_, point)| point);
            let is_bullet = item(text).is_some();
            let whole = find(of, &taken, |line| {
                line.is_bullet == is_bullet && line.text == words
            });
            let place = whole.map(|at| (at, None)).or_else(|| {
                let part = |line: &Line| line.is_bullet == is_bullet && line.is_part(words);
                find(of, &taken, part).map(|at| (at, Some(words.to_owned())))
            });
            if let Some(place) = place {
                if !self.groups[section].contains(&group) {
                    self.groups[section].push(group);
                }
                self.lines[section][group].push(place);
                return 1;
            }
        }
        0
    }

    fn changes(&self) -> Changes {
        let mut changes = Changes {
            added: self.added.clone(),
            ..Changes::default()
        };
        let header = self.master.header.iter().enumerate();
        let gone = header.filter(|(at, _)| !self.header.contains(at));
        changes
            .left_out
            .extend(gone.map(|(_, line)| shown(line).to_owned()));
        let sections = &self.master.sections;
        for at in moved_up(&self.sections) {
            changes.moved_up.push(shown(&sections[at].title).to_owned());
        }
        for (at, section) in sections.iter().enumerate() {
            if !self.sections.contains(&at) {
                changes.left_out.push(shown(&section.title).to_owned());
            }
            for group in moved_up(&self.groups[at]) {
                let head = section.groups[group].head.first();
                changes
                    .moved_up
                    .extend(head.map(|line| shown(line).to_owned()));
            }
            for (group, of) in section.groups.iter().enumerate() {
                if !self.groups[at].contains(&group) {
                    let head = of.head.iter().map(|line| shown(line).to_owned());
                    changes.left_out.extend(head);
                }
                let placed = &self.lines[at][group];
                let order: Vec<usize> = placed.iter().map(|(line, _)| *line).collect();
                for line in moved_up(&order) {
                    changes.moved_up.push(of.lines[line].text.clone());
                }
                for (line, after) in placed {
                    changes
                        .shortened
                        .extend(after.clone().map(|after| Shortened {
                            before: of.lines[*line].text.clone(),
                            after,
                        }));
                }
                let lines = of.lines.iter().enumerate();
                let gone = lines.filter(|(line, _)| !order.contains(line));
                changes
                    .left_out
                    .extend(gone.map(|(_, line)| line.text.clone()));
            }
        }
        changes
    }

    fn missing(&self) -> Vec<String> {
        let header = (0..self.master.header.len()).collect::<Vec<usize>>();
        let header = gone_or_late(&header, &self.header).into_iter();
        let mut missing: Vec<String> = header
            .map(|at| shown(&self.master.header[at]).to_owned())
            .collect();
        for (section, placed) in self.master.sections.iter().zip(&self.groups) {
            let groups = &section.groups;
            let kept: Vec<usize> = (0..groups.len()).filter(|at| groups[*at].is_kept).collect();
            for group in gone_or_late(&kept, placed) {
                missing.extend(
                    groups[group]
                        .head
                        .first()
                        .map(|line| shown(line).to_owned()),
                );
            }
        }
        missing
    }
}

/// Which of the ones that always stay are not placed, or are placed before one they stood below.
fn gone_or_late(stay: &[usize], placed: &[usize]) -> Vec<usize> {
    let mut last = None;
    let is_wrong = |at: &&usize| {
        let place = placed.iter().position(|placed| placed == *at);
        let is_wrong = place.is_none() || place < last;
        last = last.max(place);
        is_wrong
    };
    stay.iter().filter(is_wrong).copied().collect()
}

fn shown(line: &str) -> &str {
    bare(item(line).map_or(line, |(_, point)| point))
}

/// The first of `all` that is not taken yet and that fits.
fn find<T>(all: &[T], taken: &[usize], fits: impl Fn(&T) -> bool) -> Option<usize> {
    (0..all.len()).find(|at| fits(&all[*at]) && !taken.contains(at))
}

/// The places that came before one they stood below.
fn moved_up(order: &[usize]) -> Vec<usize> {
    let mut lowest = usize::MAX;
    let mut moved: Vec<usize> = Vec::new();
    for at in order.iter().rev() {
        if *at > lowest {
            moved.push(*at);
        }
        lowest = lowest.min(*at);
    }
    moved.reverse();
    moved
}

impl Line {
    /// Whether the words are parts of this line, put together as [`Line::written`] does.
    fn is_part(&self, words: &str) -> bool {
        match &self.parts {
            Parts::Whole => false,
            Parts::Sentences(all) => {
                let all: Vec<&str> = all.iter().map(String::as_str).collect();
                (0..all.len()).any(|from| {
                    words.starts_with(all[from])
                        && (from + 1..=all.len()).any(|to| joined(&all[from..to]) == words)
                })
            }
            Parts::Items {
                label,
                separator,
                items,
            } => {
                let Some(rest) = words.strip_prefix(label.as_str()) else {
                    return false;
                };
                let mut left: Vec<&String> = items.iter().collect();
                split_outside_brackets(rest, separator.trim())
                    .iter()
                    .all(|part| {
                        let same = left
                            .iter()
                            .position(|item| alias::is_same(item, part.trim()));
                        same.map(|at| left.swap_remove(at)).is_some()
                    })
            }
        }
    }
}
