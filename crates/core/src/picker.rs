//! Choosing a crosshair for a target: clicking a tile previews it live,
//! "Use this crosshair" keeps it, "Cancel" (or closing the window) puts back
//! exactly what was there before.

use crate::config::{Config, HIDDEN_PROFILE, Profile};
use crate::edit::EditError;
use crate::look::{self, Look};
use crate::slots::Target;

/// An open pick for one target. Holds what to put back on cancel.
#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    target: Target,
    /// What the target pointed at (a profile name or `HIDDEN_PROFILE`).
    pointer: Option<String>,
    /// The target's own profile ("Slot 1", "My Crosshair", ...) before, if
    /// it had one.
    own: Option<Profile>,
    /// Whether the Fortnite rule existed (a slot pick may add it).
    had_rule: bool,
    /// Kept on every preview, so a pick never moves the crosshair.
    offset: [i32; 2],
}

impl Picker {
    pub fn start(config: &Config, target: Target) -> Self {
        Self {
            target,
            pointer: config.target_ref(target).map(str::to_owned),
            own: config.profile(&target.own_name()).cloned(),
            had_rule: config.fortnite_rule().is_some(),
            offset: config.target_profile(target).map_or([0, 0], |p| p.offset),
        }
    }

    pub fn target(&self) -> Target {
        self.target
    }

    /// Shows `look` on the target right away (the overlay follows the saved
    /// config).
    pub fn preview(&self, config: &mut Config, look: &Look) {
        if let Some(mut p) = look::build(look) {
            p.offset = self.offset;
            p.saved = false;
            config.set_target_profile(self.target, p);
        }
    }

    /// Shows a whole profile (a Saved crosshair) on the target right away,
    /// keeping the target's offset.
    pub fn preview_profile(&self, config: &mut Config, profile: &Profile) {
        let mut p = profile.clone();
        p.offset = self.offset;
        p.saved = false;
        config.set_target_profile(self.target, p);
    }

    /// Deletes a Saved crosshair while this pick is open. Refused, like
    /// `Config::delete_saved`, for the crosshair Cancel would put back.
    pub fn delete_saved(&self, config: &mut Config, index: usize) -> Result<(), EditError> {
        let name = config
            .profiles
            .get(index)
            .ok_or(EditError::NoSuchProfile)?
            .name
            .as_str();
        if self.pointer.as_deref() == Some(name) {
            return Err(EditError::InUse(vec![self.target.long_label()]));
        }
        config.delete_saved(index)
    }

    /// Keeps the last preview.
    pub fn commit(self, _config: &mut Config) {}

    /// Puts the target back exactly as it was when the pick started.
    /// If what it pointed at is gone, the preview stays, so the config
    /// never points at a missing profile.
    pub fn cancel(self, config: &mut Config) {
        let name = self.target.own_name();
        if let Some(p) = self.pointer.as_deref()
            && p != HIDDEN_PROFILE
            && p != name
            && config.profile(p).is_none()
        {
            return;
        }
        let index = config.profiles.iter().position(|p| p.name == name);
        match (self.own, index) {
            (Some(own), Some(i)) => config.profiles[i] = own,
            (Some(own), None) => config.profiles.push(own),
            (None, Some(i)) => {
                config.profiles.remove(i);
            }
            (None, None) => {}
        }
        match (self.pointer, self.target.key()) {
            (Some(pointer), _) => config.point_target(self.target, pointer),
            (None, Some(key)) if self.had_rule => {
                if let Some(rule) = config.fortnite_rule_mut_if_any() {
                    rule.bindings.retain(|b| !b.key.eq_ignore_ascii_case(key));
                }
            }
            (None, Some(_)) => config.remove_fortnite_rule(),
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Color, HIDDEN_PROFILE};
    use crate::edit::EditError;
    use crate::look::{self, Look};
    use crate::presets;

    fn look(id: &'static str) -> Look {
        Look::of(id)
    }

    #[test]
    fn preview_profile_shows_a_saved_crosshair_and_cancel_restores() {
        let mut c = presets::default_config();
        c.default_profile = "My Crosshair".into();
        if let Some(p) = c.profiles.iter_mut().find(|p| p.name == "My Crosshair") {
            p.offset = [5, -7];
        }
        let mut saved = look::build(&look("locked_chevron")).unwrap_or_else(|| panic!("builds"));
        saved.name = "Locked Chevron".into();
        saved.saved = true;
        saved.offset = [0, 0];
        c.profiles.push(saved.clone());
        let before = c.clone();
        let picker = Picker::start(&c, Target::Main);
        picker.preview_profile(&mut c, &saved);
        let shown = c
            .target_profile(Target::Main)
            .unwrap_or_else(|| panic!("main"));
        assert_eq!(shown.layers, saved.layers);
        assert_eq!(shown.offset, [5, -7], "keeps the target's offset");
        assert!(!shown.saved, "the copy is not a Saved crosshair");
        assert!(
            c.profiles.iter().any(|p| p == &saved),
            "the Saved one is untouched"
        );
        picker.cancel(&mut c);
        assert_eq!(c, before);
    }

    #[test]
    fn preview_changes_active_profile() {
        let mut c = presets::default_config();
        let picker = Picker::start(&c, Target::Main);
        picker.preview(&mut c, &look("locked_chevron"));
        let active = c
            .target_profile(Target::Main)
            .unwrap_or_else(|| panic!("main"));
        assert_eq!(active.name, "My Crosshair");
        let want = look::build(&look("locked_chevron")).unwrap_or_else(|| panic!("build"));
        assert_eq!(active.layers, want.layers);
        c.validate().unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn cancel_restores_exact_original() {
        let mut c = presets::default_config();
        c.profiles[0].offset = [4, -2];
        let before = c.clone();
        let picker = Picker::start(&c, Target::Main);
        picker.preview(&mut c, &look("dot_big"));
        picker.preview(&mut c, &look("t_shape"));
        picker.cancel(&mut c);
        assert_eq!(c, before);
    }

    #[test]
    fn picker_close_restores() {
        // Closing the window mid-preview is a cancel, also for a slot that
        // pointed at a shared profile and had no profile of its own yet.
        let mut c = presets::default_config();
        let before = c.clone();
        let picker = Picker::start(&c, Target::Slot(2));
        picker.preview(&mut c, &look("button"));
        assert!(c.profile("Slot 2").is_some());
        picker.cancel(&mut c);
        assert_eq!(c, before);
        assert!(c.profile("Slot 2").is_none());
    }

    #[test]
    fn cancel_restores_a_hidden_slot() {
        let mut c = presets::default_config();
        assert!(c.target_hidden(Target::Pickaxe));
        let before = c.clone();
        let picker = Picker::start(&c, Target::Pickaxe);
        picker.preview(&mut c, &look("dot_classic"));
        assert!(!c.target_hidden(Target::Pickaxe));
        picker.cancel(&mut c);
        assert_eq!(c, before);
    }

    #[test]
    fn commit_keeps_preview() {
        let mut c = presets::default_config();
        let picker = Picker::start(&c, Target::Main);
        let pink = Look {
            color: Some(Color::rgb(0xFF, 0, 0xFF)),
            ..look("cross_static")
        };
        picker.preview(&mut c, &pink);
        let previewed = c.clone();
        picker.commit(&mut c);
        assert_eq!(c, previewed);
    }

    #[test]
    fn preview_keeps_the_targets_offset() {
        let mut c = presets::default_config();
        c.profiles[0].offset = [7, 3];
        let picker = Picker::start(&c, Target::Main);
        picker.preview(&mut c, &look("dot_big"));
        let main = c
            .target_profile(Target::Main)
            .unwrap_or_else(|| panic!("main"));
        assert_eq!(main.offset, [7, 3]);
    }

    #[test]
    fn slot_target_points_binding() {
        let mut c = presets::default_config();
        let picker = Picker::start(&c, Target::Slot(3));
        picker.preview(&mut c, &look("cross_thin"));
        picker.commit(&mut c);
        let rule = c.fortnite_rule().unwrap_or_else(|| panic!("rule"));
        let b = rule
            .bindings
            .iter()
            .find(|b| b.key == "3")
            .unwrap_or_else(|| panic!("binding"));
        assert_eq!(b.profile, "Slot 3");
        assert_ne!(b.profile, HIDDEN_PROFILE);
        c.validate().unwrap_or_else(|e| panic!("{e}"));
    }

    fn migrated_main() -> (Config, usize) {
        let mut c = presets::default_config();
        let mut mine = look::build(&look("locked_chevron")).unwrap_or_else(|| panic!("builds"));
        mine.name = "Mine".into();
        mine.saved = true;
        c.profiles.push(mine);
        c.default_profile = "Mine".into();
        let i = c.profiles.len() - 1;
        (c, i)
    }

    #[test]
    fn deleting_the_crosshair_a_pick_puts_back_is_refused() {
        let (mut c, mine) = migrated_main();
        let picker = Picker::start(&c, Target::Main);
        picker.preview(&mut c, &look("dot_classic"));
        let before = c.clone();
        let err = picker.delete_saved(&mut c, mine);
        assert!(
            matches!(&err, Err(EditError::InUse(u)) if u == &["Main crosshair".to_owned()]),
            "{err:?}"
        );
        assert_eq!(c, before, "nothing changed");
        picker.cancel(&mut c);
        c.validate().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(c.default_profile, "Mine");
    }

    #[test]
    fn deleting_an_unrelated_saved_crosshair_during_a_pick_works() {
        let (mut c, _) = migrated_main();
        let mut other = look::build(&look("dot_big")).unwrap_or_else(|| panic!("builds"));
        other.name = "Other".into();
        other.saved = true;
        c.profiles.push(other);
        let picker = Picker::start(&c, Target::Main);
        picker.preview(&mut c, &look("dot_classic"));
        let i = c.profiles.len() - 1;
        assert_eq!(picker.delete_saved(&mut c, i), Ok(()));
        assert!(c.profile("Other").is_none());
        picker.cancel(&mut c);
        c.validate().unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn cancel_keeps_the_preview_if_what_it_would_put_back_is_gone() {
        let (mut c, mine) = migrated_main();
        let picker = Picker::start(&c, Target::Main);
        picker.preview(&mut c, &look("dot_classic"));
        // Bypasses the guard, as a safety net for any other path.
        c.profiles.remove(mine);
        let shown = c.target_profile(Target::Main).cloned();
        picker.cancel(&mut c);
        c.validate().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(c.target_profile(Target::Main).cloned(), shown);
    }
}
