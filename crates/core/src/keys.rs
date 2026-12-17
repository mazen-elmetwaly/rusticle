//! Platform-neutral key and mouse-button names used in the config
//! (`"F8"`, `"1"`, `"MouseRight"`, `"Ctrl+Shift+F9"`). The app maps OS key
//! codes onto these.

use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    /// Side button "back" (XBUTTON1).
    X1,
    /// Side button "forward" (XBUTTON2).
    X2,
}

/// A single key or mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// `A`..`Z` (stored uppercase) and `0`..`9` on the main row.
    Char(char),
    /// `F1`..`F24`.
    F(u8),
    /// `Numpad0`..`Numpad9`.
    Numpad(u8),
    Space,
    Tab,
    Enter,
    Escape,
    Backspace,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    CapsLock,
    Shift,
    Ctrl,
    Alt,
    Win,
    Mouse(MouseButton),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown key {0:?}")]
pub struct KeyParseError(pub String);

/// Named keys. The first name of each key is the canonical one (Display).
const NAMED: &[(&str, Key)] = &[
    ("Space", Key::Space),
    ("Tab", Key::Tab),
    ("Enter", Key::Enter),
    ("Return", Key::Enter),
    ("Escape", Key::Escape),
    ("Esc", Key::Escape),
    ("Backspace", Key::Backspace),
    ("Insert", Key::Insert),
    ("Delete", Key::Delete),
    ("Del", Key::Delete),
    ("Home", Key::Home),
    ("End", Key::End),
    ("PageUp", Key::PageUp),
    ("PageDown", Key::PageDown),
    ("Up", Key::Up),
    ("Down", Key::Down),
    ("Left", Key::Left),
    ("Right", Key::Right),
    ("CapsLock", Key::CapsLock),
    ("Shift", Key::Shift),
    ("Ctrl", Key::Ctrl),
    ("Control", Key::Ctrl),
    ("Alt", Key::Alt),
    ("Win", Key::Win),
    ("MouseLeft", Key::Mouse(MouseButton::Left)),
    ("MouseRight", Key::Mouse(MouseButton::Right)),
    ("MouseMiddle", Key::Mouse(MouseButton::Middle)),
    ("MouseX1", Key::Mouse(MouseButton::X1)),
    ("Mouse4", Key::Mouse(MouseButton::X1)),
    ("MouseX2", Key::Mouse(MouseButton::X2)),
    ("Mouse5", Key::Mouse(MouseButton::X2)),
];

/// Parses `prefix` + a number in `range`, e.g. `F12` or `Numpad3`.
fn numbered(s: &str, prefix: &str, range: std::ops::RangeInclusive<u8>) -> Option<u8> {
    let head = s.get(..prefix.len())?;
    if !head.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let digits = &s[prefix.len()..];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|n| range.contains(n))
}

impl FromStr for Key {
    type Err = KeyParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut chars = s.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && c.is_ascii_alphanumeric()
        {
            return Ok(Self::Char(c.to_ascii_uppercase()));
        }
        if let Some(n) = numbered(s, "Numpad", 0..=9) {
            return Ok(Self::Numpad(n));
        }
        if let Some(n) = numbered(s, "F", 1..=24) {
            return Ok(Self::F(n));
        }
        NAMED
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(s))
            .map(|&(_, key)| key)
            .ok_or_else(|| KeyParseError(s.to_owned()))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(c) => write!(f, "{c}"),
            Self::F(n) => write!(f, "F{n}"),
            Self::Numpad(n) => write!(f, "Numpad{n}"),
            other => {
                let name = NAMED
                    .iter()
                    .find(|(_, key)| key == other)
                    .map_or("?", |(name, _)| name);
                f.write_str(name)
            }
        }
    }
}

/// A key plus the modifiers that must be held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hotkey {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl FromStr for Hotkey {
    type Err = KeyParseError;

    /// `"F8"`, `"Ctrl+F8"`, `"Ctrl+Shift+MouseX2"`. Case-insensitive.
    /// Modifiers come first; the last part is the key itself.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || KeyParseError(s.to_owned());
        let mut parts: Vec<&str> = s.split('+').map(str::trim).collect();
        let key: Key = parts.pop().ok_or_else(err)?.parse().map_err(|_| err())?;
        let mut hotkey = Self {
            key,
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
        };
        for part in parts {
            let flag = match part.parse::<Key>().map_err(|_| err())? {
                Key::Ctrl => &mut hotkey.ctrl,
                Key::Alt => &mut hotkey.alt,
                Key::Shift => &mut hotkey.shift,
                Key::Win => &mut hotkey.win,
                _ => return Err(err()),
            };
            if std::mem::replace(flag, true) {
                return Err(err()); // same modifier twice
            }
        }
        let repeats_key = match key {
            Key::Ctrl => hotkey.ctrl,
            Key::Alt => hotkey.alt,
            Key::Shift => hotkey.shift,
            Key::Win => hotkey.win,
            _ => false,
        };
        if repeats_key {
            return Err(err()); // e.g. "Ctrl+Ctrl"
        }
        Ok(hotkey)
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.win, "Win+"),
        ] {
            if held {
                f.write_str(name)?;
            }
        }
        write!(f, "{}", self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Key {
        s.parse().unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn parses_letters_digits_and_function_keys() {
        assert_eq!(key("F"), Key::Char('F'));
        assert_eq!(key("f"), Key::Char('F'));
        assert_eq!(key("1"), Key::Char('1'));
        assert_eq!(key("F8"), Key::F(8));
        assert_eq!(key("f24"), Key::F(24));
        assert_eq!(key("Numpad7"), Key::Numpad(7));
    }

    #[test]
    fn parses_named_keys_case_insensitively() {
        assert_eq!(key("space"), Key::Space);
        assert_eq!(key("Esc"), Key::Escape);
        assert_eq!(key("ESCAPE"), Key::Escape);
        assert_eq!(key("PageDown"), Key::PageDown);
        assert_eq!(key("Control"), Key::Ctrl);
    }

    #[test]
    fn parses_mouse_buttons() {
        assert_eq!(key("MouseRight"), Key::Mouse(MouseButton::Right));
        assert_eq!(key("mouseleft"), Key::Mouse(MouseButton::Left));
        assert_eq!(key("MouseMiddle"), Key::Mouse(MouseButton::Middle));
        assert_eq!(key("Mouse4"), Key::Mouse(MouseButton::X1));
        assert_eq!(key("MouseX2"), Key::Mouse(MouseButton::X2));
    }

    #[test]
    fn rejects_unknown_keys() {
        for bad in ["", "F0", "F25", "Numpad10", "AB", "Mouse9", "é", "+"] {
            assert!(bad.parse::<Key>().is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn display_round_trips() {
        for k in [
            Key::Char('F'),
            Key::Char('5'),
            Key::F(12),
            Key::Numpad(0),
            Key::Space,
            Key::PageUp,
            Key::Ctrl,
            Key::Mouse(MouseButton::Right),
            Key::Mouse(MouseButton::X1),
        ] {
            assert_eq!(k.to_string().parse::<Key>(), Ok(k), "{k}");
        }
        assert_eq!(Key::Mouse(MouseButton::Right).to_string(), "MouseRight");
    }

    #[test]
    fn parses_hotkeys_with_modifiers() {
        let h: Hotkey = "ctrl+Shift+F9".parse().expect("valid");
        assert_eq!(h.key, Key::F(9));
        assert!(h.ctrl && h.shift && !h.alt && !h.win);
        assert_eq!(h.to_string(), "Ctrl+Shift+F9");

        let plain: Hotkey = "F8".parse().expect("valid");
        assert!(!plain.ctrl && !plain.alt && !plain.shift && !plain.win);
        assert_eq!(plain.to_string(), "F8");
    }

    #[test]
    fn rejects_bad_hotkeys() {
        for bad in ["", "Ctrl+", "+F8", "Ctrl+Ctrl", "Ctrl+Nope", "F8+Ctrl"] {
            assert!(bad.parse::<Hotkey>().is_err(), "{bad:?} should be rejected");
        }
    }
}
