//! The simple settings page (one screen for everyone): a crosshair is a
//! built-in preset in one of a few bright colours and three sizes. The page
//! edits a handful of fixed "targets" (the main crosshair and the weapon
//! slots) and two switches. All of its rules live here; the app only draws.

use crate::config::{
    AimActionKind, AimMode, Binding, Color, Config, GameRule, HIDDEN_PROFILE, Profile,
};
use crate::layers::{Layer, Shape};
use crate::presets;

/// How big the crosshair is. Medium is the preset as designed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    Small,
    Medium,
    Big,
}

impl Size {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Big];

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Big => "Big",
        }
    }

    fn factor(self) -> f32 {
        match self {
            Self::Small => 0.6,
            Self::Medium => 1.0,
            Self::Big => 1.6,
        }
    }
}

/// The colours offered on the simple page: bright ones that stand out on
/// any map. Every shape keeps its black outline.
pub const PALETTE: [(&str, Color); 8] = [
    ("Green", Color::rgb(0x00, 0xFF, 0x00)),
    ("Cyan", Color::rgb(0x00, 0xFF, 0xFF)),
    ("Pink", Color::rgb(0xFF, 0x00, 0xFF)),
    ("Yellow", Color::rgb(0xFF, 0xFF, 0x00)),
    ("Red", Color::rgb(0xFF, 0x20, 0x20)),
    ("Orange", Color::rgb(0xFF, 0x80, 0x00)),
    ("Purple", Color::rgb(0xB0, 0x26, 0xFF)),
    ("White", Color::WHITE),
];

/// One choice on the simple page: which preset, which colour, which size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Look {
    pub preset: &'static str,
    pub color: Color,
    pub size: Size,
}

/// The profile for `look` (with the preset's name), or `None` for an
/// unknown preset id.
pub fn build(look: &Look) -> Option<Profile> {
    let mut p = presets::by_id(look.preset)?.profile;
    let f = look.size.factor();
    // Lines, dots and rings never shrink to nothing; gaps may close.
    let at_least_1 = |v: &mut u32| *v = scale(*v, f).max(1);
    for layer in &mut p.layers {
        match &mut layer.shape {
            Shape::Cross(c) => {
                at_least_1(&mut c.length);
                at_least_1(&mut c.thickness);
                c.gap = scale(c.gap, f);
            }
            Shape::Dot { radius } => at_least_1(radius),
            Shape::Ring(r) => {
                at_least_1(&mut r.radius);
                at_least_1(&mut r.thickness);
                r.segment_gap = scale(r.segment_gap, f);
            }
            Shape::Square { size, thickness } => {
                at_least_1(size);
                at_least_1(thickness);
            }
            Shape::Brackets {
                size,
                length,
                thickness,
            } => {
                at_least_1(size);
                at_least_1(length);
                at_least_1(thickness);
            }
            Shape::Chevrons {
                distance,
                size,
                thickness,
            } => {
                *distance = scale(*distance, f);
                at_least_1(size);
                at_least_1(thickness);
            }
            Shape::Arrows {
                distance,
                length,
                width,
            } => {
                *distance = scale(*distance, f);
                at_least_1(length);
                at_least_1(width);
            }
            Shape::Image { .. } => {}
        }
    }
    recolor(&mut p, look.color);
    Some(p)
}

fn scale(v: u32, f: f32) -> u32 {
    // Values are at most 2 * MAX_SIZE (256), so this never overflows.
    (v as f32 * f).round() as u32
}

/// The look that produces exactly `p` (its name aside), if there is one.
/// A profile changed in "More settings" usually has none.
///
/// Some looks draw the same pixels (Big Dot at Small is Classic Dot at
/// Medium), so `hint`, the look the user last picked, wins when it fits.
pub fn detect(p: &Profile, hint: Option<&Look>) -> Option<Look> {
    if let Some(h) = hint
        && builds(h, p)
    {
        return Some(*h);
    }
    let color = shape_color(p)?;
    presets::all().into_iter().find_map(|preset| {
        Size::ALL.into_iter().find_map(|size| {
            let look = Look {
                preset: preset.id,
                color,
                size,
            };
            builds(&look, p).then_some(look)
        })
    })
}

fn builds(look: &Look, p: &Profile) -> bool {
    build(look).is_some_and(|mut built| {
        built.name.clone_from(&p.name);
        built.saved = p.saved;
        built == *p
    })
}

/// The colour every coloured layer shares, or `None` if they differ or there
/// is no coloured layer (image layers have no colour).
pub fn shape_color(p: &Profile) -> Option<Color> {
    let mut colors = coloured(p).map(|l| l.color);
    let first = colors.next()?;
    colors.all(|c| c == first).then_some(first)
}

/// Gives every coloured layer the colour `color`.
pub fn recolor(p: &mut Profile, color: Color) {
    for layer in &mut p.layers {
        if !matches!(layer.shape, Shape::Image { .. }) {
            layer.color = color;
        }
    }
}

fn coloured(p: &Profile) -> impl Iterator<Item = &Layer> {
    p.layers
        .iter()
        .filter(|l| !matches!(l.shape, Shape::Image { .. }))
}

/// What the simple page is editing: the main crosshair, or one weapon slot.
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

    /// The profile the simple page writes for this target, so editing one
    /// target never changes a profile another one uses.
    pub fn own_name(self) -> String {
        match self {
            Self::Main => "My Crosshair".into(),
            Self::Slot(n) => format!("Slot {n}"),
            Self::Pickaxe => "Pickaxe".into(),
        }
    }
}

impl Config {
    fn fortnite_rule(&self) -> Option<&GameRule> {
        self.game_rules.iter().find(|r| is_fortnite(r))
    }

    /// The Fortnite rule, added (switched off) if there is none.
    fn fortnite_rule_mut(&mut self) -> &mut GameRule {
        let index = match self.game_rules.iter().position(is_fortnite) {
            Some(i) => i,
            None => {
                let mut rule = presets::fortnite_rule();
                rule.enabled = false;
                self.game_rules.push(rule);
                self.game_rules.len() - 1
            }
        };
        &mut self.game_rules[index]
    }

    /// The name `target` currently points at (`HIDDEN_PROFILE` for hidden).
    fn target_ref(&self, target: Target) -> Option<&str> {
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

    fn point_target(&mut self, target: Target, profile: String) {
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
                let mut p = preset.profile;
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

fn is_fortnite(rule: &GameRule) -> bool {
    rule.exes
        .iter()
        .any(|e| e.eq_ignore_ascii_case(presets::FORTNITE_EXE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(preset: &'static str, color: Color, size: Size) -> Look {
        Look {
            preset,
            color,
            size,
        }
    }

    const PINK: Color = Color::rgb(0xFF, 0x00, 0xFF);

    fn dot_radius(p: &Profile) -> Option<u32> {
        p.layers.iter().find_map(|l| match l.shape {
            Shape::Dot { radius } => Some(radius),
            _ => None,
        })
    }

    fn cross(p: &Profile) -> Option<(&crate::layers::CrossShape, &Layer)> {
        p.layers.iter().find_map(|l| match &l.shape {
            Shape::Cross(c) => Some((c, l)),
            _ => None,
        })
    }

    #[test]
    fn medium_is_the_preset_recoloured() {
        let built = build(&look("cross_dot", PINK, Size::Medium)).unwrap();
        let mut expected = presets::by_id("cross_dot").unwrap().profile;
        for l in &mut expected.layers {
            l.color = PINK;
        }
        assert_eq!(built, expected);
        assert_eq!(built.layers.len(), 2);
    }

    #[test]
    fn small_and_big_scale_and_keep_minimums() {
        let green = Color::rgb(0, 0xFF, 0);
        let small = build(&look("dot_classic", green, Size::Small)).unwrap();
        let big = build(&look("dot_classic", green, Size::Big)).unwrap();
        assert_eq!(dot_radius(&small), Some(1));
        assert_eq!(dot_radius(&big), Some(3));

        let thin_small = build(&look("cross_thin", green, Size::Small)).unwrap();
        let (c, _) = cross(&thin_small).unwrap();
        assert_eq!((c.thickness, c.length, c.gap), (1, 2, 2));
        let thin_big = build(&look("cross_thin", green, Size::Big)).unwrap();
        let (c, l) = cross(&thin_big).unwrap();
        assert_eq!((c.length, c.thickness), (6, 2));
        // Outlines are never scaled.
        assert_eq!(l.outline.thickness, 1);
    }

    #[test]
    fn unknown_preset_builds_nothing() {
        assert!(build(&look("nope", PINK, Size::Medium)).is_none());
    }

    #[test]
    fn detect_roundtrips_every_look() {
        for preset in presets::all() {
            for &(_, color) in &PALETTE {
                for size in Size::ALL {
                    let l = look(preset.id, color, size);
                    let mut p = build(&l).unwrap();
                    p.name = "Anything".into();
                    // With the user's last pick as the hint, that pick wins.
                    assert_eq!(detect(&p, Some(&l)), Some(l), "{l:?}");
                    // Without it, some look that draws the same is found.
                    let found = detect(&p, None).unwrap();
                    let mut again = build(&found).unwrap();
                    again.name = "Anything".into();
                    assert_eq!(again, p, "{l:?}");
                }
            }
        }
    }

    #[test]
    fn builtin_presets_are_detected_as_medium() {
        let p = presets::by_id("dot_classic").unwrap().profile;
        let l = detect(&p, None).unwrap();
        assert_eq!((l.preset, l.size), ("dot_classic", Size::Medium));
    }

    #[test]
    fn hint_that_does_not_fit_is_ignored() {
        let p = presets::by_id("cross_static").unwrap().profile;
        let wrong = look("dot_big", PINK, Size::Big);
        assert_eq!(detect(&p, Some(&wrong)).unwrap().preset, "cross_static");
    }

    #[test]
    fn custom_profile_has_no_look() {
        let mut p = presets::by_id("dot_classic").unwrap().profile;
        p.layers[0].shape = Shape::Dot { radius: 7 };
        assert_eq!(detect(&p, None), None);
        let mut q = presets::by_id("cross_dot").unwrap().profile;
        q.layers[1].color = PINK; // two colours
        assert_eq!(detect(&q, None), None);
        assert_eq!(shape_color(&q), None);
    }

    #[test]
    fn recolor_keeps_shape() {
        let mut p = presets::by_id("locked_on").unwrap().profile;
        let before: Vec<_> = p.layers.iter().map(|l| l.shape.clone()).collect();
        recolor(&mut p, PINK);
        assert_eq!(shape_color(&p), Some(PINK));
        let after: Vec<_> = p.layers.iter().map(|l| l.shape.clone()).collect();
        assert_eq!(after, before);
    }

    #[test]
    fn shape_color_of_nothing_is_none() {
        assert_eq!(shape_color(&Profile::default()), None);
    }

    #[test]
    fn every_look_fits_and_renders() {
        for preset in presets::all() {
            for size in Size::ALL {
                let mut p = build(&look(preset.id, PALETTE[0].1, size)).unwrap();
                p.name = "x".into();
                p.validate().unwrap();
                let r = crate::render::render(&p, 1.0, None).unwrap();
                assert!(r.width <= 128 && r.height <= 128, "{} {size:?}", preset.id);
            }
        }
    }

    // ---- targets and switches ----

    fn green_look(preset: &'static str) -> Profile {
        build(&look(preset, Color::rgb(0, 0xFF, 0), Size::Medium)).unwrap()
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
        let before = c.profile("Classic Dot").cloned();
        c.set_target_profile(Target::Main, green_look("cross_static"));
        assert_eq!(c.profile("Classic Dot").cloned(), before);
        assert_eq!(c.default_profile, "My Crosshair");
        let main = c.target_profile(Target::Main).unwrap();
        assert_eq!(main.name, "My Crosshair");
        assert!(cross(main).is_some());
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
        assert_eq!(binding(&c, "5"), Some("Classic Dot"));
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
        assert_eq!(binding(&c, "1"), Some("Shotgun Ring"));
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
