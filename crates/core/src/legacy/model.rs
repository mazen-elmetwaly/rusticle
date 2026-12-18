//! Version-1 config types, copied unchanged from `config.rs` as it was at
//! v0.1.0 (only renamed with a `V1` suffix). Types that did not change in
//! version 2 (colour, hotkeys, aim action, game rules) are shared.

use serde::{Deserialize, Serialize};

use crate::config::{AimAction, Color, DisplayMode, GameRule, Hotkeys};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutlineV1 {
    pub enabled: bool,
    pub thickness: u32,
    pub color: Color,
}

impl Default for OutlineV1 {
    fn default() -> Self {
        Self {
            enabled: true,
            thickness: 1,
            color: Color::BLACK,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArmsV1 {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl Default for ArmsV1 {
    fn default() -> Self {
        Self {
            top: true,
            bottom: true,
            left: true,
            right: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrossV1 {
    pub enabled: bool,
    pub length: u32,
    pub thickness: u32,
    pub gap: u32,
    pub arms: ArmsV1,
    pub color: Color,
    pub opacity: f32,
    pub outline: OutlineV1,
}

impl Default for CrossV1 {
    fn default() -> Self {
        Self {
            enabled: false,
            length: 4,
            thickness: 2,
            gap: 3,
            arms: ArmsV1::default(),
            color: Color::rgb(0x00, 0xFF, 0x00),
            opacity: 1.0,
            outline: OutlineV1::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DotV1 {
    pub enabled: bool,
    pub radius: u32,
    pub color: Color,
    pub opacity: f32,
    pub outline: OutlineV1,
}

impl Default for DotV1 {
    fn default() -> Self {
        Self {
            enabled: false,
            radius: 2,
            color: Color::rgb(0x00, 0xFF, 0x00),
            opacity: 1.0,
            outline: OutlineV1::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CircleV1 {
    pub enabled: bool,
    pub radius: u32,
    pub thickness: u32,
    pub color: Color,
    pub opacity: f32,
    pub outline: OutlineV1,
}

impl Default for CircleV1 {
    fn default() -> Self {
        Self {
            enabled: false,
            radius: 10,
            thickness: 1,
            color: Color::WHITE,
            opacity: 1.0,
            outline: OutlineV1::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SquareV1 {
    pub enabled: bool,
    pub size: u32,
    pub thickness: u32,
    pub color: Color,
    pub opacity: f32,
    pub outline: OutlineV1,
}

impl Default for SquareV1 {
    fn default() -> Self {
        Self {
            enabled: false,
            size: 16,
            thickness: 1,
            color: Color::rgb(0xB0, 0x26, 0xFF),
            opacity: 1.0,
            outline: OutlineV1::default(),
        }
    }
}

/// A custom PNG. `path` is a file name inside `%APPDATA%\Rusticle\images\`
/// (or an absolute path).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageV1 {
    pub enabled: bool,
    pub path: String,
    pub scale: f32,
}

impl Default for ImageV1 {
    fn default() -> Self {
        Self {
            enabled: false,
            path: String::new(),
            scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileV1 {
    pub name: String,
    /// X/Y nudge in pixels at 100 % scale.
    pub offset: [i32; 2],
    pub antialias: bool,
    pub cross: CrossV1,
    pub dot: DotV1,
    pub circle: CircleV1,
    pub square: SquareV1,
    pub image: ImageV1,
}

impl Default for ProfileV1 {
    fn default() -> Self {
        Self {
            name: String::new(),
            offset: [0, 0],
            antialias: true,
            cross: CrossV1::default(),
            dot: DotV1::default(),
            circle: CircleV1::default(),
            square: SquareV1::default(),
            image: ImageV1::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigV1 {
    pub version: u32,
    pub default_profile: String,
    pub display_mode: DisplayMode,
    /// The ON/OFF switch on the simple settings page.
    pub show_crosshair: bool,
    pub hide_from_capture: bool,
    pub start_with_windows: bool,
    pub monitor: String,
    /// Scale the crosshair with the monitor's DPI (PLAN.md §4.1).
    pub scale_with_dpi: bool,
    pub hotkeys: Hotkeys,
    pub aim_action: AimAction,
    pub game_rules: Vec<GameRule>,
    pub profiles: Vec<ProfileV1>,
}

impl Default for ConfigV1 {
    /// The v0.1.0 first-run config, used for fields a v1 file leaves out.
    fn default() -> Self {
        super::presets_v1::default_config()
    }
}
