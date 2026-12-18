//! Layer-based crosshair model (config version 2): a crosshair is a list of
//! layers, each one shape with its own colour, outline, glow and rotation.

use serde::{Deserialize, Serialize};

use crate::config::{Arms, Color, Outline};

/// Most layers one crosshair may have (keeps bitmaps and render time small).
pub const MAX_LAYERS: usize = 8;
/// Most segments a ring may be split into.
pub const MAX_RING_SEGMENTS: u8 = 12;
/// Largest glow radius, in pixels at 100 %.
pub const MAX_GLOW_RADIUS: u32 = 24;

/// One shape of a crosshair with its own look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub color: Color,
    pub opacity: f32,
    pub outline: Outline,
    pub glow: Glow,
    pub rotation: Rotation,
    /// Last, so TOML writes it as a `[profiles.layers.shape]` sub-table.
    pub shape: Shape,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            opacity: 1.0,
            outline: Outline::default(),
            glow: Glow::default(),
            rotation: Rotation::None,
            shape: Shape::default(),
        }
    }
}

/// What a layer draws. Sizes are pixels at 100 % scale.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape {
    Cross(CrossShape),
    Dot {
        radius: u32,
    },
    /// A ring around the centre, optionally broken into segments.
    Ring(RingShape),
    /// Square outline; `thickness` is drawn inwards.
    Square {
        size: u32,
        thickness: u32,
    },
    /// Four corner brackets of a square of side `size`.
    Brackets {
        size: u32,
        length: u32,
        thickness: u32,
    },
    /// Four open chevrons pointing at the centre, `distance` from it.
    Chevrons {
        distance: u32,
        size: u32,
        thickness: u32,
    },
    /// Four filled triangles pointing at the centre, `distance` from it.
    Arrows {
        distance: u32,
        length: u32,
        width: u32,
    },
    /// A custom PNG: a file name inside `%APPDATA%\Rusticle\images\` (or an
    /// absolute path). Colour, outline and glow do not apply.
    Image {
        path: String,
        scale: f32,
    },
}

impl Default for Shape {
    fn default() -> Self {
        Self::Dot { radius: 2 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrossShape {
    pub length: u32,
    pub thickness: u32,
    pub gap: u32,
    pub arms: Arms,
    pub tip: Tip,
}

impl Default for CrossShape {
    fn default() -> Self {
        Self {
            length: 4,
            thickness: 2,
            gap: 3,
            arms: Arms::default(),
            tip: Tip::Flat,
        }
    }
}

/// How a cross arm ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tip {
    #[default]
    Flat,
    /// The arm's inner end is a point aimed at the centre.
    ArrowIn,
    /// The arm's outer end is a point aimed away from the centre.
    ArrowOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RingShape {
    pub radius: u32,
    pub thickness: u32,
    /// 0 = a full ring; otherwise the ring is cut into this many arcs.
    pub segments: u8,
    /// Gap between arcs, in pixels along the ring at 100 %.
    pub segment_gap: u32,
}

impl Default for RingShape {
    fn default() -> Self {
        Self {
            radius: 10,
            thickness: 1,
            segments: 0,
            segment_gap: 0,
        }
    }
}

/// A soft halo in the layer's own colour, drawn under the shape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glow {
    pub enabled: bool,
    pub radius: u32,
    pub strength: f32,
}

impl Default for Glow {
    fn default() -> Self {
        Self {
            enabled: false,
            radius: 4,
            strength: 0.8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rotation {
    #[default]
    None,
    /// Turned by 45° (a cross becomes an X).
    Diagonal,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Arms, Color, Config, Outline, Profile};

    fn layer(shape: Shape) -> Layer {
        Layer {
            shape,
            ..Layer::default()
        }
    }

    #[test]
    fn toml_round_trip_every_shape() {
        let profile = Profile {
            name: "Every Shape".into(),
            offset: [2, -3],
            antialias: false,
            saved: true,
            layers: vec![
                Layer {
                    color: Color::rgb(1, 2, 3),
                    opacity: 0.5,
                    outline: Outline {
                        enabled: false,
                        thickness: 2,
                        color: Color::WHITE,
                    },
                    glow: Glow {
                        enabled: true,
                        radius: 7,
                        strength: 0.25,
                    },
                    rotation: Rotation::Diagonal,
                    shape: Shape::Cross(CrossShape {
                        length: 5,
                        thickness: 3,
                        gap: 2,
                        arms: Arms {
                            top: false,
                            ..Arms::default()
                        },
                        tip: Tip::ArrowIn,
                    }),
                },
                layer(Shape::Dot { radius: 3 }),
                layer(Shape::Ring(RingShape {
                    radius: 12,
                    thickness: 2,
                    segments: 4,
                    segment_gap: 6,
                })),
                layer(Shape::Square {
                    size: 16,
                    thickness: 1,
                }),
                layer(Shape::Brackets {
                    size: 20,
                    length: 5,
                    thickness: 2,
                }),
                layer(Shape::Chevrons {
                    distance: 10,
                    size: 4,
                    thickness: 2,
                }),
                layer(Shape::Arrows {
                    distance: 8,
                    length: 6,
                    width: 5,
                }),
                layer(Shape::Image {
                    path: "mine.png".into(),
                    scale: 1.5,
                }),
            ],
        };
        let config = Config {
            default_profile: profile.name.clone(),
            profiles: vec![profile],
            game_rules: Vec::new(),
            aim_action: crate::config::AimAction {
                enabled: false,
                ..Default::default()
            },
            ..Config::default()
        };
        let text = config.to_toml().unwrap_or_else(|e| panic!("{e}"));
        assert!(text.contains("kind = \"chevrons\""), "{text}");
        let back = Config::from_toml(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(back, config);
    }

    #[test]
    fn glow_is_off_by_default() {
        let g = Glow::default();
        assert!(!g.enabled);
        assert_eq!(g.radius, 4);
        assert!((g.strength - 0.8).abs() < f32::EPSILON);
    }
}
