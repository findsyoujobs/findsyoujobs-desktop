use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use hayro_font::hayro_cmap::{self, BfString};
use hayro_font::{CMapResolverFn, Font, FontCache, FontGlyph, FontQuery, FontResolverFn};
use hayro_syntax::content::TypedIter;
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::dict::keys;
use hayro_syntax::object::{Array, Dict, Name, Object, Stream, String as PdfString};
use hayro_syntax::page::{Page as PdfPage, Resources};
use kurbo::{Affine, Point};

use crate::ImportError;
use crate::limits::{Deadline, MAX_TEXT_BYTES, at_most};
use crate::markdown::BULLETS;

const MAX_FORM_DEPTH: usize = 16;
const MAX_STATE_DEPTH: usize = 512;
const BOLD_WEIGHT: u32 = 600;
const BOLD_NAMES: [&str; 11] = [
    "bold", "black", "heavy", "demi", "-w6", "-w7", "cmbx", "cmssbx", "sfbx", "sfsx", "sfrb",
];
const ICON_FONTS: [&str; 5] = [
    "awesome",
    "marvosym",
    "academicon",
    "ionicon",
    "materialicon",
];

/// A piece of text a page draws in 1 step, almost always 1 character. `y` is the baseline and grows
/// downwards.
#[derive(Clone, Debug)]
pub(crate) struct Glyph {
    pub text: String,
    pub x0: f64,
    pub x1: f64,
    pub y: f64,
    pub size: f64,
    pub bold: bool,
}

/// The box of a drawn shape. Chrome draws a list's bullets as shapes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dot {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

#[derive(Default)]
pub(crate) struct PageText {
    pub height: f64,
    pub glyphs: Vec<Glyph>,
    pub dots: Vec<Dot>,
    pub image: bool,
}

pub(crate) struct Reader<'a> {
    fonts: FontCache<'a>,
    font_resolver: FontResolverFn,
    cmap_resolver: CMapResolverFn,
    spent: Cell<usize>,
}

impl<'a> Reader<'a> {
    pub fn new() -> Self {
        Self {
            fonts: FontCache::new(),
            font_resolver: Arc::new(|query| {
                Some(match query {
                    FontQuery::Standard(font) => font.get_font_data(),
                    FontQuery::Fallback(query) => query.pick_standard_font().get_font_data(),
                })
            }),
            cmap_resolver: Arc::new(hayro_cmap::load_embedded),
            spent: Cell::new(0),
        }
    }

    pub fn read(&self, page: &PdfPage<'a>, deadline: &Deadline) -> Result<PageText, ImportError> {
        let mut walk = Walk {
            reader: self,
            deadline,
            state: State::new(Affine::new(page.initial_transform(true).as_coeffs())),
            saved: Vec::new(),
            path: None,
            spans: Vec::new(),
            out: PageText {
                height: f64::from(page.render_dimensions().1),
                ..PageText::default()
            },
        };
        let raw = page.raw();
        let streams: Vec<Stream<'a>> = match raw.get::<Stream<'a>>(keys::CONTENTS) {
            Some(stream) => vec![stream],
            None => raw
                .get::<Array<'a>>(keys::CONTENTS)
                .map(|array| array.filter_iter().collect())
                .unwrap_or_default(),
        };
        let mut content = Vec::new();
        for stream in streams {
            content.extend(decoded(&stream)?);
        }
        walk.run(&content, page.resources(), 0)?;
        Ok(walk.out)
    }

    /// Counts what the file's text costs. A few bytes of a PDF can draw the same long text a
    /// million times.
    fn spend(&self, bytes: usize) -> Result<(), ImportError> {
        self.spent.set(self.spent.get() + bytes);
        at_most(MAX_TEXT_BYTES, self.spent.get(), ImportError::DocTooLarge)
    }
}

/// The stream's operators, with a space at the end, because hayro-syntax drops an operator that
/// ends with the data.
fn decoded(stream: &Stream<'_>) -> Result<Vec<u8>, ImportError> {
    let mut content = stream
        .decoded_data()
        .map_err(|_| ImportError::DocUnreadable)?
        .into_owned();
    content.push(b' ');
    Ok(content)
}

#[derive(Clone)]
struct Face<'a> {
    font: Option<Font<'a>>,
    bold: bool,
    icon: bool,
}

#[derive(Clone)]
struct State<'a> {
    ctm: Affine,
    text: Affine,
    line: Affine,
    face: Option<Face<'a>>,
    size: f64,
    char_space: f64,
    word_space: f64,
    scale: f64,
    leading: f64,
    rise: f64,
}

impl State<'_> {
    fn new(ctm: Affine) -> Self {
        Self {
            ctm,
            text: Affine::IDENTITY,
            line: Affine::IDENTITY,
            face: None,
            size: 1.0,
            char_space: 0.0,
            word_space: 0.0,
            scale: 1.0,
            leading: 0.0,
            rise: 0.0,
        }
    }

    fn next_line(&mut self, x: f64, y: f64) {
        self.line *= Affine::translate((x, y));
        self.text = self.line;
    }
}

struct Walk<'r, 'a> {
    reader: &'r Reader<'a>,
    deadline: &'r Deadline,
    state: State<'a>,
    saved: Vec<State<'a>>,
    path: Option<Dot>,
    spans: Vec<Option<(String, usize)>>,
    out: PageText,
}

impl<'a> Walk<'_, 'a> {
    fn run(
        &mut self,
        content: &[u8],
        resources: &Resources<'a>,
        depth: usize,
    ) -> Result<(), ImportError> {
        let mut faces: HashMap<Vec<u8>, Face<'a>> = HashMap::new();
        let mut operators = TypedIter::new(content);
        while let Some(operator) = operators.next() {
            self.deadline.check()?;
            match operator {
                TypedInstruction::SaveState(_) => {
                    self.saved.push(self.state.clone());
                    at_most(MAX_STATE_DEPTH, self.saved.len(), ImportError::DocUnsafe)?;
                }
                TypedInstruction::RestoreState(_) => {
                    if let Some(state) = self.saved.pop() {
                        self.state = state;
                    }
                }
                TypedInstruction::Transform(m) => {
                    self.state.ctm *=
                        Affine::new([m.0, m.1, m.2, m.3, m.4, m.5].map(|n| n.as_f64()));
                }
                TypedInstruction::BeginText(_) => {
                    self.state.text = Affine::IDENTITY;
                    self.state.line = Affine::IDENTITY;
                }
                TypedInstruction::TextFont(font) => {
                    let name = font.0;
                    if !faces.contains_key(name.as_ref()) {
                        faces.insert(name.to_vec(), self.face(resources.get_font(name)));
                    }
                    self.state.face = faces.get(name.as_ref()).cloned();
                    self.state.size = font.1.as_f64();
                }
                TypedInstruction::CharacterSpacing(n) => self.state.char_space = n.0.as_f64(),
                TypedInstruction::WordSpacing(n) => self.state.word_space = n.0.as_f64(),
                TypedInstruction::HorizontalScaling(n) => self.state.scale = n.0.as_f64() / 100.0,
                TypedInstruction::TextLeading(n) => self.state.leading = n.0.as_f64(),
                TypedInstruction::TextRise(n) => self.state.rise = n.0.as_f64(),
                TypedInstruction::NextLine(n) => self.state.next_line(n.0.as_f64(), n.1.as_f64()),
                TypedInstruction::NextLineAndSetLeading(n) => {
                    self.state.leading = -n.1.as_f64();
                    self.state.next_line(n.0.as_f64(), n.1.as_f64());
                }
                TypedInstruction::NextLineUsingLeading(_) => {
                    self.state.next_line(0.0, -self.state.leading)
                }
                TypedInstruction::SetTextMatrix(m) => {
                    self.state.line =
                        Affine::new([m.0, m.1, m.2, m.3, m.4, m.5].map(|n| n.as_f64()));
                    self.state.text = self.state.line;
                }
                TypedInstruction::ShowText(text) => self.show(text.0)?,
                TypedInstruction::NextLineAndShowText(text) => {
                    self.state.next_line(0.0, -self.state.leading);
                    self.show(text.0)?;
                }
                TypedInstruction::ShowTextWithParameters(text) => {
                    self.state.word_space = text.0.as_f64();
                    self.state.char_space = text.1.as_f64();
                    self.state.next_line(0.0, -self.state.leading);
                    self.show(text.2)?;
                }
                TypedInstruction::ShowTexts(items) => {
                    for item in items.0.iter::<Object<'_>>() {
                        match item {
                            Object::Number(n) => self
                                .advance(-n.as_f64() / 1000.0 * self.state.size * self.state.scale),
                            Object::String(text) => self.show(&text)?,
                            _ => {}
                        }
                    }
                }
                TypedInstruction::BeginMarkedContent(_) => self.spans.push(None),
                TypedInstruction::BeginMarkedContentWithProperties(mark) => {
                    let properties = match mark.1 {
                        Object::Dict(dict) => Some(dict.clone()),
                        Object::Name(name) => resources.properties.get::<Dict<'a>>(name.as_ref()),
                        _ => None,
                    };
                    let text =
                        properties.and_then(|dict| dict.get::<PdfString<'_>>(keys::ACTUAL_TEXT));
                    self.reader
                        .spend(text.as_ref().map_or(0, |text| text.as_bytes().len()))?;
                    let start = self.out.glyphs.len();
                    self.spans
                        .push(text.map(|text| (text_string(text.as_bytes()), start)));
                }
                TypedInstruction::EndMarkedContent(_) => {
                    if let Some(Some((text, start))) = self.spans.pop() {
                        self.replace(text, start);
                    }
                }
                TypedInstruction::MoveTo(p) => self.outline(p.0.as_f64(), p.1.as_f64()),
                TypedInstruction::LineTo(p) => self.outline(p.0.as_f64(), p.1.as_f64()),
                TypedInstruction::CubicTo(p) => {
                    self.outline(p.0.as_f64(), p.1.as_f64());
                    self.outline(p.2.as_f64(), p.3.as_f64());
                    self.outline(p.4.as_f64(), p.5.as_f64());
                }
                TypedInstruction::RectPath(r) => {
                    let (x, y) = (r.0.as_f64(), r.1.as_f64());
                    self.outline(x, y);
                    self.outline(x + r.2.as_f64(), y + r.3.as_f64());
                }
                TypedInstruction::EndPath(_) => self.path = None,
                TypedInstruction::FillPathNonZero(_)
                | TypedInstruction::FillPathNonZeroCompatibility(_)
                | TypedInstruction::FillPathEvenOdd(_)
                | TypedInstruction::StrokePath(_)
                | TypedInstruction::CloseAndStrokePath(_)
                | TypedInstruction::FillAndStrokeNonZero(_)
                | TypedInstruction::FillAndStrokeEvenOdd(_)
                | TypedInstruction::CloseFillAndStrokeNonZero(_)
                | TypedInstruction::CloseFillAndStrokeEvenOdd(_) => {
                    self.reader.spend(1)?;
                    self.out.dots.extend(self.path.take());
                }
                TypedInstruction::InlineImage(_) => self.out.image = true,
                TypedInstruction::XObject(object) => {
                    if let Some(form) = resources.get_x_object(object.0) {
                        self.form(&form, resources, depth)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn form(
        &mut self,
        form: &Stream<'a>,
        resources: &Resources<'a>,
        depth: usize,
    ) -> Result<(), ImportError> {
        let dict = form.dict();
        if dict.get::<Name<'_>>(keys::SUBTYPE).as_deref() != Some(keys::FORM) {
            self.out.image = true;
            return Ok(());
        }
        if depth == MAX_FORM_DEPTH {
            return Err(ImportError::DocUnsafe);
        }
        let own = dict.get::<Dict<'a>>(keys::RESOURCES).map(Resources::new);
        let outer = self.state.clone();
        let saved = std::mem::take(&mut self.saved);
        if let Some(matrix) = dict.get::<[f64; 6]>(keys::MATRIX) {
            self.state.ctm *= Affine::new(matrix);
        }
        self.run(
            &decoded(form)?,
            own.as_ref().unwrap_or(resources),
            depth + 1,
        )?;
        self.saved = saved;
        self.state = outer;
        Ok(())
    }

    fn face(&self, dict: Option<Dict<'a>>) -> Face<'a> {
        let Some(dict) = dict else {
            return Face {
                font: None,
                bold: false,
                icon: false,
            };
        };
        let base = |dict: &Dict<'a>| {
            let name = dict
                .get::<Name<'_>>(keys::BASE_FONT)
                .or_else(|| dict.get(keys::NAME));
            name.map(|name| name.as_str().to_lowercase())
                .unwrap_or_default()
        };
        let descendant = dict
            .get::<Array<'a>>(keys::DESCENDANT_FONTS)
            .and_then(|fonts| fonts.filter_iter::<Dict<'a>>().next());
        let descriptor = descendant
            .as_ref()
            .unwrap_or(&dict)
            .get::<Dict<'a>>(keys::FONT_DESC);
        let weight = descriptor.and_then(|descriptor| descriptor.get::<u32>(keys::FONT_WEIGHT));
        let name = base(&dict);
        Face {
            bold: weight.is_some_and(|weight| weight >= BOLD_WEIGHT)
                || BOLD_NAMES.iter().any(|bold| name.contains(bold)),
            icon: ICON_FONTS.iter().any(|icon| name.contains(icon)),
            font: self.reader.fonts.font(
                &dict,
                &self.reader.font_resolver,
                &self.reader.cmap_resolver,
            ),
        }
    }

    fn advance(&mut self, x: f64) {
        self.state.text *= Affine::translate((x, 0.0));
    }

    fn show(&mut self, text: &PdfString<'_>) -> Result<(), ImportError> {
        let Some(face) = self.state.face.clone() else {
            return Ok(());
        };
        let mut rest = text.as_bytes();
        while let [_, ..] = rest {
            let (text, width, step) = match &face.font {
                Some(font) => {
                    let code = font.read_code(rest, 0);
                    let unicode = match font.glyph(font.map_code(code), code) {
                        FontGlyph::Outline(glyph) => glyph.as_unicode(),
                        FontGlyph::Type3(glyph) => glyph.as_unicode(),
                    };
                    let text = match unicode {
                        Some(BfString::Char(c)) => c.to_string(),
                        Some(BfString::String(s)) => s,
                        None => char::REPLACEMENT_CHARACTER.to_string(),
                    };
                    let word = if code.len == 1 && code.value == 32 {
                        self.state.word_space
                    } else {
                        0.0
                    };
                    (
                        text,
                        font.code_advance(code).x / 1000.0,
                        (usize::from(code.len.max(1)), word),
                    )
                }
                None => (char::REPLACEMENT_CHARACTER.to_string(), 0.5, (1, 0.0)),
            };
            self.reader.spend(text.len().max(1))?;
            let width = width * self.state.size * self.state.scale;
            if !face.icon || text.contains(|c| BULLETS.contains(c)) {
                self.draw(text, width, face.bold);
            }
            self.advance(width + (self.state.char_space + step.1) * self.state.scale);
            rest = rest.get(step.0..).unwrap_or_default();
        }
        Ok(())
    }

    fn draw(&mut self, text: String, width: f64, bold: bool) {
        let matrix = self.state.ctm * self.state.text;
        let start = matrix * Point::new(0.0, self.state.rise);
        let end = matrix * Point::new(width, self.state.rise);
        let [_, _, c, d, _, _] = matrix.as_coeffs();
        self.out.glyphs.push(Glyph {
            text,
            x0: start.x.min(end.x),
            x1: start.x.max(end.x),
            y: start.y,
            size: self.state.size.abs() * c.hypot(d),
            bold,
        });
    }

    fn replace(&mut self, text: String, start: usize) {
        let mut drawn = self.out.glyphs.drain(start.min(self.out.glyphs.len())..);
        let Some(mut whole) = drawn.next() else {
            return;
        };
        for glyph in drawn {
            whole.x0 = whole.x0.min(glyph.x0);
            whole.x1 = whole.x1.max(glyph.x1);
        }
        whole.text = text;
        self.out.glyphs.push(whole);
    }

    fn outline(&mut self, x: f64, y: f64) {
        let Point { x, y } = self.state.ctm * Point::new(x, y);
        let path = self.path.get_or_insert(Dot {
            x0: x,
            x1: x,
            y0: y,
            y1: y,
        });
        path.x0 = path.x0.min(x);
        path.x1 = path.x1.max(x);
        path.y0 = path.y0.min(y);
        path.y1 = path.y1.max(y);
    }
}

fn text_string(bytes: &[u8]) -> String {
    match bytes {
        [0xfe, 0xff, utf16 @ ..] => {
            let units: Vec<u16> = utf16
                .as_chunks()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair))
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xef, 0xbb, 0xbf, utf8 @ ..] => String::from_utf8_lossy(utf8).into_owned(),
        _ => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}
