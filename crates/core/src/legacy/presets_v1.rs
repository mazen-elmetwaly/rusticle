//! The 12 built-in presets and the first-run config of v0.1.0, frozen as
//! version-1 data. Used as `ConfigV1`'s serde default, to keep the old looks
//! under their old ids, and as migration test input. Do not change.

use super::model::{CircleV1, ConfigV1, CrossV1, DotV1, ProfileV1, SquareV1};
use crate::config::{AimAction, Binding, Color, DisplayMode, GameRule, HIDDEN_PROFILE, Hotkeys};

/// Fortnite's game executable.
const FORTNITE_EXE: &str = "FortniteClient-Win64-Shipping.exe";

const GREEN: Color = Color::rgb(0x00, 0xFF, 0x00);
const CYAN: Color = Color::rgb(0x00, 0xFF, 0xFF);
const PINK: Color = Color::rgb(0xFF, 0x00, 0xFF);
const YELLOW: Color = Color::rgb(0xFF, 0xFF, 0x00);
const WHITE: Color = Color::WHITE;
const PURPLE: Color = Color::rgb(0xB0, 0x26, 0xFF);

/// All v0.1.0 presets as `(id, profile)`, in display order.
pub fn all() -> Vec<(&'static str, ProfileV1)> {
    vec![
        preset("dot_classic", "Classic Dot", |p| p.dot = dot(2, GREEN)),
        preset("dot_big", "Big Dot", |p| p.dot = dot(3, CYAN)),
        preset("dot_micro", "Micro Dot (ADS)", |p| {
            p.dot = DotV1 {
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
            p.square = SquareV1 {
                enabled: true,
                size: 16,
                thickness: 1,
                color: PURPLE,
                ..SquareV1::default()
            };
            p.cross = cross(3, 1, 1, PURPLE);
        }),
        preset("zb_bright", "Zero Build Bright", |p| {
            p.cross = cross(5, 2, 2, PINK);
            p.dot = dot(1, PINK);
        }),
    ]
}

/// The v0.1.0 Fortnite rule.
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

/// The v0.1.0 first-run config.
pub fn default_config() -> ConfigV1 {
    ConfigV1 {
        version: 1,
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
        profiles: all().into_iter().map(|(_, p)| p).collect(),
    }
}

fn preset(
    id: &'static str,
    name: &str,
    build: impl FnOnce(&mut ProfileV1),
) -> (&'static str, ProfileV1) {
    let mut profile = ProfileV1 {
        name: name.into(),
        ..ProfileV1::default()
    };
    build(&mut profile);
    (id, profile)
}

fn dot(radius: u32, color: Color) -> DotV1 {
    DotV1 {
        enabled: true,
        radius,
        color,
        ..DotV1::default()
    }
}

fn cross(length: u32, thickness: u32, gap: u32, color: Color) -> CrossV1 {
    CrossV1 {
        enabled: true,
        length,
        thickness,
        gap,
        color,
        ..CrossV1::default()
    }
}

fn circle(radius: u32, thickness: u32, color: Color) -> CircleV1 {
    CircleV1 {
        enabled: true,
        radius,
        thickness,
        color,
        ..CircleV1::default()
    }
}
