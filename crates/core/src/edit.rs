//! Profile list edits used by the settings window (PLAN.md §4.2): add,
//! rename, duplicate, delete and reorder, keeping every reference to a
//! profile (default profile, aim action, key bindings) valid.

use crate::config::{AimActionKind, Config, HIDDEN_PROFILE, Profile};
use crate::look::{self, Look};
use crate::slots::Target;

/// Longest profile name, in characters.
pub const MAX_NAME_CHARS: usize = 64;
/// Name for a profile added without one.
const NEW_PROFILE: &str = "New profile";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("the name must not be empty")]
    EmptyName,
    #[error("the name is too long (at most {MAX_NAME_CHARS} characters)")]
    NameTooLong,
    #[error("{HIDDEN_PROFILE:?} is a reserved name")]
    ReservedName,
    #[error("a profile named {0:?} already exists")]
    NameTaken(String),
    #[error("the last profile can't be deleted")]
    LastProfile,
    #[error("no such profile")]
    NoSuchProfile,
    #[error("this crosshair is in use: {}", .0.join(", "))]
    InUse(Vec<String>),
    #[error("only Saved crosshairs can be deleted here")]
    NotSaved,
}

impl Config {
    /// `base` if no profile uses it, otherwise `base (2)`, `base (3)`, ...
    pub fn unique_profile_name(&self, base: &str) -> String {
        if self.profile(base).is_none() {
            return base.to_owned();
        }
        (2..)
            .map(|n| format!("{base} ({n})"))
            .find(|name| self.profile(name).is_none())
            .unwrap_or_default()
    }

    /// Appends `profile` (renamed if its name is taken or empty) and returns
    /// its index.
    pub fn add_profile(&mut self, mut profile: Profile) -> usize {
        let trimmed = profile.name.trim();
        let base = if trimmed.is_empty() || trimmed == HIDDEN_PROFILE {
            NEW_PROFILE
        } else {
            trimmed
        };
        profile.name = self.unique_profile_name(base);
        self.profiles.push(profile);
        self.profiles.len() - 1
    }

    /// Inserts a copy named `<name> (copy)` right after `index`.
    pub fn duplicate_profile(&mut self, index: usize) -> Option<usize> {
        let mut copy = self.profiles.get(index)?.clone();
        copy.name = self.unique_profile_name(&format!("{} (copy)", copy.name));
        self.profiles.insert(index + 1, copy);
        Some(index + 1)
    }

    /// Renames a profile and every reference to it.
    pub fn rename_profile(&mut self, index: usize, new_name: &str) -> Result<(), EditError> {
        let new_name = new_name.trim();
        let old = self
            .profiles
            .get(index)
            .ok_or(EditError::NoSuchProfile)?
            .name
            .clone();
        if new_name == old {
            return Ok(());
        }
        if new_name.is_empty() {
            return Err(EditError::EmptyName);
        }
        if new_name.chars().count() > MAX_NAME_CHARS {
            return Err(EditError::NameTooLong);
        }
        if new_name == HIDDEN_PROFILE {
            return Err(EditError::ReservedName);
        }
        if self.profile(new_name).is_some() {
            return Err(EditError::NameTaken(new_name.to_owned()));
        }
        self.repoint(&old, new_name);
        if let Some(p) = self.profiles.get_mut(index) {
            p.name = new_name.to_owned();
        }
        Ok(())
    }

    /// Deletes a profile. References to it move to the default profile; if
    /// the default itself is deleted, the first remaining profile becomes the
    /// default.
    pub fn delete_profile(&mut self, index: usize) -> Result<(), EditError> {
        if index >= self.profiles.len() {
            return Err(EditError::NoSuchProfile);
        }
        if self.profiles.len() == 1 {
            return Err(EditError::LastProfile);
        }
        let removed = self.profiles.remove(index).name;
        if self.default_profile == removed || self.profile(&self.default_profile).is_none() {
            self.default_profile = self.profiles[0].name.clone();
        }
        let fallback = self.default_profile.clone();
        self.repoint(&removed, &fallback);
        Ok(())
    }

    /// Moves a profile to a new position (clamped to the list).
    pub fn move_profile(&mut self, from: usize, to: usize) {
        if from >= self.profiles.len() {
            return;
        }
        let p = self.profiles.remove(from);
        let to = to.min(self.profiles.len());
        self.profiles.insert(to, p);
    }

    /// Human-readable list of the places that use a profile, for the delete
    /// confirmation.
    pub fn profile_uses(&self, name: &str) -> Vec<String> {
        let mut uses = Vec::new();
        if self.default_profile == name {
            uses.push("default profile".to_owned());
        }
        if self.aim_action.action == AimActionKind::Switch && self.aim_action.switch_to == name {
            uses.push("aim action".to_owned());
        }
        for rule in &self.game_rules {
            for b in rule.bindings.iter().filter(|b| b.profile == name) {
                uses.push(format!("{}: key {}", rule.name, b.key));
            }
        }
        uses
    }

    /// Adds a copy of the active crosshair to Saved, named `look_name` (or
    /// `look_name (2)`, ...), and returns its index.
    pub fn save_current(&mut self, look_name: &str) -> usize {
        let mut copy = self
            .profile(&self.default_profile)
            .cloned()
            .unwrap_or_default();
        copy.saved = true;
        copy.name = look_name.to_owned();
        self.add_profile(copy)
    }

    /// Adds `look` to Saved (named after its preset), unless an equal saved
    /// crosshair is already there; returns its index. `None` for an unknown
    /// preset.
    pub fn save_look(&mut self, look: &Look) -> Option<usize> {
        if let Some(i) = self.saved_look(look) {
            return Some(i);
        }
        let mut p = look::build(look)?;
        p.saved = true;
        Some(self.add_profile(p))
    }

    /// The index of a saved crosshair that is exactly `look`, if any.
    pub fn saved_look(&self, look: &Look) -> Option<usize> {
        let built = look::build(look)?;
        self.profiles
            .iter()
            .position(|p| p.saved && p.antialias == built.antialias && p.layers == built.layers)
    }

    /// The Saved crosshairs, in list order.
    pub fn saved(&self) -> impl Iterator<Item = &Profile> {
        self.profiles.iter().filter(|p| p.saved)
    }

    /// Deletes a Saved crosshair. Refused, changing nothing, while anything
    /// uses it (the error lists what, in the app's words).
    pub fn delete_saved(&mut self, index: usize) -> Result<(), EditError> {
        let p = self.profiles.get(index).ok_or(EditError::NoSuchProfile)?;
        if !p.saved {
            return Err(EditError::NotSaved);
        }
        let uses = self.saved_uses(&p.name);
        if !uses.is_empty() {
            return Err(EditError::InUse(uses));
        }
        self.profiles.remove(index);
        Ok(())
    }

    /// What uses the profile `name`, as the crosshair app names it: "Main
    /// crosshair", "Slot 1", "Pickaxe", "Aiming dot", or "<game>: key <k>".
    fn saved_uses(&self, name: &str) -> Vec<String> {
        let mut uses: Vec<String> = Target::ALL
            .into_iter()
            .filter(|&t| self.target_ref(t) == Some(name))
            .map(|t| match t {
                Target::Main => "Main crosshair".to_owned(),
                Target::Slot(n) => format!("Slot {n}"),
                Target::Pickaxe => "Pickaxe".to_owned(),
            })
            .collect();
        if self.aim_action.action == AimActionKind::Switch && self.aim_action.switch_to == name {
            uses.push("Aiming dot".to_owned());
        }
        // The Fortnite rule's keys are already listed as slots above.
        let first_fortnite = self.game_rules.iter().position(crate::slots::is_fortnite);
        for (_, rule) in self
            .game_rules
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != first_fortnite)
        {
            for b in rule.bindings.iter().filter(|b| b.profile == name) {
                uses.push(format!("{}: key {}", rule.name, b.key));
            }
        }
        uses
    }

    /// Points every reference to `old` at `new`.
    fn repoint(&mut self, old: &str, new: &str) {
        if self.default_profile == old {
            self.default_profile = new.to_owned();
        }
        if self.aim_action.switch_to == old {
            self.aim_action.switch_to = new.to_owned();
        }
        for b in self
            .game_rules
            .iter_mut()
            .flat_map(|r| r.bindings.iter_mut())
            .filter(|b| b.profile == old)
        {
            b.profile = new.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Binding;

    fn names(c: &Config) -> Vec<&str> {
        c.profiles.iter().map(|p| p.name.as_str()).collect()
    }

    fn index(c: &Config, name: &str) -> usize {
        c.profiles
            .iter()
            .position(|p| p.name == name)
            .expect("profile exists")
    }

    #[test]
    fn unique_name_appends_a_counter() {
        let mut c = crate::legacy::migrate::old_default_config();
        assert_eq!(c.unique_profile_name("Fresh"), "Fresh");
        assert_eq!(c.unique_profile_name("Classic Dot"), "Classic Dot (2)");
        let p = Profile {
            name: "Classic Dot (2)".into(),
            ..c.profiles[0].clone()
        };
        c.profiles.push(p);
        assert_eq!(c.unique_profile_name("Classic Dot"), "Classic Dot (3)");
    }

    #[test]
    fn add_renames_clashes_and_empty_names() {
        let mut c = crate::legacy::migrate::old_default_config();
        let n = c.profiles.len();
        let i = c.add_profile(c.profiles[0].clone());
        assert_eq!(i, n);
        assert_eq!(c.profiles[i].name, "Classic Dot (2)");
        let j = c.add_profile(Profile::default());
        assert_eq!(c.profiles[j].name, "New profile");
        c.validate().expect("still valid");
    }

    #[test]
    fn duplicate_inserts_after_the_original() {
        let mut c = crate::legacy::migrate::old_default_config();
        let i = c.duplicate_profile(1).expect("exists");
        assert_eq!(i, 2);
        assert_eq!(c.profiles[2].name, "Big Dot (copy)");
        assert_eq!(c.profiles[2].layers, c.profiles[1].layers);
        assert_eq!(c.duplicate_profile(999), None);
        c.validate().expect("still valid");
    }

    #[test]
    fn rename_updates_every_reference() {
        let mut c = crate::legacy::migrate::old_default_config();
        c.aim_action.switch_to = "Shotgun Ring".into();
        c.default_profile = "Shotgun Ring".into();
        let i = index(&c, "Shotgun Ring");
        c.rename_profile(i, "  Pump  ").expect("rename");
        assert_eq!(c.profiles[i].name, "Pump");
        assert_eq!(c.default_profile, "Pump");
        assert_eq!(c.aim_action.switch_to, "Pump");
        assert_eq!(c.game_rules[0].bindings[0].profile, "Pump");
        c.validate().expect("still valid");
    }

    #[test]
    fn rename_to_same_name_is_a_no_op() {
        let mut c = crate::legacy::migrate::old_default_config();
        c.rename_profile(0, "Classic Dot")
            .expect("same name is fine");
        assert_eq!(c, crate::legacy::migrate::old_default_config());
    }

    #[test]
    fn rename_rejects_bad_names() {
        let mut c = crate::legacy::migrate::old_default_config();
        assert_eq!(c.rename_profile(0, "  "), Err(EditError::EmptyName));
        assert_eq!(
            c.rename_profile(0, HIDDEN_PROFILE),
            Err(EditError::ReservedName)
        );
        assert_eq!(
            c.rename_profile(0, "Big Dot"),
            Err(EditError::NameTaken("Big Dot".into()))
        );
        assert_eq!(
            c.rename_profile(0, &"x".repeat(MAX_NAME_CHARS + 1)),
            Err(EditError::NameTooLong)
        );
        assert_eq!(c.rename_profile(999, "Ok"), Err(EditError::NoSuchProfile));
        assert_eq!(c, crate::legacy::migrate::old_default_config());
    }

    #[test]
    fn delete_moves_references_to_the_default() {
        let mut c = crate::legacy::migrate::old_default_config();
        let i = index(&c, "Shotgun Ring");
        c.aim_action.switch_to = "Shotgun Ring".into();
        c.delete_profile(i).expect("delete");
        assert!(c.profile("Shotgun Ring").is_none());
        assert_eq!(c.aim_action.switch_to, "Classic Dot");
        assert_eq!(c.game_rules[0].bindings[0].profile, "Classic Dot");
        c.validate().expect("still valid");
    }

    #[test]
    fn deleting_the_default_picks_the_first_remaining() {
        let mut c = crate::legacy::migrate::old_default_config();
        c.delete_profile(0).expect("delete default");
        assert_eq!(c.default_profile, "Big Dot");
        assert_eq!(c.game_rules[0].bindings[3].profile, "Big Dot");
        c.validate().expect("still valid");
    }

    #[test]
    fn hidden_bindings_are_untouched_by_delete() {
        let mut c = crate::legacy::migrate::old_default_config();
        c.delete_profile(0).expect("delete");
        let f = c.game_rules[0]
            .bindings
            .iter()
            .find(|b| b.key == "F")
            .expect("F binding");
        assert_eq!(f.profile, HIDDEN_PROFILE);
    }

    #[test]
    fn last_profile_cannot_be_deleted() {
        let mut c = crate::legacy::migrate::old_default_config();
        while c.profiles.len() > 1 {
            c.delete_profile(0).expect("delete");
        }
        assert_eq!(c.delete_profile(0), Err(EditError::LastProfile));
        assert_eq!(c.delete_profile(5), Err(EditError::NoSuchProfile));
        c.validate().expect("still valid");
    }

    #[test]
    fn move_reorders_and_clamps() {
        let mut c = crate::legacy::migrate::old_default_config();
        c.move_profile(0, 2);
        assert_eq!(
            &names(&c)[..3],
            ["Big Dot", "Micro Dot (ADS)", "Classic Dot"]
        );
        c.move_profile(2, 0);
        assert_eq!(
            &names(&c)[..3],
            ["Classic Dot", "Big Dot", "Micro Dot (ADS)"]
        );
        let last = c.profiles.len() - 1;
        c.move_profile(0, 999);
        assert_eq!(c.profiles[last].name, "Classic Dot");
        c.move_profile(999, 0);
        assert_eq!(
            c.profiles[last].name, "Classic Dot",
            "bad source is ignored"
        );
    }

    #[test]
    fn uses_lists_default_aim_and_bindings() {
        let mut c = crate::legacy::migrate::old_default_config();
        c.aim_action.action = AimActionKind::Switch;
        c.aim_action.switch_to = "Classic Dot".into();
        c.game_rules[0].bindings.push(Binding {
            key: "6".into(),
            profile: "Big Dot".into(),
        });
        let uses = c.profile_uses("Classic Dot");
        assert_eq!(
            uses,
            [
                "default profile",
                "aim action",
                "Fortnite: key 4",
                "Fortnite: key 5"
            ]
        );
        assert!(c.profile_uses("Square").is_empty());
    }

    // ---- Saved crosshairs ----

    fn fresh() -> Config {
        crate::presets::default_config()
    }

    #[test]
    fn save_look_adds_the_shown_version_once() {
        use crate::look::{Look, Size};
        let mut c = fresh();
        let look = Look {
            color: Some(crate::config::Color::rgb(0xFF, 0x30, 0x30)),
            size: Size::Big,
            ..Look::of("locked_chevron")
        };
        assert_eq!(c.saved_look(&look), None);
        let i = c.save_look(&look).unwrap_or_else(|| panic!("known preset"));
        let p = &c.profiles[i];
        assert!(p.saved);
        assert_eq!(p.name, "Locked Chevron");
        let built = crate::look::build(&look).unwrap_or_else(|| panic!("builds"));
        assert_eq!(p.layers, built.layers);
        assert_eq!(c.saved_look(&look), Some(i));
        // Saving the same look again finds the first copy.
        assert_eq!(c.save_look(&look), Some(i));
        assert_eq!(c.saved().count(), 1);
        // Another colour is another saved crosshair.
        let other = Look {
            color: None,
            ..look
        };
        assert_eq!(c.saved_look(&other), None);
        let j = c
            .save_look(&other)
            .unwrap_or_else(|| panic!("known preset"));
        assert_eq!(c.profiles[j].name, "Locked Chevron (2)");
        c.validate().unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn save_look_of_unknown_preset_does_nothing() {
        let mut c = fresh();
        let n = c.profiles.len();
        assert_eq!(c.save_look(&crate::look::Look::of("no_such_preset")), None);
        assert_eq!(c.profiles.len(), n);
    }

    #[test]
    fn saved_look_ignores_profiles_that_are_not_saved() {
        let mut c = fresh();
        let look = crate::look::Look::of("dot_classic");
        let mut p = crate::look::build(&look).unwrap_or_else(|| panic!("builds"));
        p.name = "Not saved".into();
        c.add_profile(p);
        assert_eq!(c.saved_look(&look), None);
    }

    #[test]
    fn saving_twice_gets_unique_names() {
        let mut c = fresh();
        let a = c.save_current("Locked Chevron");
        let b = c.save_current("Locked Chevron");
        assert_eq!(c.profiles[a].name, "Locked Chevron");
        assert_eq!(c.profiles[b].name, "Locked Chevron (2)");
        assert!(c.profiles[a].saved && c.profiles[b].saved);
        let active = c.profile(&c.default_profile).map(|p| p.layers.clone());
        assert_eq!(Some(c.profiles[b].layers.clone()), active);
        c.validate().unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn saved_lists_only_saved() {
        let mut c = fresh();
        assert_eq!(c.saved().count(), 0);
        c.save_current("Mine");
        let saved: Vec<_> = c.saved().map(|p| p.name.as_str()).collect();
        assert_eq!(saved, ["Mine"]);
    }

    #[test]
    fn delete_saved_in_use_is_refused() {
        let mut c = fresh();
        let i = c.save_current("Mine");
        let p = c.profiles[i].clone();
        c.set_target_profile(Target::Slot(1), p);
        // set_target_profile stores a copy named "Slot 1"; point slot 1 at
        // the Saved one itself, as a hand-edited config may do.
        c.point_target(Target::Slot(1), "Mine".into());
        c.aim_action.switch_to = "Mine".into();
        let before = c.clone();
        match c.delete_saved(i) {
            Err(EditError::InUse(uses)) => {
                assert!(uses.contains(&"Slot 1".to_owned()), "{uses:?}");
                assert!(uses.contains(&"Aiming dot".to_owned()), "{uses:?}");
            }
            other => panic!("expected InUse, got {other:?}"),
        }
        assert_eq!(c, before, "nothing changed");
        let msg = EditError::InUse(vec!["Slot 1".into(), "Pickaxe".into()]).to_string();
        assert!(msg.contains("Slot 1, Pickaxe"), "{msg}");
    }

    #[test]
    fn delete_saved_removes_an_unused_one() {
        let mut c = fresh();
        let i = c.save_current("Mine");
        c.delete_saved(i).unwrap_or_else(|e| panic!("{e}"));
        assert!(c.profile("Mine").is_none());
        c.validate().unwrap_or_else(|e| panic!("{e}"));
    }

    #[test]
    fn active_profile_is_never_deleted() {
        let mut c = fresh();
        let main = index(&c, "My Crosshair");
        c.profiles[main].saved = true;
        match c.delete_saved(main) {
            Err(EditError::InUse(uses)) => assert_eq!(uses[0], "Main crosshair"),
            other => panic!("expected InUse, got {other:?}"),
        }
        assert!(c.profile("My Crosshair").is_some());
    }

    #[test]
    fn delete_saved_refuses_a_profile_that_is_not_saved() {
        let mut c = fresh();
        let aim = index(&c, crate::slots::AIM_PROFILE);
        c.aim_action.switch_to = "My Crosshair".into();
        assert_eq!(c.delete_saved(aim), Err(EditError::NotSaved));
        assert_eq!(c.delete_saved(99), Err(EditError::NoSuchProfile));
    }
}
