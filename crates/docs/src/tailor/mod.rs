//! Builds a resume for 1 job out of the lines of the candidate's own resume.
//!
//! A model says which lines to use and in what order. It writes none of them, so the words, the
//! numbers and the dates of the result are the candidate's own. [`Master::check`] then reads the
//! result again, line by line, without a look at what the model asked for.

mod about;
mod alias;
mod compare;
mod degree;
mod outline;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub use about::{About, about};
pub use compare::{Changes, Shortened, changes};
pub use degree::{Degree, Level};
use outline::{Group, Line, Outline, Parts, Section, bare};

/// A line of the resume to use, by its number in [`Master::numbered`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub line: usize,
    /// The parts of the line to use, counted from 1. Empty for the whole line.
    pub parts: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FindingCode {
    /// The answer holds words of the model's own.
    OwnWords,
    /// The resume has no line with this number.
    UnknownLine,
    LineTwice,
    /// The line has no part with this number, or the same part is asked for twice.
    UnknownPart,
    /// The sentences are not neighbours in their order.
    PartsApart,
    NothingPicked,
    /// A job that has lines in the resume is left with none.
    JobEmpty,
    /// An item of a line of skills is left out.
    SkillsCut,
    /// A part of the summary is left out, and another part stays.
    SummaryCut,
    /// The resume doesn't say this where the new one says it.
    NotInResume,
    /// A name, a contact line, a job or a degree is gone or out of its place.
    Missing,
}

/// Why a resume that a model put together is held back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Finding {
    pub code: FindingCode,
    /// The words or the line number it is about.
    pub text: String,
}

impl Finding {
    pub fn new(code: FindingCode, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
        }
    }
}

/// The name at the top of a resume: its first heading that names no section, or its first line that
/// is no contact.
pub fn name(markdown: &str) -> Option<String> {
    outline::name(markdown)
}

/// The candidate's own resume, taken apart.
pub struct Master(Outline);

/// A numbered line of the resume, and the job, the degree or the project that it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub line: String,
    /// The lines that name the job, the degree or the project. Empty when the line belongs to none.
    pub head: Vec<String>,
    /// Every line under that head. A line that belongs to nothing stands alone here.
    pub lines: Vec<String>,
}

/// A line that a number stands for: a group's head, or 1 line of the group.
struct Numbered<'m> {
    section: usize,
    group: usize,
    line: Option<&'m Line>,
}

impl Master {
    /// `None` when the resume has no section with lines to choose from.
    pub fn read(markdown: &str) -> Option<Self> {
        let master = Self(Outline::read(markdown)?);
        (!master.lines().is_empty()).then_some(master)
    }

    fn lines(&self) -> Vec<Numbered<'_>> {
        let mut lines = Vec::new();
        for (section, of) in self.0.sections.iter().enumerate() {
            for (group, of) in of.groups.iter().enumerate() {
                if of.has_own_number() {
                    lines.push(Numbered {
                        section,
                        group,
                        line: None,
                    });
                }
                lines.extend(of.lines.iter().map(|line| Numbered {
                    section,
                    group,
                    line: Some(line),
                }));
            }
        }
        lines
    }

    /// The resume as a model reads it: each line that can be left out or moved has a number, and
    /// so has each part of it. The name and the contact lines are not in it.
    pub fn numbered(&self) -> String {
        let mut text = String::new();
        let mut number = 0;
        let mut next = || {
            number += 1;
            number
        };
        for section in &self.0.sections {
            line(&mut text, &format!("## {}", bare(&section.title)));
            for group in &section.groups {
                let head: Vec<&str> = group.head.iter().map(|head| bare(head)).collect();
                if group.has_own_number() {
                    line(&mut text, &format!("[{}] {}", next(), head.join(" / ")));
                } else if !head.is_empty() {
                    line(&mut text, &format!("(always there) {}", head.join(" / ")));
                }
                for of in &group.lines {
                    line(&mut text, &format!("[{}] {}", next(), of.numbered()));
                }
            }
        }
        text
    }

    /// Where the line with this number in [`Master::numbered`] stands. `None` when no line has it.
    pub fn entry(&self, number: usize) -> Option<Entry> {
        let at = self.lines().into_iter().nth(number.checked_sub(1)?)?;
        let section = self.0.sections.get(at.section)?;
        let head = section.head_of(at.group);
        let line = match at.line {
            Some(line) => line.text.clone(),
            None => head.join(", "),
        };
        let lines = match head.is_empty() {
            true => vec![line.clone()],
            false => {
                let lines = &section.groups.get(at.group)?.lines;
                lines.iter().map(|line| line.text.clone()).collect()
            }
        };
        let head = head.into_iter().map(str::to_owned).collect();
        Some(Entry { line, head, lines })
    }

    /// The resume that the picks make, or what is wrong with them. A skill in a list takes the
    /// posting's spelling when both names mean the same, such as Postgres for PostgreSQL.
    pub fn tailored(&self, picks: &[Pick], posting: &str) -> Result<String, Vec<Finding>> {
        let lines = self.lines();
        let findings = wrong_with(picks, &lines, &self.0.sections);
        if !findings.is_empty() {
            return Err(findings);
        }
        let picked: Vec<(&Pick, &Numbered<'_>)> = picks
            .iter()
            .filter_map(|pick| Some((pick, lines.get(pick.line.checked_sub(1)?)?)))
            .collect();
        let mut blocks = vec![self.0.header.join("\n")];
        let sections = &self.0.sections;
        let ordered = (0..sections.len()).filter(|at| sections[*at].is_ordered());
        for section in in_order(picked.iter().map(|(_, at)| at.section), ordered) {
            let of = &sections[section];
            let here: Vec<_> = picked
                .iter()
                .filter(|(_, at)| at.section == section)
                .collect();
            let kept = (0..of.groups.len()).filter(|at| of.groups[*at].is_kept);
            let mut groups = in_order(here.iter().map(|(_, at)| at.group), kept);
            if of.is_ordered() {
                groups.sort_unstable();
            }
            blocks.push(of.title.clone());
            for group in groups {
                let head = &of.groups[group].head;
                if !head.is_empty() {
                    blocks.push(head.join("\n"));
                }
                let lines = here.iter().filter(|(_, at)| at.group == group);
                let lines: Vec<String> = lines
                    .filter_map(|(pick, at)| Some(at.line?.written(&pick.parts, posting)))
                    .collect();
                if !lines.is_empty() {
                    blocks.push(lines.join("\n"));
                }
            }
        }
        blocks.retain(|block| !block.is_empty());
        Ok(blocks.join("\n\n") + "\n")
    }
}

fn line(text: &mut String, line: &str) {
    let flat: Vec<&str> = line.split_whitespace().collect();
    text.push_str(&flat.join(" "));
    text.push('\n');
}

/// The places picked, each once, in the order they were picked. One that always stays and that no
/// pick names goes behind the one it stood behind.
fn in_order(picked: impl Iterator<Item = usize>, stay: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut seen = HashSet::new();
    let mut order: Vec<usize> = picked.filter(|at| seen.insert(*at)).collect();
    for at in stay.filter(|at| !seen.contains(at)) {
        let before = order.iter().filter(|other| **other < at).max();
        let place = before.and_then(|before| order.iter().position(|other| other == before));
        order.insert(place.map_or(0, |place| place + 1), at);
    }
    order
}

fn wrong_with(picks: &[Pick], lines: &[Numbered<'_>], sections: &[Section]) -> Vec<Finding> {
    if picks.is_empty() {
        return vec![Finding::new(FindingCode::NothingPicked, "")];
    }
    let mut findings = Vec::new();
    let mut seen = HashSet::new();
    let mut whole = HashSet::new();
    for pick in picks {
        let number = pick.line.to_string();
        let Some(at) = pick.line.checked_sub(1).and_then(|at| lines.get(at)) else {
            findings.push(Finding::new(FindingCode::UnknownLine, number));
            continue;
        };
        if !seen.insert(pick.line) {
            findings.push(Finding::new(FindingCode::LineTwice, number));
            continue;
        }
        let parts = at.line.map_or(&Parts::Whole, |line| &line.parts);
        let mut asked = HashSet::new();
        let is_known = |part: &usize| (1..=parts.all().len()).contains(part);
        if !pick
            .parts
            .iter()
            .all(|part| is_known(part) && asked.insert(*part))
        {
            findings.push(Finding::new(FindingCode::UnknownPart, number));
        } else if matches!(parts, Parts::Sentences(_))
            && !pick.parts.is_sorted_by(|one, next| one + 1 == *next)
        {
            findings.push(Finding::new(FindingCode::PartsApart, number));
        } else if pick.parts.is_empty() || pick.parts.len() == parts.all().len() {
            whole.insert(pick.line);
        } else if matches!(parts, Parts::Items { .. }) {
            findings.push(Finding::new(FindingCode::SkillsCut, number));
        }
    }
    for (at, section) in sections.iter().enumerate() {
        let title = bare(&section.title);
        let numbers = |group: Option<usize>| {
            let here = move |line: &Numbered<'_>| {
                line.section == at && group.is_none_or(|group| line.group == group)
            };
            (1..)
                .zip(lines)
                .filter(move |(_, line)| here(line))
                .map(|(number, _)| number)
        };
        if section.is_summary
            && numbers(None).any(|number| seen.contains(&number))
            && !numbers(None).all(|number| whole.contains(&number))
        {
            findings.push(Finding::new(FindingCode::SummaryCut, title));
        }
        for (group, of) in section.groups.iter().enumerate() {
            let is_empty = !numbers(Some(group)).any(|number| seen.contains(&number));
            if of.is_job && !of.lines.is_empty() && is_empty {
                let head: Vec<&str> = of.head.iter().map(|head| bare(head)).collect();
                let job = if head.is_empty() {
                    title.to_owned()
                } else {
                    head.join(" / ")
                };
                findings.push(Finding::new(FindingCode::JobEmpty, job));
            }
        }
    }
    findings
}

impl Group {
    /// A head that can be left out has a number, so a group without a picked line can stay.
    fn has_own_number(&self) -> bool {
        !self.is_kept && !self.head.is_empty()
    }
}

impl Line {
    fn numbered(&self) -> String {
        let label = match &self.parts {
            Parts::Whole => return self.text.clone(),
            Parts::Sentences(_) => "",
            Parts::Items { label, .. } => label,
        };
        let mut text = label.to_owned();
        for (at, part) in self.parts.all().iter().enumerate() {
            text.push_str(&format!(" ({}) {part}", at + 1));
        }
        text
    }

    fn written(&self, parts: &[usize], posting: &str) -> String {
        let all = self.parts.all();
        let kept: Vec<&str> = if parts.is_empty() {
            all.iter().map(String::as_str).collect()
        } else {
            let parts = parts
                .iter()
                .filter_map(|part| all.get(part.checked_sub(1)?));
            parts.map(String::as_str).collect()
        };
        let text = match &self.parts {
            Parts::Whole => self.text.clone(),
            Parts::Sentences(_) if parts.is_empty() => self.text.clone(),
            Parts::Sentences(_) => joined(&kept),
            Parts::Items {
                label, separator, ..
            } => {
                let spelled = kept
                    .iter()
                    .map(|skill| alias::spelled_as(skill, posting).unwrap_or(skill));
                let spelled: Vec<&str> = spelled.collect();
                if spelled == all {
                    self.text.clone()
                } else {
                    format!("{label} {}", spelled.join(separator))
                        .trim()
                        .to_owned()
                }
            }
        };
        if self.is_bullet {
            format!("- {text}")
        } else {
            text
        }
    }
}

/// Sentences on 1 line. Only a Latin or Hindi full stop has a space after it.
fn joined(sentences: &[&str]) -> String {
    let mut text = String::new();
    for sentence in sentences {
        if text.ends_with(['.', '!', '?', '।']) {
            text.push(' ');
        }
        text.push_str(sentence);
    }
    text
}
