//! Built-in, read-only preset library (PLAN.md §4.2.1) and the first-run config.
//!
//! For now the presets are the 12 v0.1.0 looks, converted from their frozen
//! v1 definitions (`legacy::presets_v1`) so they draw exactly as before.

use crate::config::{CONFIG_VERSION, Config, GameRule, Profile};
use crate::legacy::{migrate, presets_v1};

/// A built-in preset: a stable id plus the profile it creates.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    pub profile: Profile,
}

/// Fortnite's game executable.
pub const FORTNITE_EXE: &str = "FortniteClient-Win64-Shipping.exe";

/// All built-in presets, in display order.
pub fn all() -> Vec<Preset> {
    presets_v1::all()
        .iter()
        .map(|(id, v1)| Preset {
            id,
            profile: Profile {
                saved: false,
                ..migrate::profile_from_v1(v1)
            },
        })
        .collect()
}

/// Finds a preset by id.
pub fn by_id(id: &str) -> Option<Preset> {
    all().into_iter().find(|p| p.id == id)
}

/// The editable default Fortnite rule.
pub fn fortnite_rule() -> GameRule {
    presets_v1::fortnite_rule()
}

/// The config written on first run: every preset as a profile, plus the
/// Fortnite rule (switched off).
pub fn default_config() -> Config {
    Config {
        version: CONFIG_VERSION,
        profiles: all().into_iter().map(|p| p.profile).collect(),
        ..migrate::config_from_v1(presets_v1::default_config())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Color, HIDDEN_PROFILE};
    use crate::layers::{Layer, Shape};

    fn layer<'a>(p: &'a Profile, kind: &str) -> &'a Layer {
        p.layers
            .iter()
            .find(|l| {
                matches!(
                    (&l.shape, kind),
                    (Shape::Dot { .. }, "dot")
                        | (Shape::Cross(_), "cross")
                        | (Shape::Ring(_), "ring")
                        | (Shape::Square { .. }, "square")
                )
            })
            .unwrap_or_else(|| panic!("{} has no {kind}", p.name))
    }

    const IDS: [&str; 12] = [
        "dot_classic",
        "dot_big",
        "dot_micro",
        "cross_static",
        "cross_thin",
        "cross_dot",
        "t_shape",
        "button",
        "locked_on",
        "shotgun_ring",
        "square",
        "zb_bright",
    ];

    fn preset(id: &str) -> Profile {
        by_id(id)
            .unwrap_or_else(|| panic!("missing preset {id}"))
            .profile
    }

    #[test]
    fn has_all_twelve_presets_in_order() {
        let ids: Vec<_> = all().iter().map(|p| p.id).collect();
        assert_eq!(ids, IDS);
    }

    #[test]
    fn preset_names_are_unique() {
        let presets = all();
        let mut names: Vec<_> = presets.iter().map(|p| p.profile.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 12);
    }

    #[test]
    fn classic_dot_matches_table() {
        let p = preset("dot_classic");
        assert_eq!(p.name, "Classic Dot");
        assert_eq!(p.layers.len(), 1);
        let d = layer(&p, "dot");
        assert_eq!(d.shape, Shape::Dot { radius: 2 });
        assert_eq!(d.color, Color::rgb(0x00, 0xFF, 0x00));
        assert!(d.outline.enabled);
        assert_eq!(d.outline.thickness, 1);
        assert_eq!(d.outline.color, Color::BLACK);
    }

    #[test]
    fn micro_dot_is_90_percent_pink() {
        let p = preset("dot_micro");
        assert_eq!(p.name, "Micro Dot (ADS)");
        let d = layer(&p, "dot");
        assert_eq!(d.shape, Shape::Dot { radius: 1 });
        assert!((d.opacity - 0.9).abs() < f32::EPSILON);
        assert_eq!(d.color, Color::rgb(0xFF, 0x00, 0xFF));
    }

    #[test]
    fn t_shape_has_top_arm_off() {
        let p = preset("t_shape");
        let Shape::Cross(c) = &layer(&p, "cross").shape else {
            panic!("cross");
        };
        assert!(!c.arms.top);
        assert!(c.arms.bottom && c.arms.left && c.arms.right);
        assert_eq!((c.length, c.thickness, c.gap), (5, 2, 3));
    }

    #[test]
    fn locked_on_has_circle_outer_cross_and_dot() {
        let p = preset("locked_on");
        assert_eq!(p.layers.len(), 3);
        let Shape::Ring(r) = &layer(&p, "ring").shape else {
            panic!("ring");
        };
        let Shape::Cross(c) = &layer(&p, "cross").shape else {
            panic!("cross");
        };
        layer(&p, "dot");
        assert_eq!((r.radius, r.thickness), (12, 1));
        assert_eq!((c.length, c.thickness, c.gap), (4, 2, 14));
        assert!(c.gap > r.radius, "arms sit outside the circle");
    }

    #[test]
    fn square_preset_is_purple() {
        let p = preset("square");
        let s = layer(&p, "square");
        assert_eq!(
            s.shape,
            Shape::Square {
                size: 16,
                thickness: 1
            }
        );
        assert_eq!(s.color, Color::rgb(0xB0, 0x26, 0xFF));
        layer(&p, "cross");
    }

    #[test]
    fn presets_are_not_saved() {
        assert!(all().iter().all(|p| !p.profile.saved));
    }

    #[test]
    fn fortnite_rule_matches_default_slot_mapping() {
        let rule = fortnite_rule();
        assert_eq!(rule.name, "Fortnite");
        assert!(rule.enabled);
        assert!(!rule.track_mouse_wheel);
        assert_eq!(rule.exes, [FORTNITE_EXE]);
        let pairs: Vec<_> = rule
            .bindings
            .iter()
            .map(|b| (b.key.as_str(), b.profile.as_str()))
            .collect();
        assert_eq!(
            pairs,
            [
                ("1", "Shotgun Ring"),
                ("2", "Cross + Dot (AR)"),
                ("3", "Thin Cross (SMG)"),
                ("4", "Classic Dot"),
                ("5", "Classic Dot"),
                ("F", HIDDEN_PROFILE),
            ]
        );
    }

    #[test]
    fn default_config_uses_every_preset_and_validates() {
        let config = default_config();
        assert_eq!(config.profiles.len(), 12);
        assert_eq!(config.default_profile, "Classic Dot");
        assert_eq!(config.aim_action.switch_to, "Micro Dot (ADS)");
        let rule = GameRule {
            enabled: false,
            ..fortnite_rule()
        };
        assert_eq!(config.game_rules, [rule]);
        assert!(!config.aim_action.enabled);
        assert!(config.show_crosshair);
        config.validate().expect("default config must validate");
    }

    #[test]
    fn unknown_preset_id_is_none() {
        assert!(by_id("nope").is_none());
    }
}
