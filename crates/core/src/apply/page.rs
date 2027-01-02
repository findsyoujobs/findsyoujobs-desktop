//! Casey's hands on a site (`coding-agent/specs/13-chat-agent.md` R13.8 to R13.10): the `browser.*`
//! actions on the page that a turn has open.

use std::fmt;
use std::sync::{Arc, OnceLock};

use findsyoujobs_docs::about;
use findsyoujobs_store::{documents, resume};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard};

use super::folder_of;
use super::form::{Button, Control, Picked, Sheet, Spot};
use super::unsent::{self, may_send};
use super::words::Said;
use crate::app::{NoInput, NoOutput};
use crate::applicant::Facts;
use crate::browser::{BrowserError, Node, PageError};
use crate::clock::Deadline;
use crate::dispatch::{Caller, Ctx, Turn};
use crate::documents as writing;
use crate::error::{CoreError, ErrorCode};
use crate::link::ExternalLink;
use crate::places::index;

/// Names the user's own resume where an upload takes a document's id.
const RESUME: &str = "resume";
const LOOK_LETTERS: usize = 4;

/// The page that a turn has open. It closes with the turn.
#[derive(Clone, Default)]
pub struct OpenPage(Arc<Mutex<Option<Open>>>);

impl fmt::Debug for OpenPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("OpenPage")
    }
}

struct Open {
    sheet: Sheet,
    /// What the ids of the newest look at the page start with.
    look: String,
    parts: Vec<Part>,
}

/// What Casey can act on.
enum Part {
    Field(Box<Spot>),
    Button(Node, Button),
}

/// The input of `browser.navigate`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Navigate {
    pub url: String,
}

/// An element of the page, by its id in the newest look.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ElementInput {
    pub id: String,
}

/// The input of `browser.type`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TypeText {
    pub id: String,
    pub text: String,
}

/// The input of `browser.choose`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Choose {
    pub id: String,
    /// The words of the option, or `on` or `off` for a box to tick.
    pub option: String,
}

/// The input of `browser.upload`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Upload {
    pub id: String,
    /// `resume` for the user's own resume, or the id of a resume written for an application.
    pub document_id: String,
}

/// Where the page stands after an act.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct PageNow {
    pub url: String,
    pub title: String,
    /// Whether the page shows something else than before.
    pub has_changed: bool,
}

/// What a person can act on in the page.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct PageElements {
    pub url: String,
    pub title: String,
    pub elements: Vec<Element>,
}

/// The words of the page.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct PageText {
    pub url: String,
    pub title: String,
    pub text: String,
}

/// Which action an element takes.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ElementKind {
    /// `browser.click`
    Button,
    /// `browser.click`
    Link,
    /// `browser.type`
    Text,
    /// `browser.choose`
    Choice,
    /// `browser.upload`
    File,
}

/// 1 element of the page.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Element {
    pub id: String,
    pub kind: ElementKind,
    pub label: String,
    /// What it holds.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub value: String,
    /// What it offers. A list that opens on demand says it only when a choice fails.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_required: bool,
    /// Whether the page takes no act on it now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_off: bool,
    /// What the page says is wrong with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn turn_of(ctx: &Ctx) -> Result<&Turn, CoreError> {
    match &ctx.caller {
        Caller::Agent(turn) => Ok(turn),
        Caller::User | Caller::Schedule => Err(no_page("only a turn of Casey's has a page")),
    }
}

fn no_page(detail: &str) -> CoreError {
    CoreError::new(ErrorCode::NoPage, detail)
}

fn expired(detail: impl Into<String>) -> CoreError {
    CoreError::new(ErrorCode::ElementExpired, detail)
}

/// A node that the page took away is as gone as one of an older look.
fn told(error: BrowserError) -> CoreError {
    match error {
        BrowserError::Page(PageError::NodeGone { cause }) => expired(cause),
        error => error.into(),
    }
}

fn refused(error: PageError) -> CoreError {
    BrowserError::Page(error).into()
}

async fn held(ctx: &Ctx) -> Result<MappedMutexGuard<'_, Open>, CoreError> {
    let page = turn_of(ctx)?.page.0.lock().await;
    MutexGuard::try_map(page, Option::as_mut)
        .map_err(|_| no_page("the turn has no page open. `browser.navigate` opens 1"))
}

impl Part {
    fn element(&self, id: String) -> Element {
        match self {
            Self::Button(_, button) => Element {
                id,
                kind: match button.link {
                    true => ElementKind::Link,
                    false => ElementKind::Button,
                },
                label: button.text.clone(),
                value: String::new(),
                options: Vec::new(),
                is_required: false,
                is_off: button.off,
                error: None,
            },
            Self::Field(spot) => {
                let field = &spot.field;
                let on = field.choices.iter().filter(|choice| choice.on);
                let on: Vec<_> = on.map(|choice| choice.label.as_str()).collect();
                let names = [&field.within, &field.label].map(String::as_str);
                Element {
                    id,
                    kind: match field.control {
                        Control::Text | Control::LongText => ElementKind::Text,
                        Control::File => ElementKind::File,
                        _ => ElementKind::Choice,
                    },
                    label: names.join(" ").trim().to_owned(),
                    value: match field.control {
                        Control::Checkbox if field.on => "on".to_owned(),
                        Control::Checkbox => "off".to_owned(),
                        _ if field.value.is_empty() => on.join(", "),
                        _ => field.value.clone(),
                    },
                    options: field.choices.iter().map(|one| one.label.clone()).collect(),
                    is_required: field.required,
                    is_off: false,
                    error: field.error.as_ref().map(|error| error.words.clone()),
                }
            }
        }
    }
}

impl Open {
    fn part(&self, id: &str) -> Result<&Part, CoreError> {
        let at = id.strip_prefix(&self.look);
        let at = at.and_then(|at| at.strip_prefix('-')?.parse::<usize>().ok());
        at.and_then(|at| self.parts.get(at))
            .ok_or_else(|| expired(format!("{id} is not in the newest look at the page")))
    }

    fn field(&self, id: &str) -> Result<&Spot, CoreError> {
        match self.part(id)? {
            Part::Field(spot) => Ok(spot),
            Part::Button(..) => Err(wrong(id, "a field")),
        }
    }

    /// Whether a click on `button` may send something in the user's name.
    fn sends(&self, button: &Button) -> bool {
        let asks_contact = self.parts.iter().any(|part| match part {
            Part::Field(spot) => {
                spot.field.control == Control::File
                    || Said::new(&spot.field.label).has_any(&["email", "e mail"])
            }
            Part::Button(..) => false,
        });
        button.may_send(asks_contact)
    }

    async fn now(&self, has_changed: bool) -> Result<PageNow, CoreError> {
        let sights = self.sheet.sights().await?.into_iter().next();
        let sight = sights.unwrap_or_default();
        Ok(PageNow {
            url: sight.url,
            title: sight.title,
            has_changed,
        })
    }
}

fn wrong(id: &str, wanted: &'static str) -> CoreError {
    let found = format!("{id}, which is of another kind");
    refused(PageError::WrongField { wanted, found })
}

/// Opens a link in the turn's page, which opens with the first.
pub async fn navigate(ctx: Ctx, input: Navigate) -> Result<PageNow, CoreError> {
    let turn = turn_of(&ctx)?;
    let link = ExternalLink::parse(&input.url)?;
    if !link.as_str().starts_with("http") {
        let detail = "a page opens from a link with http or https";
        return Err(CoreError::new(ErrorCode::LinkRefused, detail));
    }
    let mut page = turn.page.0.lock().await;
    let open = match page.take() {
        Some(open) => open,
        None => {
            let tab = unsent::tab_for_a_form(&ctx).await?;
            let own = Ctx {
                caller: Caller::User,
                ..ctx.clone()
            };
            Open {
                sheet: Sheet::new(own, tab),
                look: String::new(),
                parts: Vec::new(),
            }
        }
    };
    let open = page.insert(open);
    open.parts.clear();
    open.sheet.load(link.as_str()).await?;
    open.now(true).await
}

/// Looks at the page. The ids of an older look end here.
pub async fn observe(ctx: Ctx, _: NoInput) -> Result<PageElements, CoreError> {
    let mut open = held(&ctx).await?;
    let mut spots = open.sheet.fields().await?;
    spots.retain(|spot| !spot.field.trap);
    let is_field = |node: &Node| {
        let same = |spot: &Spot| spot.node == *node || spot.choices.contains(node);
        spots.iter().any(same)
    };
    let mut buttons = open.sheet.buttons().await?;
    buttons.retain(|(node, button)| !button.text.is_empty() && !is_field(node));
    buttons.sort_by_key(|(_, button)| button.outside);
    let buttons = buttons
        .into_iter()
        .map(|(node, one)| Part::Button(node, one));
    open.parts = spots
        .into_iter()
        .map(|spot| Part::Field(Box::new(spot)))
        .chain(buttons)
        .collect();
    open.look = std::iter::repeat_with(fastrand::alphanumeric)
        .take(LOOK_LETTERS)
        .collect();
    let named = open.parts.iter().enumerate();
    let elements = named
        .map(|(at, part)| part.element(format!("{}-{at}", open.look)))
        .collect();
    let PageNow { url, title, .. } = open.now(false).await?;
    Ok(PageElements {
        url,
        title,
        elements,
    })
}

/// Clicks a button or a link, and follows it to the tab that it opens. It never clicks what sends an
/// application, an invite or a message.
pub async fn click(ctx: Ctx, input: ElementInput) -> Result<PageNow, CoreError> {
    may_send(&ctx).await?;
    let mut open = held(&ctx).await?;
    let Part::Button(node, button) = open.part(&input.id)? else {
        return Err(wrong(&input.id, "a button or a link"));
    };
    if open.sends(button) {
        let detail = format!(
            "\"{}\" may send something in the user's name. Only `apply.start` sends an application",
            button.text
        );
        return Err(CoreError::new(ErrorCode::OnlyTheUser, detail));
    }
    let sights = open.sheet.sights().await?.into_iter();
    let mut known: Vec<_> = sights.map(|sight| sight.mark).collect();
    if open.sheet.click(node).await.map_err(told)?.opened {
        open.sheet = open.sheet.opened().await?;
        open.parts.clear();
        known.clear();
    }
    let mut has_changed = false;
    while let Some(sight) = open.sheet.changed(&known, Deadline::PAGE_CHANGES).await? {
        has_changed = true;
        if sight.ready {
            break;
        }
        known.push(sight.mark);
    }
    open.now(has_changed).await
}

/// Types a text in place of what a field holds.
pub async fn type_text(ctx: Ctx, input: TypeText) -> Result<NoOutput, CoreError> {
    let open = held(&ctx).await?;
    let spot = open.field(&input.id)?;
    let field = &spot.field;
    if !matches!(field.control, Control::Text | Control::LongText) {
        return Err(wrong(&input.id, "a text field"));
    }
    if field.kind == "password" {
        return Err(CoreError::new(
            ErrorCode::OnlyTheUser,
            "only the user types a password",
        ));
    }
    if input.text.contains('\n') && field.kind != "textarea" {
        return Err(refused(PageError::LineBreakRefused));
    }
    let typed = open.sheet.type_text(&spot.node, &input.text).await;
    typed.map(|()| NoOutput {}).map_err(told)
}

/// Takes an option of a list, a group or a box to tick.
pub async fn choose(ctx: Ctx, input: Choose) -> Result<NoOutput, CoreError> {
    let open = held(&ctx).await?;
    let (sheet, spot, label) = (&open.sheet, open.field(&input.id)?, input.option);
    let typed = match spot.field.control {
        Control::Menu => "",
        _ => &label,
    };
    let enters = sheet.enters(spot, typed).await?;
    let offers = OnceLock::new();
    let is_it = |offered: &[String]| {
        offers.get_or_init(|| offered.to_vec());
        offered.iter().position(|one| *one == label)
    };
    let missing = |offered: Vec<String>| {
        let label = label.clone();
        BrowserError::Page(PageError::OptionMissing { label, offered })
    };
    let choices = spot.field.choices.iter().map(|choice| &choice.label);
    let choice = || {
        let node = choices.clone().zip(&spot.choices);
        let node = node.clone().find(|(name, _)| **name == label);
        node.map(|(_, node)| node)
            .ok_or_else(|| missing(choices.clone().cloned().collect()))
    };
    let chosen = async {
        match spot.field.control {
            Control::Text | Control::LongText | Control::File => {
                let found = spot.field.kind.clone();
                let wanted = "a list, a group or a box to tick";
                Err(PageError::WrongField { wanted, found }.into())
            }
            Control::Select => sheet.select(&spot.node, &label).await,
            Control::Checkbox => match label.as_str() {
                "on" | "off" => sheet.set_checked(&spot.node, label == "on").await,
                _ => Err(missing(vec!["on".to_owned(), "off".to_owned()])),
            },
            Control::Radio | Control::Checkboxes => sheet.set_checked(choice()?, true).await,
            Control::Buttons => sheet.click(choice()?).await.map(drop),
            Control::Combobox | Control::Prompt | Control::Menu | Control::Typeahead => {
                match sheet.pick(spot, typed, enters, is_it).await? {
                    Picked::Option(_) if spot.field.multiple => sheet.finish(spot).await,
                    Picked::Option(_) => Ok(()),
                    Picked::NotOffered | Picked::Lost => {
                        Err(missing(offers.get().cloned().unwrap_or_default()))
                    }
                }
            }
        }
    };
    chosen.await.map(|()| NoOutput {}).map_err(told)
}

/// Prints 1 of the user's own documents to a PDF and gives it to a file field.
pub async fn upload(ctx: Ctx, input: Upload) -> Result<NoOutput, CoreError> {
    let open = held(&ctx).await?;
    let spot = open.field(&input.id)?;
    if spot.field.control != Control::File {
        return Err(wrong(&input.id, "a file field"));
    }
    let id = input.document_id.clone();
    let read = move |db: &_| {
        Ok(match id.as_str() {
            RESUME => resume::get(db)?.map(|resume| resume.source.markdown),
            id => documents::get(db, id)?.map(|document| document.written.markdown),
        })
    };
    let markdown = ctx.store.read(read).await?;
    let markdown = markdown
        .ok_or_else(|| CoreError::new(ErrorCode::UnknownDocument, input.document_id.clone()))?;
    let Facts {
        first_name,
        last_name,
        ..
    } = Facts::of_resume(&about(&markdown), index().await?);
    let pdf = writing::printed(&ctx, &markdown, "Resume").await?;
    let folder = folder_of(&ctx, &turn_of(&ctx)?.operation_id).join(&input.id);
    let name = format!("{first_name} {last_name} Resume");
    let file = writing::keep(folder, name.trim(), "pdf", pdf).await?;
    match open.sheet.upload(&spot.node, &file).await.map_err(told)? {
        true => Ok(NoOutput {}),
        false => Err(refused(PageError::ValueChanged {
            read: String::new(),
        })),
    }
}

/// Reads the words that a person sees, frame by frame.
pub async fn read_text(ctx: Ctx, _: NoInput) -> Result<PageText, CoreError> {
    let open = held(&ctx).await?;
    let sights = open.sheet.sights().await?;
    let lines = sights.iter().flat_map(|sight| &sight.lines);
    let text = lines.map(String::as_str).collect::<Vec<_>>().join("\n");
    let PageNow { url, title, .. } = open.now(false).await?;
    Ok(PageText { url, title, text })
}
