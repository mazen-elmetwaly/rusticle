//! Weapon-slot targets and the two switches of the crosshair app ("different
//! crosshair for each weapon slot", "small dot while aiming"). Moved
//! unchanged from the old simple page's rules.

use crate::config::{AimActionKind, AimMode, Binding, Config, GameRule, HIDDEN_PROFILE, Profile};
use crate::presets;

/// What a crosshair pick is for: the main crosshair, or one weapon slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Main,
    /// Weapon slot 1..=5.
    Slot(u8),
    Pickaxe,
}

/// Profile used while aiming when "Small dot while aiming" is on.
pub const AIM_PROFILE: &str = "Micro Dot (ADS)";
const AIM_PRESET: &str = "dot_micro";

impl Target {
    pub const ALL: [Self; 7] = [
        Self::Main,
        Self::Slot(1),
        Self::Slot(2),
        Self::Slot(3),
        Self::Slot(4),
        Self::Slot(5),
        Self::Pickaxe,
    ];

    /// Text on the target's button.
    pub fn label(self) -> String {
        match self {
            Self::Main => "Main".into(),
            Self::Slot(n) => n.to_string(),
            Self::Pickaxe => "Pickaxe".into(),
        }
    }

    /// The key that selects this slot in the game, if it is a slot.
    pub fn key(self) -> Option<&'static str> {
        match self {
            Self::Main => None,
            Self::Slot(n) => ["1", "2", "3", "4", "5"]
                .get(usize::from(n).checked_sub(1)?)
                .copied(),
            Self::Pickaxe => Some("F"),
        }
    }

    /// The profile a pick writes for this target, so editing one target
    /// never changes a profile another one uses.
    pub fn own_name(self) -> String {
        match self {
            Self::Main => "My Crosshair".into(),
            Self::Slot(n) => format!("Slot {n}"),
            Self::Pickaxe => "Pickaxe".into(),
        }
    }

    /// How messages name this target: "Main crosshair", "Slot 1", "Pickaxe".
    pub fn long_label(self) -> String {
        match self {
            Self::Main => "Main crosshair".into(),
            Self::Slot(n) => format!("Slot {n}"),
            Self::Pickaxe => "Pickaxe".into(),
        }
    }
}

impl Config {
    pub(crate) fn fortnite_rule(&self) -> Option<&GameRule> {
        self.game_rules.iter().find(|r| is_fortnite(r))
    }

    /// The Fortnite rule, added (switched off) if there is none.
    fn fortnite_rule_mut(&mut self) -> &mut GameRule {
        let index = match self.game_rules.iter().position(is_fortnite) {
            Some(i) => i,
            None => {
                let mut rule = presets::fortnite_rule(&self.default_profile);
                rule.enabled = false;
                self.game_rules.push(rule);
                self.game_rules.len() - 1
            }
        };
        &mut self.game_rules[index]
    }

    pub(crate) fn fortnite_rule_mut_if_any(&mut self) -> Option<&mut GameRule> {
        self.game_rules.iter_mut().find(|r| is_fortnite(r))
    }

    pub(crate) fn remove_fortnite_rule(&mut self) {
        self.game_rules.retain(|r| !is_fortnite(r));
    }

    /// The name `target` currently points at (`HIDDEN_PROFILE` for hidden).
    pub(crate) fn target_ref(&self, target: Target) -> Option<&str> {
        match target.key() {
            None => Some(self.default_profile.as_str()),
            Some(key) => self
                .fortnite_rule()?
                .bindings
                .iter()
                .find(|b| b.key.eq_ignore_ascii_case(key))
                .map(|b| b.profile.as_str()),
        }
    }

    /// The profile `target` shows, or `None` if it is hidden or unset.
    pub fn target_profile(&self, target: Target) -> Option<&Profile> {
        self.profile(self.target_ref(target)?)
    }

    /// Whether `target` is set to show no crosshair.
    pub fn target_hidden(&self, target: Target) -> bool {
        self.target_ref(target) == Some(HIDDEN_PROFILE)
    }

    /// Stores `shapes` as `target`'s own profile and points `target` at it.
    pub fn set_target_profile(&mut self, target: Target, mut shapes: Profile) {
        let name = target.own_name();
        shapes.name.clone_from(&name);
        match self.profiles.iter_mut().find(|p| p.name == name) {
            Some(existing) => *existing = shapes,
            None => self.profiles.push(shapes),
        }
        self.point_target(target, name);
    }

    /// Makes `target` show no crosshair. The main crosshair can't be hidden
    /// this way (that is the ON/OFF switch).
    pub fn set_target_hidden(&mut self, target: Target) {
        if target.key().is_some() {
            self.point_target(target, HIDDEN_PROFILE.into());
        }
    }

    pub(crate) fn point_target(&mut self, target: Target, profile: String) {
        let Some(key) = target.key() else {
            self.default_profile = profile;
            return;
        };
        let rule = self.fortnite_rule_mut();
        match rule
            .bindings
            .iter_mut()
            .find(|b| b.key.eq_ignore_ascii_case(key))
        {
            Some(b) => b.profile = profile,
            None => rule.bindings.push(Binding {
                key: key.into(),
                profile,
            }),
        }
    }

    /// "Different crosshair for each weapon slot".
    pub fn slots_enabled(&self) -> bool {
        self.fortnite_rule().is_some_and(|r| r.enabled)
    }

    pub fn set_slots_enabled(&mut self, on: bool) {
        self.fortnite_rule_mut().enabled = on;
    }

    /// "Small dot while aiming".
    pub fn aim_dot_enabled(&self) -> bool {
        self.aim_action.enabled
    }

    /// Turning it on makes right-click (held) switch to the small dot,
    /// restoring that profile if it was deleted.
    pub fn set_aim_dot_enabled(&mut self, on: bool) {
        if on {
            if self.profile(AIM_PROFILE).is_none()
                && let Some(preset) = presets::by_id(AIM_PRESET)
            {
                let mut p = preset.profile.clone();
                p.name = AIM_PROFILE.into();
                self.profiles.push(p);
            }
            let aim = &mut self.aim_action;
            aim.action = AimActionKind::Switch;
            aim.mode = AimMode::Hold;
            aim.switch_to = AIM_PROFILE.into();
            if aim.button.is_empty() {
                aim.button = "MouseRight".into();
            }
        }
        self.aim_action.enabled = on;
    }
}

pub(crate) fn is_fortnite(rule: &GameRule) -> bool {
    rule.exes
        .iter()
        .any(|e| e.eq_ignore_ascii_case(presets::FORTNITE_EXE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Color;
    use crate::layers::Shape;
    use crate::look::{self, Look};

    fn dot_radius(p: &Profile) -> Option<u32> {
        p.layers.iter().find_map(|l| match l.shape {
            Shape::Dot { radius } => Some(radius),
            _ => None,
        })
    }

    fn has_cross(p: &Profile) -> bool {
        p.layers.iter().any(|l| matches!(l.shape, Shape::Cross(_)))
    }

    fn green_look(preset: &'static str) -> Profile {
        look::build(&Look {
            color: Some(Color::rgb(0, 0xFF, 0)),
            ..Look::of(preset)
        })
        .unwrap_or_else(|| panic!("{preset}"))
    }

    fn binding<'a>(c: &'a Config, key: &str) -> Option<&'a str> {
        c.game_rules
            .iter()
            .find(|r| r.exes.iter().any(|e| e == presets::FORTNITE_EXE))?
            .bindings
            .iter()
            .find(|b| b.key == key)
            .map(|b| b.profile.as_str())
    }

    #[test]
    fn targets_have_labels_keys_and_names() {
        assert_eq!(Target::ALL.len(), 7);
        assert_eq!(Target::Main.own_name(), "My Crosshair");
        assert_eq!(Target::Slot(3).own_name(), "Slot 3");
        assert_eq!(Target::Slot(3).key(), Some("3"));
        assert_eq!(Target::Pickaxe.key(), Some("F"));
        assert_eq!(Target::Pickaxe.label(), "Pickaxe");
        assert_eq!(Target::Main.key(), None);
    }

    #[test]
    fn main_look_does_not_touch_builtin() {
        let mut c = presets::default_config();
        let before = c.profile(AIM_PROFILE).cloned();
        c.set_target_profile(Target::Main, green_look("cross_static"));
        assert_eq!(c.profile(AIM_PROFILE).cloned(), before);
        assert_eq!(c.default_profile, "My Crosshair");
        let main = c.target_profile(Target::Main).unwrap();
        assert_eq!(main.name, "My Crosshair");
        assert!(has_cross(main));
        c.validate().unwrap();
        // Picking again replaces, it does not add a second profile.
        let n = c.profiles.len();
        c.set_target_profile(Target::Main, green_look("dot_big"));
        assert_eq!(c.profiles.len(), n);
        assert!(dot_radius(c.target_profile(Target::Main).unwrap()).is_some());
    }

    #[test]
    fn editing_slot_four_leaves_slot_five() {
        let mut c = presets::default_config();
        c.set_target_profile(Target::Slot(4), green_look("t_shape"));
        assert_eq!(binding(&c, "4"), Some("Slot 4"));
        assert_eq!(binding(&c, "5"), Some("My Crosshair"));
        assert!(dot_radius(c.target_profile(Target::Slot(5)).unwrap()).is_some());
        c.validate().unwrap();
    }

    #[test]
    fn slots_on_without_rule_adds_it() {
        let mut c = presets::default_config();
        c.game_rules.clear();
        assert!(!c.slots_enabled());
        c.set_slots_enabled(true);
        assert!(c.slots_enabled());
        assert_eq!(binding(&c, "1"), Some("My Crosshair"));
        c.validate().unwrap();
        c.set_slots_enabled(false);
        assert!(!c.slots_enabled());
        assert_eq!(c.game_rules.len(), 1);
    }

    #[test]
    fn slot_target_adds_missing_binding() {
        let mut c = presets::default_config();
        c.game_rules[0].bindings.retain(|b| b.key != "2");
        assert!(c.target_profile(Target::Slot(2)).is_none());
        c.set_target_profile(Target::Slot(2), green_look("button"));
        assert_eq!(binding(&c, "2"), Some("Slot 2"));
        c.validate().unwrap();
    }

    #[test]
    fn pickaxe_none_hides() {
        let mut c = presets::default_config();
        assert!(c.target_hidden(Target::Pickaxe));
        c.set_target_profile(Target::Pickaxe, green_look("dot_classic"));
        assert!(!c.target_hidden(Target::Pickaxe));
        c.set_target_hidden(Target::Pickaxe);
        assert!(c.target_hidden(Target::Pickaxe));
        assert_eq!(binding(&c, "F"), Some(HIDDEN_PROFILE));
        assert!(c.target_profile(Target::Pickaxe).is_none());
        assert!(!c.target_hidden(Target::Main));
        c.validate().unwrap();
    }

    #[test]
    fn aim_on_restores_micro_dot() {
        let mut c = presets::default_config();
        c.profiles.retain(|p| p.name != "Micro Dot (ADS)");
        c.aim_action.action = AimActionKind::Hide;
        c.set_aim_dot_enabled(true);
        assert!(c.aim_dot_enabled());
        assert_eq!(c.aim_action.action, AimActionKind::Switch);
        assert!(c.profile("Micro Dot (ADS)").is_some());
        c.validate().unwrap();
        c.set_aim_dot_enabled(false);
        assert!(!c.aim_dot_enabled());
    }

    #[test]
    fn new_config_has_slots_and_aim_off() {
        let c = presets::default_config();
        assert!(!c.slots_enabled());
        assert!(!c.aim_dot_enabled());
        assert!(c.show_crosshair);
    }

    #[test]
    fn old_file_without_show_crosshair_loads_as_true() {
        let mut c = presets::default_config();
        c.show_crosshair = false;
        let text = c.to_toml().unwrap();
        assert!(text.contains("show_crosshair = false"));
        let old = text.replace("show_crosshair = false\n", "");
        assert!(Config::from_toml(&old).unwrap().show_crosshair);
    }
}
