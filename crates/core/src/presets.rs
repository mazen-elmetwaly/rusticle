//! Built-in, read-only preset library (PLAN.md §4.2.1) and the first-run config.
//!
//! Sizes are pixels at 1080p / 100 % scale. Every preset has a 1 px black
//! outline and full opacity unless noted.

use crate::config::{
    AimAction, Binding, Circle, Color, Config, Cross, DisplayMode, Dot, GameRule, HIDDEN_PROFILE,
    Hotkeys, Profile, Square,
};

/// A built-in preset: a stable id plus the profile it creates.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    pub profile: Profile,
}

/// Fortnite's game executable.
pub const FORTNITE_EXE: &str = "FortniteClient-Win64-Shipping.exe";

const GREEN: Color = Color::rgb(0x00, 0xFF, 0x00);
const CYAN: Color = Color::rgb(0x00, 0xFF, 0xFF);
const PINK: Color = Color::rgb(0xFF, 0x00, 0xFF);
const YELLOW: Color = Color::rgb(0xFF, 0xFF, 0x00);
const WHITE: Color = Color::WHITE;
const PURPLE: Color = Color::rgb(0xB0, 0x26, 0xFF);

/// All built-in presets, in display order.
pub fn all() -> Vec<Preset> {
    vec![
        preset("dot_classic", "Classic Dot", |p| p.dot = dot(2, GREEN)),
        preset("dot_big", "Big Dot", |p| p.dot = dot(3, CYAN)),
        preset("dot_micro", "Micro Dot (ADS)", |p| {
            p.dot = Dot {
                opacity: 0.9,
                ..dot(1, PINK)
            };
        }),
        preset("cross_static", "Static Cross", |p| {
            p.cross = cross(6, 2, 3, GREEN)
        }),
        preset("cross_thin", "Thin Cross (SMG)", |p| {
            p.cross = cross(4, 1, 3, CYAN)
        }),
        preset("cross_dot", "Cross + Dot (AR)", |p| {
            p.cross = cross(4, 2, 3, GREEN);
            p.dot = dot(1, GREEN);
        }),
        preset("t_shape", "T-Shape", |p| {
            p.cross = cross(5, 2, 3, YELLOW);
            p.cross.arms.top = false;
        }),
        preset("button", "Button", |p| {
            p.circle = circle(10, 1, WHITE);
            p.cross = cross(3, 1, 1, WHITE);
        }),
        preset("locked_on", "Locked On", |p| {
            p.circle = circle(12, 1, CYAN);
            p.cross = cross(4, 2, 14, CYAN);
            p.dot = dot(1, CYAN);
        }),
        preset("shotgun_ring", "Shotgun Ring", |p| {
            p.circle = circle(14, 2, PINK);
            p.dot = dot(1, PINK);
        }),
        preset("square", "Square", |p| {
            p.square = Square {
                enabled: true,
                size: 16,
                thickness: 1,
                color: PURPLE,
                ..Square::default()
            };
            p.cross = cross(3, 1, 1, PURPLE);
        }),
        preset("zb_bright", "Zero Build Bright", |p| {
            p.cross = cross(5, 2, 2, PINK);
            p.dot = dot(1, PINK);
        }),
    ]
}

/// Finds a preset by id.
pub fn by_id(id: &str) -> Option<Preset> {
    all().into_iter().find(|p| p.id == id)
}

/// The editable default Fortnite rule.
pub fn fortnite_rule() -> GameRule {
    let bind = |key: &str, profile: &str| Binding {
        key: key.into(),
        profile: profile.into(),
    };
    GameRule {
        name: "Fortnite".into(),
        enabled: true,
        exes: vec![FORTNITE_EXE.into()],
        track_mouse_wheel: false,
        bindings: vec![
            bind("1", "Shotgun Ring"),
            bind("2", "Cross + Dot (AR)"),
            bind("3", "Thin Cross (SMG)"),
            bind("4", "Classic Dot"),
            bind("5", "Classic Dot"),
            bind("F", HIDDEN_PROFILE),
        ],
    }
}

/// The config written on first run: every preset as a profile, plus the
/// Fortnite rule.
pub fn default_config() -> Config {
    Config {
        version: crate::config::CONFIG_VERSION,
        default_profile: "Classic Dot".into(),
        display_mode: DisplayMode::Overlay,
        show_crosshair: true,
        hide_from_capture: false,
        start_with_windows: false,
        monitor: "primary".into(),
        scale_with_dpi: true,
        hotkeys: Hotkeys::default(),
        // New installs start simple: the crosshair you pick is the one you
        // see. Weapon slots and the aiming dot are one switch away.
        aim_action: AimAction {
            enabled: false,
            ..AimAction::default()
        },
        game_rules: vec![GameRule {
            enabled: false,
            ..fortnite_rule()
        }],
        profiles: all().into_iter().map(|p| p.profile).collect(),
    }
}

fn preset(id: &'static str, name: &str, build: impl FnOnce(&mut Profile)) -> Preset {
    let mut profile = Profile {
        name: name.into(),
        ..Profile::default()
    };
    build(&mut profile);
    Preset { id, profile }
}

fn dot(radius: u32, color: Color) -> Dot {
    Dot {
        enabled: true,
        radius,
        color,
        ..Dot::default()
    }
}

fn cross(length: u32, thickness: u32, gap: u32, color: Color) -> Cross {
    Cross {
        enabled: true,
        length,
        thickness,
        gap,
        color,
        ..Cross::default()
    }
}

fn circle(radius: u32, thickness: u32, color: Color) -> Circle {
    Circle {
        enabled: true,
        radius,
        thickness,
        color,
        ..Circle::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(p.dot.enabled && !p.cross.enabled && !p.circle.enabled && !p.square.enabled);
        assert_eq!(p.dot.radius, 2);
        assert_eq!(p.dot.color, Color::rgb(0x00, 0xFF, 0x00));
        assert!(p.dot.outline.enabled);
        assert_eq!(p.dot.outline.thickness, 1);
        assert_eq!(p.dot.outline.color, Color::BLACK);
    }

    #[test]
    fn micro_dot_is_90_percent_pink() {
        let p = preset("dot_micro");
        assert_eq!(p.name, "Micro Dot (ADS)");
        assert_eq!(p.dot.radius, 1);
        assert!((p.dot.opacity - 0.9).abs() < f32::EPSILON);
        assert_eq!(p.dot.color, Color::rgb(0xFF, 0x00, 0xFF));
    }

    #[test]
    fn t_shape_has_top_arm_off() {
        let p = preset("t_shape");
        assert!(!p.cross.arms.top);
        assert!(p.cross.arms.bottom && p.cross.arms.left && p.cross.arms.right);
        assert_eq!((p.cross.length, p.cross.thickness, p.cross.gap), (5, 2, 3));
    }

    #[test]
    fn locked_on_has_circle_outer_cross_and_dot() {
        let p = preset("locked_on");
        assert!(p.circle.enabled && p.cross.enabled && p.dot.enabled);
        assert_eq!((p.circle.radius, p.circle.thickness), (12, 1));
        assert_eq!((p.cross.length, p.cross.thickness, p.cross.gap), (4, 2, 14));
        assert!(p.cross.gap > p.circle.radius, "arms sit outside the circle");
    }

    #[test]
    fn square_preset_is_purple() {
        let p = preset("square");
        assert_eq!((p.square.size, p.square.thickness), (16, 1));
        assert_eq!(p.square.color, Color::rgb(0xB0, 0x26, 0xFF));
        assert!(p.cross.enabled);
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
