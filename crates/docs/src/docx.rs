use quick_xml::events::BytesStart;

use crate::ImportError;
use crate::archive::{Archive, Visitor, attribute, walk};
use crate::document::{
    BREAK, Builder, Definition, ITEM_BYTES, Item, Look, Style, Styles, TAB, add_once, blocks,
};
use crate::limits::Deadline;
use crate::markdown::{Block, readable};

/// Text the reader never sees: deleted text, and the copy Word keeps for older programs.
const SKIPPED: [&str; 3] = ["Fallback", "moveFrom", "del"];
const DEFAULT_SIZE: f64 = 10.0;

pub(crate) fn read(mut archive: Archive, deadline: &Deadline) -> Result<Vec<Block>, ImportError> {
    let mut parts = Parts::default();
    walk(
        &archive.xml("[Content_Types].xml")?,
        &[],
        deadline,
        &mut parts,
    )?;
    let mut styles = StyleSheet::default();
    for name in parts.named("styles+xml") {
        walk(&archive.xml(&name)?, &[], deadline, &mut styles)?;
    }
    let mut items: Vec<Item> = Vec::new();
    let mut body = Body::new(&styles);
    for kind in ["header+xml", "main+xml", "footer+xml"] {
        let mut seen: Vec<Vec<Item>> = Vec::new();
        for name in parts.named(kind) {
            walk(&archive.xml(&name)?, &SKIPPED, deadline, &mut body)?;
            add_once(&mut seen, body.builder.take());
        }
        items.extend(seen.into_iter().flatten());
    }
    Ok(blocks(items))
}

/// The parts of the file with their content types. Word does not promise the names of the parts.
#[derive(Default)]
struct Parts(Vec<(String, String)>);

impl Parts {
    fn named(&self, kind: &str) -> Vec<String> {
        let parts = self
            .0
            .iter()
            .filter(|(content, name)| content.ends_with(kind) && !name.contains("/glossary/"));
        parts
            .map(|(_, name)| name.trim_start_matches('/').to_owned())
            .collect()
    }
}

impl Visitor for Parts {
    fn size(&self) -> usize {
        self.0.len() * ITEM_BYTES
    }

    fn open(&mut self, name: &str, element: &BytesStart<'_>) {
        if name == "Override"
            && let (Some(content), Some(part)) = (
                attribute(element, "ContentType"),
                attribute(element, "PartName"),
            )
        {
            self.0.push((content, part));
        }
    }
}

fn set(look: &mut Look, name: &str, element: &BytesStart<'_>) {
    let value = attribute(element, "val");
    let on = Some(!matches!(value.as_deref(), Some("0" | "false" | "off")));
    match name {
        "b" => look.bold = on,
        "i" => look.italic = on,
        "sz" => {
            look.size = value
                .and_then(|half| half.parse::<f64>().ok())
                .map(|half| half / 2.0)
        }
        _ => {}
    }
}

fn is_list(element: &BytesStart<'_>) -> bool {
    attribute(element, "val").is_some_and(|id| id != "0")
}

#[derive(Default)]
struct StyleSheet {
    default: Look,
    normal: String,
    styles: Styles,
    open: Option<(String, Definition)>,
}

impl Visitor for StyleSheet {
    fn size(&self) -> usize {
        self.styles.size()
    }

    fn open(&mut self, name: &str, element: &BytesStart<'_>) {
        match (name, &mut self.open) {
            ("style", _) => {
                self.open = attribute(element, "styleId").map(|id| (id, Definition::default()));
                if attribute(element, "default").as_deref() == Some("1")
                    && attribute(element, "type").as_deref() == Some("paragraph")
                {
                    self.normal = attribute(element, "styleId").unwrap_or_default();
                }
            }
            ("name", Some((_, style))) => {
                style.name = attribute(element, "val").unwrap_or_default()
            }
            ("basedOn", Some((_, style))) => style.parent = attribute(element, "val"),
            ("numId", Some((_, style))) => style.list = Some(is_list(element)),
            (_, Some((_, style))) => set(&mut style.look, name, element),
            _ => set(&mut self.default, name, element),
        }
    }

    fn close(&mut self, name: &str) {
        if name == "style"
            && let Some((id, style)) = self.open.take()
        {
            self.styles.add(id, style);
        }
    }
}

#[derive(Default)]
struct Place {
    style: Look,
    run: Look,
}

struct Body<'s> {
    sheet: &'s StyleSheet,
    builder: Builder,
    places: Vec<Place>,
    in_text: bool,
}

impl<'s> Body<'s> {
    fn new(sheet: &'s StyleSheet) -> Self {
        Self {
            sheet,
            builder: Builder::default(),
            places: Vec::new(),
            in_text: false,
        }
    }

    fn push(&mut self, text: &str) {
        if let Some(place) = self.places.last() {
            let look = place.run.over(place.style).over(self.sheet.default);
            self.builder.push(text, look, DEFAULT_SIZE);
        }
    }

    fn open_in_paragraph(&mut self, name: &str, element: &BytesStart<'_>) {
        let (Some(place), Some(paragraph)) = (self.places.last_mut(), self.builder.paragraph())
        else {
            return;
        };
        match name {
            "r" => place.run = Look::default(),
            "pStyle" => {
                let id = attribute(element, "val").unwrap_or_default();
                (paragraph.style, paragraph.list, place.style) = self.sheet.styles.resolve(&id);
            }
            "numId" => paragraph.list = is_list(element),
            "outlineLvl" if paragraph.style == Style::Text => {
                let level = attribute(element, "val").and_then(|level| level.parse::<usize>().ok());
                paragraph.style = level
                    .filter(|level| *level < 9)
                    .map_or(Style::Text, |level| Style::Heading(level + 1));
            }
            "fldSimple" => {
                paragraph.page_number |=
                    attribute(element, "instr").is_some_and(|code| code.contains("PAGE"))
            }
            "rStyle" => {
                let (_, _, look) = self
                    .sheet
                    .styles
                    .resolve(&attribute(element, "val").unwrap_or_default());
                place.run = place.run.over(look);
            }
            _ => set(&mut place.run, name, element),
        }
    }
}

impl Visitor for Body<'_> {
    fn size(&self) -> usize {
        self.builder.size()
    }

    fn open(&mut self, name: &str, element: &BytesStart<'_>) {
        match name {
            "p" => {
                self.builder.start_paragraph();
                let (_, _, style) = self.sheet.styles.resolve(&self.sheet.normal);
                self.places.push(Place {
                    style,
                    ..Place::default()
                });
            }
            "tr" => self.builder.start_row(),
            "tc" => self.builder.start_cell(),
            "t" => self.in_text = true,
            "tab" | "ptab" => self.push(&TAB.to_string()),
            "br" | "cr" => self.push(&BREAK.to_string()),
            "noBreakHyphen" => self.push("-"),
            "sym" => {
                let code =
                    attribute(element, "char").and_then(|code| u32::from_str_radix(&code, 16).ok());
                self.push(&readable(
                    &code
                        .and_then(char::from_u32)
                        .map(String::from)
                        .unwrap_or_default(),
                ));
            }
            _ => self.open_in_paragraph(name, element),
        }
    }

    fn close(&mut self, name: &str) {
        match name {
            "p" => {
                self.builder.end_paragraph();
                self.places.pop();
            }
            "t" => self.in_text = false,
            "tc" => self.builder.end_cell(),
            "tr" => self.builder.end_row(),
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        if self.in_text {
            self.push(&readable(text));
        } else if let Some(paragraph) = self.builder.paragraph() {
            paragraph.page_number |= text.contains("PAGE");
        }
    }
}
