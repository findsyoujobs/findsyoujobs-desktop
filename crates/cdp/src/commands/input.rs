use std::path::PathBuf;

use serde::Serialize;

use crate::client::Command;
use crate::commands::browser::Done;

/// What the mouse does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum MouseAction {
    #[serde(rename = "mouseMoved")]
    Move,
    #[serde(rename = "mousePressed")]
    Press,
    #[serde(rename = "mouseReleased")]
    Release,
    #[serde(rename = "mouseWheel")]
    Wheel,
}

/// Moves, presses or releases the mouse, as a hand would.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchMouseEvent {
    #[serde(rename = "type")]
    action: MouseAction,
    x: f64,
    y: f64,
    button: &'static str,
    click_count: u8,
    buttons: u8,
    delta_x: f64,
    delta_y: f64,
}

impl DispatchMouseEvent {
    pub fn new(action: MouseAction, x: f64, y: f64) -> Self {
        let presses = matches!(action, MouseAction::Press | MouseAction::Release);
        Self::by_hand(action, (x, y), presses, u8::from(presses))
    }

    /// `held` says that the left button is down, as it is while a hand drags.
    pub fn by_hand(action: MouseAction, (x, y): (f64, f64), held: bool, click_count: u8) -> Self {
        let is_left = held || action == MouseAction::Release;
        Self {
            action,
            x,
            y,
            button: if is_left { "left" } else { "none" },
            click_count,
            buttons: u8::from(held && action != MouseAction::Release),
            delta_x: 0.0,
            delta_y: 0.0,
        }
    }

    pub fn wheel(at: (f64, f64), across: f64, down: f64) -> Self {
        Self {
            delta_x: across,
            delta_y: down,
            ..Self::by_hand(MouseAction::Wheel, at, false, 0)
        }
    }
}

impl Command for DispatchMouseEvent {
    const METHOD: &'static str = "Input.dispatchMouseEvent";
    type Reply = Done;
}

/// Presses or lifts 1 key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchKeyEvent {
    /// `keyDown` or `keyUp`.
    #[serde(rename = "type")]
    pub action: &'static str,
    pub key: String,
    pub code: String,
    pub windows_virtual_key_code: u8,
    /// The text the key writes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 8 while Shift is down.
    pub modifiers: u8,
}

impl Command for DispatchKeyEvent {
    const METHOD: &'static str = "Input.dispatchKeyEvent";
    type Reply = Done;
}

/// Writes text that no key of the keyboard writes, such as an emoji.
#[derive(Serialize)]
pub struct InsertText {
    pub text: String,
}

impl Command for InsertText {
    const METHOD: &'static str = "Input.insertText";
    type Reply = Done;
}

/// What a drag does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DragAction {
    DragEnter,
    DragOver,
    Drop,
}

/// Drags files over a page.
#[derive(Serialize)]
pub struct DispatchDragEvent {
    #[serde(rename = "type")]
    pub action: DragAction,
    pub x: f64,
    pub y: f64,
    pub data: DragData,
}

/// The files of a drag.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DragData {
    items: [(); 0],
    files: Vec<PathBuf>,
    drag_operations_mask: u8,
}

impl DragData {
    pub fn copying(files: Vec<PathBuf>) -> Self {
        Self {
            items: [],
            files,
            drag_operations_mask: 1,
        }
    }
}

impl Command for DispatchDragEvent {
    const METHOD: &'static str = "Input.dispatchDragEvent";
    type Reply = Done;
}
