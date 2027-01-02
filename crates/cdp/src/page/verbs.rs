use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::TryRecvError;
use tokio::{join, select};

use super::keys::{Key, Leave, TypingPlan, key_for, plain_key};
use super::{Node, Page, PageError, Point, VERBS, gone, parsed};
use crate::client::Command;
use crate::commands::dom::{Focus, GetFrameOwner, SetFileInputFiles};
use crate::commands::input::{
    DispatchDragEvent, DispatchKeyEvent, DispatchMouseEvent, DragAction, DragData, InsertText,
    MouseAction,
};
use crate::commands::page::WindowOpen;
use crate::error::CdpError;
use crate::pace::pace;

/// 1 point of a [`MousePath`], measured on the line from where the mouse is to where it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathStep {
    /// The pause before the mouse moves here.
    pub gap: Duration,
    /// 0 is where the mouse is, and 1 where it goes.
    pub along: f64,
    /// How far beside the line, as a part of its length.
    pub aside: f64,
}

/// How the mouse gets to a node. Its last move always ends on the node.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MousePath(pub Vec<PathStep>);

impl MousePath {
    /// `points` moves on a straight line, with the same `gap` before each.
    pub fn straight(points: u32, gap: Duration) -> Self {
        let step = |point| PathStep {
            gap,
            along: f64::from(point) / f64::from(points),
            aside: 0.0,
        };
        Self((1..=points).map(step).collect())
    }

    /// How long the path takes, before what Chrome and the page add.
    pub fn duration(&self) -> Duration {
        self.0.iter().map(|step| step.gap).sum()
    }
}

/// 1 turn of the mouse wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WheelTurn {
    /// The pause before it.
    pub gap: Duration,
    /// How many pixels down. A turn up is below 0.
    pub down: i32,
}

/// What a node reads after a click reached it. The first 2 are `None` when the click left the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Pressed {
    /// Whether a checkbox, a radio button or a switch is on.
    pub checked: Option<bool>,
    /// Whether the list or the section it opens is open.
    pub expanded: Option<bool>,
    /// Whether the page opened a tab by then. The tab waits for [`Page::opened`], as one that comes
    /// later does.
    #[serde(skip)]
    pub opened: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Checked {
    wrong: Option<String>,
    disabled: bool,
    hidden: bool,
    blocked: Option<String>,
    breaks: bool,
    format: Option<String>,
    outside: Option<String>,
    picked: bool,
    accept: Option<String>,
    offered: Option<Vec<String>>,
    x: f64,
    y: f64,
    at: i64,
    chosen: bool,
    checked: bool,
    filled: bool,
}

#[derive(Deserialize)]
struct FieldRead {
    value: String,
    at: Option<i64>,
    invalid: Option<String>,
}

#[derive(Deserialize)]
struct Receipt {
    trusted: bool,
    #[serde(default)]
    files: Vec<ListedFile>,
}

#[derive(PartialEq, Eq, Deserialize)]
struct ListedFile {
    name: String,
    size: u64,
}

const PRESSABLE: &str = "a node to press, and a select takes an option";
const TOGGLE: &str = "a checkbox, a radio button or a switch";
const TYPED: &str = "a field to type in";
const SELECT: &str = "a select that takes 1 option";
const FILES: &str = "a file input that takes this many files";

impl Checked {
    fn passed(self, wanted: &'static str) -> Result<Self, PageError> {
        if let Some(found) = self.wrong {
            return Err(PageError::WrongField { wanted, found });
        }
        if self.disabled {
            return Err(PageError::TargetDisabled);
        }
        if self.hidden {
            return Err(PageError::TargetHidden);
        }
        if self.breaks {
            return Err(PageError::LineBreakRefused);
        }
        if let Some(kind) = self.format {
            return Err(PageError::FormatRefused { kind });
        }
        if let Some(message) = self.outside {
            return Err(PageError::FieldInvalid { message });
        }
        if let Some(by) = self.blocked {
            return Err(PageError::ClickBlocked { by });
        }
        Ok(self)
    }
}

impl Page {
    /// Moves the mouse along `path` to the middle of `node` and clicks it. A checkbox or a radio
    /// button that the page draws through its label is clicked on that label.
    pub async fn click(&self, node: &Node, path: &MousePath) -> Result<Pressed, PageError> {
        self.press_if(node, path, async { Ok(true) }).await
    }

    /// The same, for a `node` that the script `find` gives alone, and `may` decides with the mouse on it.
    /// Only the script runs between its yes and the press. If it does not give `node` alone any more, or
    /// after a no, nothing is pressed, and the click fails with [`PageError::HeldBack`]. The script runs
    /// again in each event of the press, before the event gets to the document. From the event on in which
    /// it gives something else the document gets none, and the click fails with [`PageError::ClickNotReceived`].
    pub async fn click_if(
        &self,
        node: &Node,
        path: &MousePath,
        find: &str,
        may: impl Future<Output = bool>,
    ) -> Result<Pressed, PageError> {
        let watch = format!(
            "((node) => {{ const verbs = {VERBS}; return verbs.watchPress(node, () => ({find})(verbs)); }})"
        );
        let may = async { Ok(may.await && self.call_on(node, &watch, vec![]).await?) };
        self.press_if(node, path, may).await
    }

    async fn press_if(
        &self,
        node: &Node,
        path: &MousePath,
        may: impl Future<Output = Result<bool, PageError>>,
    ) -> Result<Pressed, PageError> {
        let at = self.reach(node, path, "click").await?;
        let mut events = self.0.client.events()?;
        let asked = self.asked();
        let press = async {
            let _input = self.input().await?;
            if !may.await? {
                return Err(PageError::HeldBack);
            }
            self.mouse_event(MouseAction::Press, at).await?;
            self.mouse_event(MouseAction::Release, at).await
        };
        let (receipt, sent) = self.receipt_of(node, press).await;
        sent?;
        if !receipt?.is_some_and(|click| click.trusted) {
            return Err(PageError::ClickNotReceived);
        }
        let read = select! {
            read = self.on(node, "pressed", vec![]) => read,
            left = self.leaves(node, asked) => left.map(|()| Pressed::default()),
        };
        let mut pressed: Pressed = match read {
            Err(PageError::NodeGone { .. }) => Pressed::default(),
            read => read?,
        };
        loop {
            match events.try_recv() {
                Ok(event) => {
                    let is_own = event.session.as_ref() == Some(&node.document.session);
                    pressed.opened |= is_own && event.parse::<WindowOpen>()?.is_some();
                }
                Err(TryRecvError::Lagged(missed)) => {
                    return Err(CdpError::EventsLost { missed }.into());
                }
                Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            }
        }
        Ok(pressed)
    }

    /// Turns the wheel with the mouse in the middle of what the page shows, so whatever scrolls there
    /// does.
    pub async fn wheel(&self, turns: &[WheelTurn]) -> Result<(), PageError> {
        let middle = self.read("[innerWidth / 2, innerHeight / 2]").await?;
        let (x, y) = parsed(middle)?;
        self.mouse_event(MouseAction::Move, Point { x, y }).await?;
        for turn in turns {
            pace(turn.gap).await;
            let mut event = DispatchMouseEvent::new(MouseAction::Wheel, x, y);
            event.delta_y = f64::from(turn.down);
            self.call(&event).await?;
        }
        Ok(())
    }

    /// Presses `key` in `node`. Enter in a field outside a list can submit a form.
    pub async fn press(&self, node: &Node, key: Key) -> Result<(), PageError> {
        let _input = self.input().await?;
        self.focus(node).await?;
        self.press_key(node, key.event()).await
    }

    /// Turns a checkbox or a radio button on or off. It sends nothing when the node already is.
    pub async fn set_checked(
        &self,
        node: &Node,
        on: bool,
        path: &MousePath,
    ) -> Result<(), PageError> {
        let state: Checked = self.on(node, "toggle", vec![]).await?;
        if state.passed(TOGGLE)?.checked == on {
            return Ok(());
        }
        let read = self.click(node, path).await?.checked;
        if read == Some(on) {
            return Ok(());
        }
        Err(PageError::ValueChanged {
            read: json!(read).to_string(),
        })
    }

    /// Types `plan` into `node` in place of what it holds, and returns the value the field then has.
    /// The page judges the field only when the plan leaves it. A date or a time goes in at once, in
    /// the format its field keeps, such as `2026-12-25`, and 2 trusted keys tell the page.
    pub async fn type_text(&self, node: &Node, plan: &TypingPlan) -> Result<String, PageError> {
        self.type_keys(node, plan, false).await
    }

    /// The same, for a `node` that the script `find` gives alone. The script runs in each event of a key,
    /// before the event gets to the document. From the event on in which it gives something else, or in
    /// which `node` is not in use, the document gets none, and the typing ends with [`PageError::HeldBack`].
    /// What was typed before stays.
    pub async fn type_if(
        &self,
        node: &Node,
        plan: &TypingPlan,
        find: &str,
    ) -> Result<String, PageError> {
        let watch = format!(
            "((node) => {{ const verbs = {VERBS}; verbs.watchKeys(node, () => ({find})(verbs)); }})"
        );
        self.call_on::<Value>(node, &watch, vec![]).await?;
        let typed = self.type_keys(node, plan, true).await;
        let end = self.evaluate_in(&node.document, format!("{VERBS}.endKeys()"));
        match (typed, end.await) {
            (Err(PageError::NodeGone { .. }), _) => Err(PageError::HeldBack),
            (typed, Ok(_)) => typed,
            (_, Err(error)) => Err(error),
        }
    }

    async fn type_keys(
        &self,
        node: &Node,
        plan: &TypingPlan,
        is_watched: bool,
    ) -> Result<String, PageError> {
        let text = plan.text();
        let breaks = json!(text.contains('\n'));
        let ready: Checked = self
            .on(node, "startTyping", vec![breaks, json!(text)])
            .await?;
        let picked = ready.passed(TYPED)?.picked;
        let input = self.input().await?;
        self.focus(node).await?;
        if picked {
            self.on::<Value>(node, "hold", vec![json!(text)]).await?;
            self.press_key(node, plain_key("ArrowUp", 38)).await?;
            self.press_key(node, plain_key("ArrowDown", 40)).await?;
            if plan.leave == Leave::Tab {
                self.on::<Value>(node, "leave", vec![]).await?;
            }
            drop(input);
            return self.typed(node, &text, plan.leave).await;
        }
        let held: Checked = self.on(node, "selectAll", vec![]).await?;
        if plan.keys.is_empty() && held.filled {
            self.press_key(node, plain_key("Backspace", 8)).await?;
        }
        drop(input);
        for key in &plan.keys {
            pace(key.gap).await;
            let _input = self.input().await?;
            if is_watched {
                self.may_type(node).await?;
            }
            match key_for(key.character) {
                Some(event) => self.press_key(node, event).await?,
                None => {
                    self.still_there(node)?;
                    let text = key.character.to_string();
                    self.call(&InsertText { text }).await?;
                }
            }
        }
        if is_watched {
            self.may_type(node).await?;
        }
        if plan.leave == Leave::Tab {
            let _input = self.input().await?;
            self.press_key(node, plain_key("Tab", 9)).await?;
        }
        self.typed(node, &text, plan.leave).await
    }

    async fn may_type(&self, node: &Node) -> Result<(), PageError> {
        let may_type: bool = self.on(node, "mayType", vec![]).await?;
        if may_type {
            Ok(())
        } else {
            Err(PageError::HeldBack)
        }
    }

    async fn typed(&self, node: &Node, text: &str, leave: Leave) -> Result<String, PageError> {
        let read: FieldRead = self.on(node, "typed", vec![]).await?;
        if read.value != text {
            return Err(PageError::ValueChanged { read: read.value });
        }
        match read.invalid {
            Some(message) if leave == Leave::Tab => Err(PageError::FieldInvalid { message }),
            _ => Ok(read.value),
        }
    }

    /// Chooses the option of a select that reads `label`, with 1 trusted key. The list never opens,
    /// because on macOS it is a menu of the operating system.
    pub async fn select_option(&self, node: &Node, label: &str) -> Result<(), PageError> {
        let label = label.trim();
        let _input = self.input().await?;
        let choice: Checked = self.on(node, "choose", vec![json!(label)]).await?;
        let choice = choice.passed(SELECT)?;
        if let Some(offered) = choice.offered {
            return Err(PageError::OptionMissing {
                label: label.into(),
                offered,
            });
        }
        if choice.chosen {
            return Ok(());
        }
        self.focus(node).await?;
        if let Some(first) = label.chars().next() {
            let key = key_for(first).unwrap_or_else(|| DispatchKeyEvent {
                text: Some(first.into()),
                ..plain_key(&first.to_string(), 0)
            });
            self.press_key(node, key).await?;
        }
        self.press_key(node, plain_key("Tab", 9)).await?;
        let read: FieldRead = self.on(node, "chosen", vec![]).await?;
        if read.at != Some(choice.at) {
            return Err(PageError::ValueChanged { read: read.value });
        }
        match read.invalid {
            Some(message) => Err(PageError::FieldInvalid { message }),
            None => Ok(()),
        }
    }

    /// Puts `files` in a file input, a hidden one included. The input's `accept` list has to take each.
    pub async fn upload(&self, node: &Node, files: &[PathBuf]) -> Result<(), PageError> {
        let wanted = listed(files)?;
        let kinds: Vec<_> = files.iter().map(|file| kind_of(file)).collect();
        let ready: Checked = self.on(node, "startUpload", vec![json!(kinds)]).await?;
        if let Some(accept) = ready.passed(FILES)?.accept {
            let file = names(&wanted);
            return Err(PageError::FileTypeRefused { file, accept });
        }
        let set = SetFileInputFiles {
            files: files.to_vec(),
            backend_node_id: node.id,
        };
        let send = async {
            let _input = self.input().await?;
            self.send_to(node, &set).await
        };
        let (receipt, sent) = self.receipt_of(node, send).await;
        sent?;
        let read = match receipt? {
            Some(changed) => changed.files,
            None => self.on(node, "uploaded", vec![]).await?,
        };
        if read == wanted {
            return Ok(());
        }
        Err(PageError::ValueChanged { read: names(&read) })
    }

    /// Drags `files` along `path` and drops them on `node`.
    pub async fn drop_file(
        &self,
        node: &Node,
        files: &[PathBuf],
        path: &MousePath,
    ) -> Result<(), PageError> {
        let wanted = listed(files)?;
        let Point { x, y } = self.reach(node, path, "drop").await?;
        let drag = async {
            let _input = self.input().await?;
            for action in [
                DragAction::DragEnter,
                DragAction::DragOver,
                DragAction::Drop,
            ] {
                let data = DragData::copying(files.to_vec());
                self.call(&DispatchDragEvent { action, x, y, data }).await?;
            }
            Ok(())
        };
        let (receipt, sent) = self.receipt_of(node, drag).await;
        sent?;
        match receipt? {
            Some(drop) if drop.trusted && drop.files == wanted => Ok(()),
            Some(drop) if drop.trusted => Err(PageError::ValueChanged {
                read: names(&drop.files),
            }),
            _ => Err(PageError::DropNotReceived),
        }
    }

    /// Moves the mouse onto `node`, and has the page wait for `event` there.
    async fn reach(&self, node: &Node, path: &MousePath, event: &str) -> Result<Point, PageError> {
        let from = self.mouse();
        let to = self.aim(node, "aim", vec![]).await?;
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        for step in &path.0 {
            pace(step.gap).await;
            self.still_there(node)?;
            let on_the_way = Point {
                x: from.x + dx * step.along - dy * step.aside,
                y: from.y + dy * step.along + dx * step.aside,
            };
            let _input = self.input().await?;
            self.mouse_event(MouseAction::Move, on_the_way).await?;
        }
        let at = self.aim(node, "aimToReceive", vec![json!(event)]).await?;
        let _input = self.input().await?;
        self.mouse_event(MouseAction::Move, at).await?;
        Ok(at)
    }

    /// The middle of `node` in the page's own coordinates, through each iframe above it.
    async fn aim(
        &self,
        node: &Node,
        verb: &str,
        arguments: Vec<Value>,
    ) -> Result<Point, PageError> {
        let aimed: Checked = self.on(node, verb, arguments).await?;
        let mut at = aimed.passed(PRESSABLE)?;
        let mut document = node.document.clone();
        while let Some(parent) = &document.parent {
            let mut open = self.documents()?.into_iter();
            let above = open.find(|above| above.frame == *parent);
            let above = above.ok_or_else(|| gone("the iframe around it is gone".into()))?;
            let owner = GetFrameOwner {
                frame_id: document.frame.clone(),
            };
            let owner = self.0.client.call(Some(&above.session), &owner).await;
            let owner = Node {
                id: owner
                    .map_err(|error| self.gone(&above, error))?
                    .backend_node_id,
                document: above.clone(),
            };
            let point = vec![json!(at.x), json!(at.y)];
            let through: Checked = self.on(&owner, "through", point).await?;
            at = through.passed(PRESSABLE)?;
            document = above;
        }
        Ok(Point { x: at.x, y: at.y })
    }

    /// Runs `act` once the page waits for the event it sends. The wait ends at the event, or right
    /// after `act` when none came, also when the page took `node` out. An act that starts before the
    /// wait can load a new document first, and the receipt is lost with the old one.
    async fn receipt_of(
        &self,
        node: &Node,
        act: impl Future<Output = Result<(), PageError>>,
    ) -> (Result<Option<Receipt>, PageError>, Result<(), PageError>) {
        let asked = self.asked();
        let receipt = self.on::<Option<Receipt>>(node, "receipt", vec![]);
        let act = async {
            self.on::<Value>(node, "awaited", vec![]).await?;
            let sent = act.await;
            let gave_up = select! {
                gave_up = self.on::<Value>(node, "giveUp", vec![]) => gave_up.map(drop),
                left = self.leaves(node, asked) => left,
            };
            match gave_up {
                Ok(()) | Err(PageError::NodeGone { .. }) => sent,
                Err(error) => Err(error),
            }
        };
        join!(receipt, act)
    }

    async fn mouse_event(&self, action: MouseAction, at: Point) -> Result<(), PageError> {
        let event = DispatchMouseEvent::new(action, at.x, at.y);
        self.call(&event).await?;
        self.mouse_is_at(at);
        Ok(())
    }

    fn asked(&self) -> usize {
        self.0.state.borrow().asked.len()
    }

    async fn focus(&self, node: &Node) -> Result<(), PageError> {
        let focus = Focus {
            backend_node_id: node.id,
        };
        self.send_to(node, &focus).await
    }

    async fn send_to<C: Command>(&self, node: &Node, command: &C) -> Result<(), PageError> {
        let session = Some(&node.document.session);
        let sent = self.0.client.call(session, command).await;
        sent.map_err(|error| self.gone(&node.document, error))?;
        Ok(())
    }

    async fn press_key(&self, node: &Node, down: DispatchKeyEvent) -> Result<(), PageError> {
        self.still_there(node)?;
        self.call(&down).await?;
        let up = DispatchKeyEvent {
            action: "keyUp",
            text: None,
            ..down
        };
        self.call(&up).await?;
        Ok(())
    }
}

/// The ending of a file's name, and the media type of the kinds of file the app sends.
fn kind_of(file: &Path) -> Value {
    let ending = file.extension().unwrap_or_default().to_string_lossy();
    let ending = ending.to_lowercase();
    let media_type = match ending.as_str() {
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "txt" => "text/plain",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "",
    };
    json!({"ending": format!(".{ending}"), "type": media_type})
}

fn listed(files: &[PathBuf]) -> Result<Vec<ListedFile>, PageError> {
    files.iter().map(|file| listed_file(file)).collect()
}

fn listed_file(path: &Path) -> Result<ListedFile, PageError> {
    let missing = |reason: String| PageError::FileMissing {
        path: path.into(),
        reason,
    };
    if !path.is_absolute() {
        return Err(missing("Chrome needs its whole path".into()));
    }
    let kept = path
        .metadata()
        .map_err(|error| missing(error.to_string()))?;
    if !kept.is_file() {
        return Err(missing("it is not a file".into()));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok(ListedFile {
        name: name.into(),
        size: kept.len(),
    })
}

fn names(files: &[ListedFile]) -> String {
    let names: Vec<_> = files.iter().map(|file| file.name.as_str()).collect();
    names.join(", ")
}
