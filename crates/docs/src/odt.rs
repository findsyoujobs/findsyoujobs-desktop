use quick_xml::events::BytesStart;

use crate::ImportError;
use crate::archive::{Archive, Visitor, attribute, walk};
use crate::document::{
    BREAK, Builder, Definition, Item, Look, Style, Styles, TAB, add_once, blocks,
};
use crate::limits::Deadline;
use crate::markdown::{Block, readable};
use crate::sniff::holds;

/// Text the reader never sees in the page's flow: deleted text, comments, and the alternative text
/// of a picture.
const SKIPPED: [&str; 6] = [
    "tracked-changes",
    "annotation",
    "note-citation",
    "svg:title",
    "svg:desc",
    "forms",
];
const MANIFEST: &str = "META-INF/manifest.xml";
const MAX_SPACES: usize = 100;
const DEFAULT_SIZE: f64 = 12.0;

pub(crate) fn read(mut archive: Archive, deadline: &Deadline) -> Result<Vec<Block>, ImportError> {
    if archive.has(MANIFEST) && holds(&archive.read(MANIFEST)?, b"encryption-data") {
        return Err(ImportError::DocPasswordProtected);
    }
    let mut body = Body::default();
    if archive.has("styles.xml") {
        walk(&archive.xml("styles.xml")?, &SKIPPED, deadline, &mut body)?;
    }
    walk(&archive.xml("content.xml")?, &SKIPPED, deadline, &mut body)?;
    let text = body.builder.take();
    Ok(blocks(
        body.headers
            .into_iter()
            .chain([text])
            .chain(body.footers)
            .flatten()
            .collect(),
    ))
}

#[derive(Default)]
struct Body {
    default: Look,
    styles: Styles,
    open: Option<(String, Definition)>,
    in_default: bool,
    builder: Builder,
    headers: Vec<Vec<Item>>,
    footers: Vec<Vec<Item>>,
    looks: Vec<Look>,
    lists: usize,
}

impl Body {
    fn push(&mut self, text: &str) {
        let look = self
            .looks
            .iter()
            .rev()
            .fold(Look::default(), |look, below| look.over(*below))
            .over(self.default);
        self.builder.push(text, look, DEFAULT_SIZE);
    }

    fn start_paragraph(&mut self, element: &BytesStart<'_>, level: Option<usize>) {
        self.builder.start_paragraph();
        let (style, _, look) = self.styles.resolve(&style_id("paragraph", element));
        self.looks.push(look);
        if let Some(paragraph) = self.builder.paragraph() {
            paragraph.style = level.map_or(style, Style::Heading);
            paragraph.list = self.lists > 0;
        }
    }
}

fn style_id(family: &str, element: &BytesStart<'_>) -> String {
    format!(
        "{family} {}",
        attribute(element, "style-name").unwrap_or_default()
    )
}

fn set(look: &mut Look, element: &BytesStart<'_>) {
    let bold = attribute(element, "font-weight")
        .map(|weight| weight == "bold" || weight.parse::<u32>().is_ok_and(|weight| weight >= 600));
    let italic = attribute(element, "font-style").map(|style| style != "normal");
    let size =
        attribute(element, "font-size").and_then(|size| size.strip_suffix("pt")?.parse().ok());
    *look = Look { bold, italic, size }.over(*look);
}

impl Visitor for Body {
    fn size(&self) -> usize {
        self.builder.size() + self.styles.size()
    }

    fn open(&mut self, name: &str, element: &BytesStart<'_>) {
        match name {
            "default-style" => {
                self.in_default = attribute(element, "family").as_deref() == Some("paragraph")
            }
            "style" => {
                let family = attribute(element, "family").unwrap_or_default();
                let named = |name: &str| attribute(element, name);
                let definition = Definition {
                    name: named("display-name")
                        .or_else(|| named("name"))
                        .unwrap_or_default(),
                    parent: named("parent-style-name").map(|parent| format!("{family} {parent}")),
                    ..Definition::default()
                };
                self.open = named("name").map(|name| (format!("{family} {name}"), definition));
            }
            "text-properties" => {
                if let Some((_, style)) = &mut self.open {
                    set(&mut style.look, element);
                } else if self.in_default {
                    set(&mut self.default, element);
                }
            }
            "h" => {
                let level =
                    attribute(element, "outline-level").and_then(|level| level.parse().ok());
                self.start_paragraph(element, Some(level.unwrap_or(1)));
            }
            "p" => self.start_paragraph(element, None),
            "span" => {
                let (_, _, look) = self.styles.resolve(&style_id("text", element));
                self.looks.push(look);
            }
            "s" => {
                let count = attribute(element, "c")
                    .and_then(|count| count.parse().ok())
                    .unwrap_or(1);
                self.push(&" ".repeat(MAX_SPACES.min(count)));
            }
            "tab" => self.push(&TAB.to_string()),
            "line-break" => self.push(&BREAK.to_string()),
            "page-number" | "page-count" => {
                if let Some(paragraph) = self.builder.paragraph() {
                    paragraph.page_number = true;
                }
            }
            "list" => self.lists += 1,
            "table-row" => self.builder.start_row(),
            "table-cell" => self.builder.start_cell(),
            _ => {}
        }
    }

    fn close(&mut self, name: &str) {
        match name {
            "default-style" => self.in_default = false,
            "style" => {
                if let Some((id, style)) = self.open.take() {
                    self.styles.add(id, style);
                }
            }
            "h" | "p" => {
                self.builder.end_paragraph();
                self.looks.pop();
            }
            "span" => {
                self.looks.pop();
            }
            "list" => self.lists = self.lists.saturating_sub(1),
            "table-cell" => self.builder.end_cell(),
            "table-row" => self.builder.end_row(),
            "header" | "header-left" | "header-first" => {
                add_once(&mut self.headers, self.builder.take())
            }
            "footer" | "footer-left" | "footer-first" => {
                add_once(&mut self.footers, self.builder.take())
            }
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        self.push(&readable(text));
    }
}
