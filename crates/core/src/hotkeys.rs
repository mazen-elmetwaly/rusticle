//! Global hotkey matching (PLAN.md §4.5). Pure: the app feeds it key
//! events from the passive low-level hooks and gets actions back.

use crate::config::Hotkeys;
use crate::keys::{Hotkey, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    ToggleVisible,
    NextProfile,
    OpenSettings,
}

/// Matches key events against the configured hotkeys.
#[derive(Debug, Clone, Default)]
pub struct HotkeyMatcher {
    bindings: Vec<(Hotkey, HotkeyAction)>,
    held: Vec<Key>,
}

impl HotkeyMatcher {
    /// Builds a matcher. Empty or unparseable entries are left unbound
    /// (the config validator reports unparseable ones).
    pub fn new(hotkeys: &Hotkeys) -> Self {
        let bindings = [
            (&hotkeys.toggle_visible, HotkeyAction::ToggleVisible),
            (&hotkeys.next_profile, HotkeyAction::NextProfile),
            (&hotkeys.open_settings, HotkeyAction::OpenSettings),
        ]
        .into_iter()
        .filter_map(|(text, action)| Some((text.parse::<Hotkey>().ok()?, action)))
        .collect();
        Self {
            bindings,
            held: Vec::new(),
        }
    }

    /// Feeds one key event; returns the action to run on a fresh key-down.
    /// Auto-repeat key-downs never fire. Extra held modifiers are allowed;
    /// when several bindings match, the one with the most modifiers wins.
    pub fn on_key(&mut self, key: Key, down: bool) -> Option<HotkeyAction> {
        if !down {
            self.held.retain(|&k| k != key);
            return None;
        }
        if self.held.contains(&key) {
            return None; // auto-repeat
        }
        self.held.push(key);
        let held = |k: Key| self.held.contains(&k);
        self.bindings
            .iter()
            .filter(|(h, _)| {
                h.key == key
                    && (!h.ctrl || held(Key::Ctrl))
                    && (!h.alt || held(Key::Alt))
                    && (!h.shift || held(Key::Shift))
                    && (!h.win || held(Key::Win))
            })
            .max_by_key(|(h, _)| {
                [h.ctrl, h.alt, h.shift, h.win]
                    .iter()
                    .filter(|&&b| b)
                    .count()
            })
            .map(|&(_, action)| action)
    }

    /// Forgets held keys, e.g. after the hooks were reinstalled and some
    /// key-ups may have been missed.
    pub fn reset(&mut self) {
        self.held.clear();
    }

    /// True when any hotkey uses a mouse button, so the mouse hook is needed.
    pub fn needs_mouse(&self) -> bool {
        self.bindings
            .iter()
            .any(|(h, _)| matches!(h.key, Key::Mouse(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::MouseButton;

    fn hotkeys(toggle: &str, next: &str, settings: &str) -> Hotkeys {
        Hotkeys {
            toggle_visible: toggle.into(),
            next_profile: next.into(),
            open_settings: settings.into(),
        }
    }

    #[test]
    fn default_hotkeys_fire_once_per_press() {
        let mut m = HotkeyMatcher::new(&Hotkeys::default());
        assert_eq!(m.on_key(Key::F(8), true), Some(HotkeyAction::ToggleVisible));
        assert_eq!(m.on_key(Key::F(8), true), None, "auto-repeat");
        assert_eq!(m.on_key(Key::F(8), false), None);
        assert_eq!(m.on_key(Key::F(8), true), Some(HotkeyAction::ToggleVisible));
        assert_eq!(m.on_key(Key::F(9), true), Some(HotkeyAction::NextProfile));
        assert_eq!(m.on_key(Key::F(10), true), Some(HotkeyAction::OpenSettings));
        assert_eq!(m.on_key(Key::Char('1'), true), None);
    }

    #[test]
    fn modifiers_must_be_held() {
        let mut m = HotkeyMatcher::new(&hotkeys("Ctrl+F8", "", ""));
        assert_eq!(m.on_key(Key::F(8), true), None);
        m.on_key(Key::F(8), false);
        m.on_key(Key::Ctrl, true);
        assert_eq!(m.on_key(Key::F(8), true), Some(HotkeyAction::ToggleVisible));
        m.on_key(Key::F(8), false);
        m.on_key(Key::Ctrl, false);
        assert_eq!(m.on_key(Key::F(8), true), None, "ctrl released");
    }

    #[test]
    fn extra_modifiers_are_allowed() {
        // Holding Shift to sprint must not block the hotkey.
        let mut m = HotkeyMatcher::new(&Hotkeys::default());
        m.on_key(Key::Shift, true);
        assert_eq!(m.on_key(Key::F(8), true), Some(HotkeyAction::ToggleVisible));
    }

    #[test]
    fn most_specific_binding_wins() {
        let mut m = HotkeyMatcher::new(&hotkeys("F8", "Ctrl+F8", ""));
        m.on_key(Key::Ctrl, true);
        assert_eq!(m.on_key(Key::F(8), true), Some(HotkeyAction::NextProfile));
    }

    #[test]
    fn empty_and_invalid_entries_are_unbound() {
        let mut m = HotkeyMatcher::new(&hotkeys("", "Nope", "F10"));
        assert_eq!(m.on_key(Key::F(8), true), None);
        assert_eq!(m.on_key(Key::F(10), true), Some(HotkeyAction::OpenSettings));
    }

    #[test]
    fn mouse_hotkeys_work_and_need_the_mouse_hook() {
        assert!(!HotkeyMatcher::new(&Hotkeys::default()).needs_mouse());
        let mut m = HotkeyMatcher::new(&hotkeys("Mouse5", "", ""));
        assert!(m.needs_mouse());
        assert_eq!(
            m.on_key(Key::Mouse(MouseButton::X2), true),
            Some(HotkeyAction::ToggleVisible)
        );
    }
}
