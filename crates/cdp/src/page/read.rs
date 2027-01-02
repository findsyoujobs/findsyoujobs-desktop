use std::collections::HashMap;
use std::sync::PoisonError;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::state::Document;
use super::{Node, Page, PageError, VERBS, parsed};
use crate::commands::accessibility::{AxNode, AxValue, GetFullAxTree};
use crate::commands::dom::{BackendNodeId, GetFrameOwner};
use crate::commands::page::{Base64File, CaptureScreenshot, PrintToPdf, SetDocumentContent};
use crate::commands::runtime::FrameId;
use crate::error::CdpError;

const MM_PER_INCH: f64 = 25.4;
/// Chrome draws no taller picture on every graphics card.
const MOST_HEIGHT: f64 = 16_000.0;
/// From here on a picture of the whole page has another shape than one of its view, however small the picture.
const MUCH_TALLER: f64 = 1.1;

#[derive(Deserialize)]
struct Size {
    width: f64,
    height: f64,
    view: f64,
}

/// 1 thing a screen reader reads.
#[derive(Clone, Debug, PartialEq)]
pub struct AxEntry {
    /// How many entries it is inside of.
    pub depth: usize,
    /// The node to act on, when the entry has one.
    pub node: Option<Node>,
    pub role: String,
    pub name: String,
    pub value: String,
    pub description: String,
    /// States such as `required`, `checked` and `invalid`.
    pub states: Map<String, Value>,
}

/// A size of paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    A4,
    Letter,
}

/// How a page prints.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PdfOptions {
    pub paper: Paper,
    /// The empty edge at the top and at the bottom.
    pub margin_block_mm: f64,
    /// The empty edge at the left and at the right.
    pub margin_inline_mm: f64,
}

struct AxFrame<'a> {
    document: &'a Document,
    first: Option<String>,
    nodes: HashMap<String, AxNode>,
    iframes: HashMap<BackendNodeId, FrameId>,
}

impl Page {
    /// The text a reader sees in `node`.
    pub async fn text_of(&self, node: &Node) -> Result<String, PageError> {
        self.on(node, "text", vec![]).await
    }

    /// What the field `node` holds, or `None` when it is no field.
    pub async fn value_of(&self, node: &Node) -> Result<Option<String>, PageError> {
        self.on(node, "value", vec![]).await
    }

    /// The whole page as a screen reader reads it, in reading order. What an iframe holds comes right
    /// below the iframe.
    pub async fn ax_tree(&self) -> Result<Vec<AxEntry>, PageError> {
        let documents = self.documents()?;
        let mut frames = HashMap::new();
        for document in &documents {
            match self.ax_frame(document, &documents).await {
                Ok(frame) => {
                    frames.insert(&document.frame, frame);
                }
                Err(PageError::NodeGone { .. }) if !self.is_own(document) => {}
                Err(error) => return Err(error),
            }
        }
        let first_of = |frame: &FrameId| {
            let frame = frames.get(frame)?;
            Some((frame, frame.first.clone()?))
        };
        let mut entries = Vec::new();
        let mut next: Vec<_> = first_of(&self.0.target.main_frame())
            .map(|(frame, id)| (frame, id, 0))
            .into_iter()
            .collect();
        while let Some((frame, id, depth)) = next.pop() {
            let Some(node) = frame.nodes.get(&id) else {
                continue;
            };
            let below = depth + usize::from(!node.ignored);
            let inside = node.backend_node_id.and_then(|id| frame.iframes.get(&id));
            if let Some((inside, id)) = inside.and_then(first_of) {
                next.push((inside, id, below));
            }
            let children = node.child_ids.iter().rev();
            next.extend(children.map(|child| (frame, child.clone(), below)));
            if !node.ignored {
                entries.push(entry(frame.document, node, depth));
            }
        }
        Ok(entries)
    }

    async fn ax_frame<'a>(
        &self,
        document: &'a Document,
        documents: &[Document],
    ) -> Result<AxFrame<'a>, PageError> {
        let lost = |error| self.gone(document, error);
        let session = Some(&document.session);
        let tree = GetFullAxTree {
            frame_id: document.frame.clone(),
        };
        let nodes = self.0.client.call(session, &tree).await.map_err(lost)?;
        let mut iframes = HashMap::new();
        let inside = |below: &&Document| below.parent.as_ref() == Some(&document.frame);
        for below in documents.iter().filter(inside) {
            let owner = GetFrameOwner {
                frame_id: below.frame.clone(),
            };
            match self.0.client.call(session, &owner).await {
                Ok(owner) => {
                    iframes.insert(owner.backend_node_id, below.frame.clone());
                }
                Err(CdpError::Refused { .. }) => {}
                Err(error) => return Err(lost(error)),
            }
        }
        let nodes = nodes.nodes;
        Ok(AxFrame {
            document,
            first: nodes.first().map(|node| node.node_id.clone()),
            nodes: nodes
                .into_iter()
                .map(|node| (node.node_id.clone(), node))
                .collect(),
            iframes,
        })
    }

    /// A PNG of what the page shows.
    pub async fn screenshot(&self) -> Result<Vec<u8>, PageError> {
        decoded(self.call(&CaptureScreenshot::default()).await?)
    }

    /// A PNG of the whole page, from its top, for `MOST_HEIGHT` at most.
    pub async fn whole_screenshot(&self) -> Result<Vec<u8>, PageError> {
        let size = "({width: document.documentElement.clientWidth, height: document.documentElement.scrollHeight, view: innerHeight})";
        let size: Size = parsed(self.read(size).await?)?;
        let height = size.height.min(MOST_HEIGHT);
        if height > size.view * MUCH_TALLER {
            *self.0.whole.lock().unwrap_or_else(PoisonError::into_inner) =
                Some(size.width / height);
        }
        let whole = CaptureScreenshot::beyond_view(size.width, height);
        decoded(self.call(&whole).await?)
    }

    /// Shows `html` in place of the page's document and prints it to a PDF, once its fonts and its
    /// images are there.
    pub async fn print_pdf(&self, html: &str, options: &PdfOptions) -> Result<Vec<u8>, PageError> {
        self.call(&SetDocumentContent {
            frame_id: self.0.target.main_frame(),
            html: html.into(),
        })
        .await?;
        let broken = self.read(&format!("{VERBS}.printable()")).await?;
        let broken: Vec<String> = parsed(broken)?;
        if let Some(url) = broken.into_iter().next() {
            return Err(PageError::LoadFailed {
                url,
                reason: "this image of the page to print did not load".into(),
            });
        }
        let (width_mm, height_mm) = match options.paper {
            Paper::A4 => (210.0, 297.0),
            Paper::Letter => (215.9, 279.4),
        };
        let margin_block = options.margin_block_mm / MM_PER_INCH;
        let margin_inline = options.margin_inline_mm / MM_PER_INCH;
        let print = PrintToPdf {
            paper_width: width_mm / MM_PER_INCH,
            paper_height: height_mm / MM_PER_INCH,
            margin_top: margin_block,
            margin_bottom: margin_block,
            margin_left: margin_inline,
            margin_right: margin_inline,
            print_background: true,
        };
        decoded(self.call(&print).await?)
    }
}

fn entry(document: &Document, node: &AxNode, depth: usize) -> AxEntry {
    let states = node.properties.iter();
    AxEntry {
        depth,
        node: node.backend_node_id.map(|id| Node {
            document: document.clone(),
            id,
        }),
        role: text(node.role.as_ref()),
        name: text(node.name.as_ref()),
        value: text(node.value.as_ref()),
        description: text(node.description.as_ref()),
        states: states
            .map(|state| (state.name.clone(), state.value.value.clone()))
            .collect(),
    }
}

fn text(value: Option<&AxValue>) -> String {
    match value.map(|value| &value.value) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

pub(super) fn decoded(file: Base64File) -> Result<Vec<u8>, PageError> {
    STANDARD.decode(file.data).map_err(|error| {
        PageError::Cdp(CdpError::BadReply {
            method: "a file in base64",
            cause: error.to_string(),
        })
    })
}
