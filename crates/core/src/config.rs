//! Config model (PLAN.md §8): serde types, defaults and validation.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::layers::{Layer, MAX_GLOW_RADIUS, MAX_LAYERS, MAX_RING_SEGMENTS, Shape};

/// Current `version` field. Version 1 files are migrated by
/// `Config::load_any`; newer versions are rejected.
pub const CONFIG_VERSION: u32 = 2;
/// Pseudo-profile name that hides the crosshair (used in key bindings).
pub const HIDDEN_PROFILE: &str = "__hidden__";

/// An sRGB colour with straight (not premultiplied) alpha.
/// Serialized as `"#RRGGBBAA"`; `"#RRGGBB"` is accepted and means opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(0xFF, 0xFF, 0xFF);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 0xFF }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid color {0:?}: expected \"#RRGGBB\" or \"#RRGGBBAA\"")]
pub struct ColorParseError(String);

impl FromStr for Color {
    type Err = ColorParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ColorParseError(s.to_owned());
        let hex = s.strip_prefix('#').ok_or_else(err)?;
        if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(err());
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| err());
        Ok(Self {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: if hex.len() == 8 { byte(6)? } else { 0xFF },
        })
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "#{:02X}{:02X}{:02X}{:02X}",
            self.r, self.g, self.b, self.a
        )
    }
}

impl TryFrom<String> for Color {
    type Error = ColorParseError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Color> for String {
    fn from(c: Color) -> Self {
        c.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    #[default]
    Overlay,
    Gamebar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AimActionKind {
    Hide,
    #[default]
    Switch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AimMode {
    #[default]
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outline {
    pub enabled: bool,
    pub thickness: u32,
    pub color: Color,
}

impl Default for Outline {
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
pub struct Arms {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl Default for Arms {
    fn default() -> Self {
        Self {
            top: true,
            bottom: true,
            left: true,
            right: true,
        }
    }
}

/// One crosshair: a stack of layers drawn around the screen centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    /// X/Y nudge in pixels at 100 % scale.
    pub offset: [i32; 2],
    pub antialias: bool,
    /// Shown under "Saved" in the crosshair library.
    pub saved: bool,
    /// Drawn in order (see `render`); at most `layers::MAX_LAYERS`.
    pub layers: Vec<Layer>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            offset: [0, 0],
            antialias: true,
            saved: false,
            layers: Vec::new(),
        }
    }
}

impl Profile {
    /// The first image layer's `(path, scale)`, if any.
    pub fn image_layer(&self) -> Option<(&str, f32)> {
        self.layers.iter().find_map(|l| match &l.shape {
            Shape::Image { path, scale } => Some((path.as_str(), *scale)),
            _ => None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub toggle_visible: String,
    pub next_profile: String,
    pub open_settings: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            toggle_visible: "F8".into(),
            next_profile: "F9".into(),
            open_settings: "F10".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AimAction {
    pub enabled: bool,
    pub button: String,
    pub action: AimActionKind,
    pub switch_to: String,
    pub mode: AimMode,
    pub only_in_games: bool,
}

impl Default for AimAction {
    fn default() -> Self {
        Self {
            enabled: true,
            button: "MouseRight".into(),
            action: AimActionKind::Switch,
            switch_to: "Micro Dot (ADS)".into(),
            mode: AimMode::Hold,
            only_in_games: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub key: String,
    pub profile: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameRule {
    pub name: String,
    pub enabled: bool,
    pub exes: Vec<String>,
    pub track_mouse_wheel: bool,
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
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
    pub profiles: Vec<Profile>,
}

impl Default for Config {
    /// The first-run config: every built-in preset plus the Fortnite rule.
    fn default() -> Self {
        crate::presets::default_config()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config is not valid TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("could not write config: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("config version {found} is not supported (this build reads 1..={supported})")]
    UnsupportedVersion { found: u32, supported: u32 },
    #[error("invalid config: {0}")]
    Invalid(String),
}

/// Largest arm length, gap, radius or square size, in pixels at 100 %.
pub const MAX_SIZE: u32 = 128;
/// Largest line thickness, in pixels at 100 %.
pub const MAX_THICKNESS: u32 = 32;
/// Largest outline thickness, in pixels at 100 %.
pub const MAX_OUTLINE: u32 = 8;
/// Largest X/Y offset, in pixels.
pub const MAX_OFFSET: i32 = 4000;
/// Allowed custom image scale.
pub const IMAGE_SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.05..=8.0;

/// A config read by `Config::load_any`.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedConfig {
    pub config: Config,
    /// `Some(old)` when the file was an older version and has been converted.
    pub migrated_from: Option<u32>,
}

impl Config {
    /// Reads a config file of any supported version: version 1 is converted
    /// to the layer model, version 2 is read as is. Validated either way.
    pub fn load_any(text: &str) -> Result<LoadedConfig, ConfigError> {
        #[derive(Deserialize)]
        struct Version {
            #[serde(default = "current_version")]
            version: u32,
        }
        fn current_version() -> u32 {
            CONFIG_VERSION
        }

        match toml::from_str::<Version>(text)?.version {
            1 => {
                let v1: crate::legacy::model::ConfigV1 = toml::from_str(text)?;
                let config = crate::legacy::migrate::config_from_v1(v1);
                config.validate()?;
                Ok(LoadedConfig {
                    config,
                    migrated_from: Some(1),
                })
            }
            _ => Ok(LoadedConfig {
                config: Self::from_toml(text)?,
                migrated_from: None,
            }),
        }
    }

    /// Parses and validates a current-version config file's text. Older
    /// versions are refused here: use `load_any` to read them.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(text)?;
        config.validate()?;
        Ok(config)
    }

    /// Serializes the config to TOML.
    pub fn to_toml(&self) -> Result<String, ConfigError> {
        Ok(toml::to_string(self)?)
    }

    /// Checks ranges, unique names and that every profile reference exists.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.version != CONFIG_VERSION {
            return Err(ConfigError::UnsupportedVersion {
                found: self.version,
                supported: CONFIG_VERSION,
            });
        }

        let mut names = std::collections::HashSet::new();
        for profile in &self.profiles {
            validate_profile(profile)
                .map_err(|e| invalid(format!("profile {:?}: {e}", profile.name)))?;
            if !names.insert(profile.name.as_str()) {
                return Err(invalid(format!(
                    "duplicate profile name {:?}",
                    profile.name
                )));
            }
        }

        if self.profile(&self.default_profile).is_none() {
            return Err(invalid(format!(
                "default_profile {:?} does not match any profile",
                self.default_profile
            )));
        }

        for (field, text) in [
            ("hotkeys.toggle_visible", &self.hotkeys.toggle_visible),
            ("hotkeys.next_profile", &self.hotkeys.next_profile),
            ("hotkeys.open_settings", &self.hotkeys.open_settings),
        ] {
            if !text.is_empty() && text.parse::<crate::keys::Hotkey>().is_err() {
                return Err(invalid(format!("{field} {text:?} is not a valid key")));
            }
        }

        let aim = &self.aim_action;
        if aim.enabled && aim.button.parse::<crate::keys::Key>().is_err() {
            return Err(invalid(format!(
                "aim_action.button {:?} is not a valid key or mouse button",
                aim.button
            )));
        }
        if aim.enabled
            && aim.action == AimActionKind::Switch
            && self.profile(&aim.switch_to).is_none()
        {
            return Err(invalid(format!(
                "aim_action.switch_to {:?} does not match any profile",
                aim.switch_to
            )));
        }

        for rule in &self.game_rules {
            if rule.name.trim().is_empty() {
                return Err(invalid("a game rule has an empty name".into()));
            }
            for binding in &rule.bindings {
                if binding.key.parse::<crate::keys::Key>().is_err() {
                    return Err(invalid(format!(
                        "game rule {:?}: {:?} is not a valid key",
                        rule.name, binding.key
                    )));
                }
                if binding.profile != HIDDEN_PROFILE && self.profile(&binding.profile).is_none() {
                    return Err(invalid(format!(
                        "game rule {:?}: key {:?} points to unknown profile {:?}",
                        rule.name, binding.key, binding.profile
                    )));
                }
            }
        }
        Ok(())
    }

    /// Looks up a profile by exact name.
    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.name == name)
    }
}

impl Profile {
    /// Checks this profile's own fields (name, ranges, image).
    pub fn validate(&self) -> Result<(), ConfigError> {
        validate_profile(self).map_err(invalid)
    }
}

fn invalid(msg: String) -> ConfigError {
    ConfigError::Invalid(msg)
}

fn validate_profile(p: &Profile) -> Result<(), String> {
    if p.name.trim().is_empty() {
        return Err("name must not be empty".into());
    }
    if p.name == HIDDEN_PROFILE {
        return Err(format!("{HIDDEN_PROFILE:?} is reserved"));
    }
    if p.offset.iter().any(|v| v.abs() > MAX_OFFSET) {
        return Err(format!("offset must be within ±{MAX_OFFSET}"));
    }

    if p.layers.len() > MAX_LAYERS {
        return Err(format!(
            "has {} layers, at most {MAX_LAYERS} are allowed",
            p.layers.len()
        ));
    }
    for (i, layer) in p.layers.iter().enumerate() {
        validate_layer(layer).map_err(|e| format!("layer {}: {e}", i + 1))?;
    }
    Ok(())
}

fn validate_layer(l: &Layer) -> Result<(), String> {
    opacity("opacity", l.opacity)?;
    range("outline.thickness", l.outline.thickness, 0, MAX_OUTLINE)?;
    range("glow.radius", l.glow.radius, 0, MAX_GLOW_RADIUS)?;
    if !(l.glow.strength.is_finite() && (0.0..=1.0).contains(&l.glow.strength)) {
        return Err(format!(
            "glow.strength must be 0.0..=1.0 (got {})",
            l.glow.strength
        ));
    }
    match &l.shape {
        Shape::Cross(c) => {
            range("cross.length", c.length, 0, MAX_SIZE)?;
            range("cross.gap", c.gap, 0, MAX_SIZE)?;
            range("cross.thickness", c.thickness, 1, MAX_THICKNESS)?;
        }
        Shape::Dot { radius } => range("dot.radius", *radius, 1, MAX_SIZE)?,
        Shape::Ring(r) => {
            range("ring.radius", r.radius, 1, MAX_SIZE)?;
            range("ring.thickness", r.thickness, 1, MAX_THICKNESS)?;
            range(
                "ring.segments",
                u32::from(r.segments),
                0,
                u32::from(MAX_RING_SEGMENTS),
            )?;
            range("ring.segment_gap", r.segment_gap, 0, MAX_SIZE)?;
        }
        Shape::Square { size, thickness } => {
            range("square.size", *size, 2, MAX_SIZE * 2)?;
            range("square.thickness", *thickness, 1, MAX_THICKNESS)?;
        }
        Shape::Brackets {
            size,
            length,
            thickness,
        } => {
            range("brackets.size", *size, 2, MAX_SIZE * 2)?;
            range("brackets.length", *length, 1, MAX_SIZE)?;
            range("brackets.thickness", *thickness, 1, MAX_THICKNESS)?;
        }
        Shape::Chevrons {
            distance,
            size,
            thickness,
        } => {
            range("chevrons.distance", *distance, 0, MAX_SIZE)?;
            range("chevrons.size", *size, 1, MAX_SIZE)?;
            range("chevrons.thickness", *thickness, 1, MAX_THICKNESS)?;
        }
        Shape::Arrows {
            distance,
            length,
            width,
        } => {
            range("arrows.distance", *distance, 0, MAX_SIZE)?;
            range("arrows.length", *length, 1, MAX_SIZE)?;
            range("arrows.width", *width, 1, MAX_SIZE)?;
        }
        Shape::Image { path, scale } => {
            if !(scale.is_finite() && IMAGE_SCALE_RANGE.contains(scale)) {
                return Err(format!(
                    "image.scale must be {}..={} (got {scale})",
                    IMAGE_SCALE_RANGE.start(),
                    IMAGE_SCALE_RANGE.end(),
                ));
            }
            if path.trim().is_empty() {
                return Err("image.path must be set".into());
            }
        }
    }
    Ok(())
}

fn range(field: &str, value: u32, min: u32, max: u32) -> Result<(), String> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!("{field} must be {min}..={max} (got {value})"))
    }
}

fn opacity(field: &str, value: f32) -> Result<(), String> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(format!("{field} must be 0.0..=1.0 (got {value})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid_msg(result: Result<(), ConfigError>) -> String {
        match result {
            Err(ConfigError::Invalid(msg)) => msg,
            other => panic!("expected Invalid, got {other:?}"),
        }
    }

    #[test]
    fn color_parses_rgba_and_rgb() {
        assert_eq!(
            "#00FF00FF".parse::<Color>(),
            Ok(Color {
                r: 0,
                g: 255,
                b: 0,
                a: 255
            })
        );
        assert_eq!(
            "#b026ff80".parse::<Color>(),
            Ok(Color {
                r: 0xB0,
                g: 0x26,
                b: 0xFF,
                a: 0x80
            })
        );
        assert_eq!("#00ffff".parse::<Color>(), Ok(Color::rgb(0, 255, 255)));
    }

    #[test]
    fn color_rejects_bad_strings() {
        for bad in [
            "",
            "00FF00",
            "#123",
            "#GG0000",
            "#00FF00F",
            "#00FF00FF00",
            "#+0FF00",
        ] {
            assert!(bad.parse::<Color>().is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn color_displays_as_uppercase_rgba() {
        assert_eq!(Color::rgb(0xB0, 0x26, 0xFF).to_string(), "#B026FFFF");
    }

    #[test]
    fn plan_example_parses() {
        // PLAN.md §8, trimmed to one profile that the references point to.
        let text = r##"
version = 1
default_profile = "Cross + Dot (AR)"
display_mode = "overlay"
hide_from_capture = false
start_with_windows = false
monitor = "primary"

[hotkeys]
toggle_visible = "F8"
next_profile = "F9"
open_settings = "F10"

[aim_action]
enabled = true
button = "MouseRight"
action = "switch"
switch_to = "Cross + Dot (AR)"
mode = "hold"
only_in_games = true

[[game_rules]]
name = "Fortnite"
enabled = true
exes = ["FortniteClient-Win64-Shipping.exe"]
track_mouse_wheel = false
bindings = [
  { key = "1", profile = "Cross + Dot (AR)" },
  { key = "F", profile = "__hidden__" },
]

[[profiles]]
name = "Cross + Dot (AR)"
offset = [0, 0]
antialias = true
  [profiles.cross]
  enabled = true
  length = 4
  thickness = 2
  gap = 3
  arms = { top = true, bottom = true, left = true, right = true }
  color = "#00FF00FF"
  outline = { enabled = true, thickness = 1, color = "#000000FF" }
  [profiles.dot]
  enabled = true
  radius = 1
  color = "#00FF00FF"
"##;
        let config = Config::load_any(text).expect("example should parse").config;
        assert_eq!(config.profiles.len(), 1);
        let p = &config.profiles[0];
        assert_eq!(p.layers.len(), 2, "missing shapes default to disabled");
        assert!(matches!(&p.layers[0].shape, Shape::Cross(c) if c.gap == 3));
        assert!(matches!(p.layers[1].shape, Shape::Dot { radius: 1 }));
        assert_eq!(config.game_rules[0].bindings[1].profile, HIDDEN_PROFILE);
        assert_eq!(config.aim_action.mode, AimMode::Hold);
    }

    #[test]
    fn default_config_is_valid() {
        Config::default()
            .validate()
            .expect("default config must validate");
    }

    #[test]
    fn default_config_round_trips_through_toml() {
        let config = Config::default();
        let text = config.to_toml().expect("serialize");
        let back = Config::from_toml(&text).expect("parse back");
        assert_eq!(back, config);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let config = Config::from_toml("version = 2").expect("minimal file");
        assert_eq!(config, Config::default());
    }

    #[test]
    fn broken_toml_is_a_parse_error() {
        assert!(matches!(
            Config::from_toml("version = = 1"),
            Err(ConfigError::Parse(_))
        ));
    }

    #[test]
    fn newer_version_is_rejected() {
        assert!(matches!(
            Config::from_toml("version = 3"),
            Err(ConfigError::UnsupportedVersion { found: 3, .. })
        ));
    }

    #[test]
    fn duplicate_profile_names_are_rejected() {
        let mut config = Config::default();
        let copy = config.profiles[0].clone();
        config.profiles.push(copy);
        assert!(invalid_msg(config.validate()).contains("duplicate"));
    }

    #[test]
    fn unknown_default_profile_is_rejected() {
        let config = Config {
            default_profile: "Nope".into(),
            ..Config::default()
        };
        assert!(invalid_msg(config.validate()).contains("Nope"));
    }

    #[test]
    fn binding_to_unknown_profile_is_rejected_but_hidden_is_allowed() {
        let mut config = Config::default();
        config.game_rules[0].bindings = vec![Binding {
            key: "1".into(),
            profile: HIDDEN_PROFILE.into(),
        }];
        config.validate().expect("__hidden__ is allowed");
        config.game_rules[0].bindings[0].profile = "Ghost".into();
        assert!(invalid_msg(config.validate()).contains("Ghost"));
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        use crate::layers::CrossShape;
        let config = one_dot_config(vec![Layer {
            shape: Shape::Cross(CrossShape {
                thickness: 0,
                ..CrossShape::default()
            }),
            ..Layer::default()
        }]);
        assert!(invalid_msg(config.validate()).contains("cross.thickness"));

        let config = one_dot_config(vec![Layer {
            opacity: 1.5,
            ..dot_layer()
        }]);
        assert!(invalid_msg(config.validate()).contains("layer 1: opacity"));

        let config = one_dot_config(vec![Layer {
            shape: Shape::Image {
                path: "a.png".into(),
                scale: f32::NAN,
            },
            ..Layer::default()
        }]);
        assert!(invalid_msg(config.validate()).contains("image.scale"));
    }

    fn one_dot_config(layers: Vec<crate::layers::Layer>) -> Config {
        let mut config = Config::default();
        config.profiles[0].layers = layers;
        config
    }

    fn dot_layer() -> crate::layers::Layer {
        crate::layers::Layer {
            shape: crate::layers::Shape::Dot { radius: 2 },
            ..Default::default()
        }
    }

    #[test]
    fn v2_rejects_more_than_8_layers() {
        one_dot_config(vec![dot_layer(); 8])
            .validate()
            .expect("8 layers are allowed");
        let config = one_dot_config(vec![dot_layer(); 9]);
        assert!(invalid_msg(config.validate()).contains("layers"));
    }

    #[test]
    fn v2_rejects_ring_segments_over_12() {
        let ring = |segments| crate::layers::Layer {
            shape: crate::layers::Shape::Ring(crate::layers::RingShape {
                radius: 10,
                thickness: 1,
                segments,
                segment_gap: 2,
            }),
            ..Default::default()
        };
        one_dot_config(vec![ring(12)])
            .validate()
            .expect("12 segments are allowed");
        let config = one_dot_config(vec![ring(13)]);
        assert!(invalid_msg(config.validate()).contains("segments"));
    }

    #[test]
    fn v2_rejects_glow_radius_over_24() {
        let glow = |radius| crate::layers::Layer {
            glow: crate::layers::Glow {
                enabled: true,
                radius,
                strength: 0.8,
            },
            ..dot_layer()
        };
        one_dot_config(vec![glow(24)])
            .validate()
            .expect("radius 24 is allowed");
        let config = one_dot_config(vec![glow(25)]);
        assert!(invalid_msg(config.validate()).contains("glow.radius"));
    }

    #[test]
    fn load_any_v2_is_not_migrated() {
        let text = Config::default().to_toml().expect("serialize");
        let loaded = Config::load_any(&text).expect("v2 loads");
        assert_eq!(loaded.migrated_from, None);
        assert_eq!(loaded.config, Config::default());
    }

    #[test]
    fn load_any_version_3_is_rejected() {
        assert!(matches!(
            Config::load_any("version = 3"),
            Err(ConfigError::UnsupportedVersion { found: 3, .. })
        ));
    }

    #[test]
    fn from_toml_refuses_a_v1_file() {
        assert!(matches!(
            Config::from_toml("version = 1"),
            Err(ConfigError::UnsupportedVersion { found: 1, .. })
        ));
    }

    #[test]
    fn profile_lookup_by_name() {
        let config = Config::default();
        assert!(config.profile("My Crosshair").is_some());
        assert!(config.profile("my crosshair").is_none(), "names are exact");
    }

    #[test]
    fn invalid_hotkey_is_rejected_but_empty_means_unbound() {
        let mut config = Config::default();
        config.hotkeys.next_profile = String::new();
        config.validate().expect("empty hotkey is allowed");
        config.hotkeys.toggle_visible = "F99".into();
        assert!(invalid_msg(config.validate()).contains("hotkeys.toggle_visible"));
    }

    #[test]
    fn invalid_binding_key_is_rejected() {
        let mut config = Config::default();
        config.game_rules[0].bindings[0].key = "Nope".into();
        assert!(invalid_msg(config.validate()).contains("Nope"));
    }

    #[test]
    fn invalid_aim_button_is_rejected() {
        let mut config = Config::default();
        config.aim_action.enabled = true;
        config.aim_action.button = "MouseLeftish".into();
        assert!(invalid_msg(config.validate()).contains("aim_action.button"));
    }
}
