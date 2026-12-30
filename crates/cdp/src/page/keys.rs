use std::time::Duration;

use crate::commands::input::DispatchKeyEvent;

const SHIFTED_DIGITS: [char; 10] = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];
const MARKS: [(char, char, &str, u8); 11] = [
    (';', ':', "Semicolon", 186),
    ('=', '+', "Equal", 187),
    (',', '<', "Comma", 188),
    ('-', '_', "Minus", 189),
    ('.', '>', "Period", 190),
    ('/', '?', "Slash", 191),
    ('`', '~', "Backquote", 192),
    ('[', '{', "BracketLeft", 219),
    ('\\', '|', "Backslash", 220),
    (']', '}', "BracketRight", 221),
    ('\'', '"', "Quote", 222),
];

/// 1 character, and the pause before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keystroke {
    pub gap: Duration,
    pub character: char,
}

/// What the keyboard does after the last character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Tab, so the page checks the field.
    Tab,
    /// Nothing, so a list the page opened under the field stays open.
    Stay,
}

/// A key that moves in a list or closes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    ArrowDown,
    Enter,
    Escape,
}

impl Key {
    pub(super) fn event(self) -> DispatchKeyEvent {
        match self {
            Self::ArrowDown => plain_key("ArrowDown", 40),
            Self::Enter => DispatchKeyEvent {
                text: Some("\r".to_owned()),
                ..plain_key("Enter", 13)
            },
            Self::Escape => plain_key("Escape", 27),
        }
    }
}

/// How a text is typed. It replaces what the field holds, and a plan with no keys empties the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypingPlan {
    pub keys: Vec<Keystroke>,
    pub leave: Leave,
}

impl TypingPlan {
    /// `text` with the same `gap` before each character, then Tab.
    pub fn even(text: &str, gap: Duration) -> Self {
        Self {
            keys: text
                .replace("\r\n", "\n")
                .chars()
                .map(|character| Keystroke { gap, character })
                .collect(),
            leave: Leave::Tab,
        }
    }

    /// The same plan, with the field still in use after the last character.
    pub fn staying(self) -> Self {
        Self {
            leave: Leave::Stay,
            ..self
        }
    }

    pub fn text(&self) -> String {
        self.keys.iter().map(|key| key.character).collect()
    }

    /// How long the plan takes, before what Chrome and the page add.
    pub fn duration(&self) -> Duration {
        self.keys.iter().map(|key| key.gap).sum()
    }
}

/// The key of a US keyboard that writes `character`, or `None` when no key does.
pub(super) fn key_for(character: char) -> Option<DispatchKeyEvent> {
    let (code, virtual_key) = match character {
        '\n' => ("Enter".to_owned(), 13),
        ' ' => ("Space".to_owned(), 32),
        'a'..='z' | 'A'..='Z' => {
            let letter = character.to_ascii_uppercase();
            (format!("Key{letter}"), u8::try_from(letter).ok()?)
        }
        _ => digit(character).or_else(|| mark(character))?,
    };
    let (key, text) = match character {
        '\n' => ("Enter".to_owned(), "\r".to_owned()),
        _ => (character.to_string(), character.to_string()),
    };
    Some(DispatchKeyEvent {
        action: "keyDown",
        key,
        code,
        windows_virtual_key_code: virtual_key,
        text: Some(text),
        modifiers: 0,
    })
}

/// A key that writes nothing.
pub(super) fn plain_key(name: &str, virtual_key: u8) -> DispatchKeyEvent {
    DispatchKeyEvent {
        action: "keyDown",
        key: name.into(),
        code: name.into(),
        windows_virtual_key_code: virtual_key,
        text: None,
        modifiers: 0,
    }
}

fn digit(character: char) -> Option<(String, u8)> {
    let digit = match SHIFTED_DIGITS.iter().position(|mark| *mark == character) {
        Some(at) => u8::try_from(at).ok()?,
        None => u8::try_from(character.to_digit(10)?).ok()?,
    };
    Some((format!("Digit{digit}"), b'0' + digit))
}

fn mark(character: char) -> Option<(String, u8)> {
    MARKS
        .iter()
        .find(|(plain, shifted, ..)| [*plain, *shifted].contains(&character))
        .map(|(_, _, code, virtual_key)| ((*code).to_owned(), *virtual_key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_character_of_a_us_keyboard_names_the_key_that_writes_it() {
        let cases = [
            ('a', "KeyA", 65),
            ('Z', "KeyZ", 90),
            ('0', "Digit0", 48),
            (')', "Digit0", 48),
            ('@', "Digit2", 50),
            ('(', "Digit9", 57),
            ('.', "Period", 190),
            ('"', "Quote", 222),
            (' ', "Space", 32),
        ];
        for (character, code, virtual_key) in cases {
            let key = key_for(character);
            let text = Some(character.to_string());
            let named = key.map(|key| (key.code, key.windows_virtual_key_code, key.text));
            assert_eq!(named, Some((code.to_owned(), virtual_key, text)));
        }
    }

    #[test]
    fn a_character_no_key_writes_has_no_key() {
        for character in ['é', '🚀', '\t', '\u{0}'] {
            assert_eq!(key_for(character), None);
        }
    }

    #[test]
    fn a_plan_keeps_its_text_and_adds_up_its_gaps() {
        let plan = TypingPlan::even("a\r\nb", Duration::from_millis(7));
        assert_eq!(plan.text(), "a\nb");
        assert_eq!(plan.duration(), Duration::from_millis(21));
        assert_eq!(plan.leave, Leave::Tab);
        assert_eq!(plan.staying().leave, Leave::Stay);
    }
}
