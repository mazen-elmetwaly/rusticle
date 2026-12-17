//! "Press a key to bind" (PLAN.md §4.3): a text field plus a Bind button.
//! While binding, the next key or mouse button pressed in the settings
//! window becomes the value. Esc cancels. The left mouse button is ignored
//! so clicking around the window still works; type `MouseLeft` if wanted.
//!
//! This only reads egui's own window events. Nothing here hooks, sends or
//! changes system input (PLAN.md §3).

use eframe::egui::{self, Event, Key as EKey, Modifiers, PointerButton};
use rusticle_core::keys::{Hotkey, Key, MouseButton};

/// What kind of value a field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindKind {
    /// One key or mouse button (slot keys, aim button). A lone modifier
    /// such as Shift is allowed.
    Single,
    /// A key with optional Ctrl/Alt/Shift (global hotkeys). Modifiers on
    /// their own are not bound; the next non-modifier key is.
    Hotkey,
}

/// Result of looking at one frame's events while binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Bound(String),
    Cancelled,
    Waiting,
}

/// Which field (if any) is currently waiting for a key.
#[derive(Default)]
pub struct Capture {
    active: Option<egui::Id>,
}

/// Maps an egui key to a config key. `None` for keys the overlay can't watch.
pub fn map_key(key: EKey) -> Option<Key> {
    Some(match key {
        EKey::Space => Key::Space,
        EKey::Tab => Key::Tab,
        EKey::Enter => Key::Enter,
        EKey::Escape => Key::Escape,
        EKey::Backspace => Key::Backspace,
        EKey::Insert => Key::Insert,
        EKey::Delete => Key::Delete,
        EKey::Home => Key::Home,
        EKey::End => Key::End,
        EKey::PageUp => Key::PageUp,
        EKey::PageDown => Key::PageDown,
        EKey::ArrowUp => Key::Up,
        EKey::ArrowDown => Key::Down,
        EKey::ArrowLeft => Key::Left,
        EKey::ArrowRight => Key::Right,
        EKey::CapsLock => Key::CapsLock,
        EKey::ShiftLeft | EKey::ShiftRight => Key::Shift,
        EKey::ControlLeft | EKey::ControlRight => Key::Ctrl,
        EKey::AltLeft | EKey::AltRight => Key::Alt,
        EKey::SuperLeft | EKey::SuperRight => Key::Win,
        // Letters, main-row digits and F1..F24 share their egui names.
        other => match other.name().parse::<Key>() {
            Ok(k @ (Key::Char(_) | Key::F(_))) => k,
            _ => return None,
        },
    })
}

fn map_button(button: PointerButton) -> Option<Key> {
    Some(Key::Mouse(match button {
        PointerButton::Primary => return None,
        PointerButton::Secondary => MouseButton::Right,
        PointerButton::Middle => MouseButton::Middle,
        PointerButton::Extra1 => MouseButton::X1,
        PointerButton::Extra2 => MouseButton::X2,
    }))
}

fn is_modifier(key: Key) -> bool {
    matches!(key, Key::Shift | Key::Ctrl | Key::Alt | Key::Win)
}

fn with_modifiers(key: Key, m: Modifiers) -> String {
    Hotkey {
        key,
        ctrl: m.ctrl,
        alt: m.alt,
        shift: m.shift,
        win: false,
    }
    .to_string()
}

/// Decides what one frame's events mean for a field that is binding.
pub fn capture(events: &[Event], kind: BindKind) -> Outcome {
    for event in events {
        match *event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => {
                if key == EKey::Escape && modifiers.is_none() {
                    return Outcome::Cancelled;
                }
                let Some(mapped) = map_key(key) else { continue };
                match kind {
                    BindKind::Single => return Outcome::Bound(mapped.to_string()),
                    BindKind::Hotkey if is_modifier(mapped) => continue,
                    BindKind::Hotkey => return Outcome::Bound(with_modifiers(mapped, modifiers)),
                }
            }
            Event::PointerButton {
                button,
                pressed: true,
                modifiers,
                ..
            } => {
                let Some(mapped) = map_button(button) else {
                    continue;
                };
                return Outcome::Bound(match kind {
                    BindKind::Single => mapped.to_string(),
                    BindKind::Hotkey => with_modifiers(mapped, modifiers),
                });
            }
            _ => {}
        }
    }
    Outcome::Waiting
}

/// True if `text` is a valid value for a field of this kind (empty is valid
/// for hotkeys: it means "not bound").
pub fn is_valid(text: &str, kind: BindKind) -> bool {
    match kind {
        BindKind::Single => text.parse::<Key>().is_ok(),
        BindKind::Hotkey => text.is_empty() || text.parse::<Hotkey>().is_ok(),
    }
}

/// A key field: text box (red when invalid) + Bind button. Returns true when
/// the value changed.
pub fn key_field(
    ui: &mut egui::Ui,
    cap: &mut Capture,
    id: egui::Id,
    value: &mut String,
    kind: BindKind,
) -> bool {
    let mut changed = false;
    let binding = cap.active == Some(id);
    if binding {
        match ui.input(|i| capture(&i.events, kind)) {
            Outcome::Bound(text) => {
                changed |= *value != text;
                *value = text;
                cap.active = None;
            }
            Outcome::Cancelled => cap.active = None,
            Outcome::Waiting => {}
        }
    }
    ui.horizontal(|ui| {
        let valid = is_valid(value, kind);
        let mut edit = egui::TextEdit::singleline(value)
            .desired_width(120.0)
            .hint_text(if kind == BindKind::Hotkey {
                "not set"
            } else {
                ""
            });
        if !valid {
            edit = edit.text_color(ui.visuals().error_fg_color);
        }
        changed |= ui.add(edit).on_hover_text(KEY_HELP).changed();
        let binding = cap.active == Some(id);
        let label = if binding {
            "Press a key… (Esc)"
        } else {
            "Bind"
        };
        let button = ui.add(egui::Button::new(label).selected(binding));
        if button.clicked() {
            cap.active = if binding { None } else { Some(id) };
            button.surrender_focus();
        }
    });
    // No repaint request needed while waiting: every key or click wakes egui.
    changed
}

const KEY_HELP: &str = "Keys: A-Z, 0-9, F1-F24, Numpad0-9, Space, Tab, Enter, Esc, \
Shift, Ctrl, Alt, Win, arrows, Home/End, PageUp/PageDown, Insert/Delete.\n\
Mouse: MouseLeft, MouseRight, MouseMiddle, MouseX1 (back), MouseX2 (forward).\n\
Hotkeys can add modifiers: Ctrl+Shift+F9.";

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: EKey, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn click(button: PointerButton) -> Event {
        Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button,
            pressed: true,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn maps_letters_digits_and_function_keys() {
        assert_eq!(map_key(EKey::A), Some(Key::Char('A')));
        assert_eq!(map_key(EKey::Num5), Some(Key::Char('5')));
        assert_eq!(map_key(EKey::F12), Some(Key::F(12)));
        assert_eq!(map_key(EKey::F24), Some(Key::F(24)));
        assert_eq!(map_key(EKey::F25), None, "the overlay only knows F1-F24");
        assert_eq!(map_key(EKey::Comma), None);
        assert_eq!(map_key(EKey::ShiftRight), Some(Key::Shift));
    }

    #[test]
    fn every_mapped_key_round_trips_through_the_config_parser() {
        for k in EKey::ALL {
            if let Some(mapped) = map_key(*k) {
                assert_eq!(mapped.to_string().parse::<Key>(), Ok(mapped), "{k:?}");
            }
        }
    }

    #[test]
    fn single_binds_first_key_or_side_button() {
        assert_eq!(
            capture(&[key(EKey::Num3, Modifiers::NONE)], BindKind::Single),
            Outcome::Bound("3".into())
        );
        assert_eq!(
            capture(&[key(EKey::ShiftLeft, Modifiers::SHIFT)], BindKind::Single),
            Outcome::Bound("Shift".into())
        );
        assert_eq!(
            capture(&[click(PointerButton::Extra1)], BindKind::Single),
            Outcome::Bound("MouseX1".into())
        );
        assert_eq!(
            capture(&[click(PointerButton::Secondary)], BindKind::Single),
            Outcome::Bound("MouseRight".into())
        );
    }

    #[test]
    fn left_click_and_unknown_keys_keep_waiting() {
        assert_eq!(
            capture(
                &[
                    click(PointerButton::Primary),
                    key(EKey::Comma, Modifiers::NONE)
                ],
                BindKind::Single
            ),
            Outcome::Waiting
        );
    }

    #[test]
    fn escape_cancels() {
        assert_eq!(
            capture(&[key(EKey::Escape, Modifiers::NONE)], BindKind::Hotkey),
            Outcome::Cancelled
        );
    }

    #[test]
    fn hotkey_waits_for_a_non_modifier_and_keeps_modifiers() {
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(
            capture(
                &[
                    key(EKey::ControlLeft, Modifiers::CTRL),
                    key(EKey::ShiftLeft, ctrl_shift),
                    key(EKey::F9, ctrl_shift),
                ],
                BindKind::Hotkey
            ),
            Outcome::Bound("Ctrl+Shift+F9".into())
        );
        assert_eq!(
            capture(&[key(EKey::ShiftLeft, Modifiers::SHIFT)], BindKind::Hotkey),
            Outcome::Waiting
        );
    }

    #[test]
    fn repeats_and_releases_are_ignored() {
        let repeat = Event::Key {
            key: EKey::A,
            physical_key: None,
            pressed: true,
            repeat: true,
            modifiers: Modifiers::NONE,
        };
        let release = Event::Key {
            key: EKey::A,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(
            capture(&[repeat, release], BindKind::Single),
            Outcome::Waiting
        );
    }

    #[test]
    fn validity() {
        assert!(is_valid("MouseRight", BindKind::Single));
        assert!(!is_valid("", BindKind::Single));
        assert!(is_valid("", BindKind::Hotkey));
        assert!(is_valid("Ctrl+F9", BindKind::Hotkey));
        assert!(!is_valid("Ctrl+", BindKind::Hotkey));
    }
}
