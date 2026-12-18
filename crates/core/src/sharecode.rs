//! Share codes (PLAN.md §4.2): `RUS2-` + base64url(zlib(postcard(profile))).
//!
//! The payload is a frozen "wire" copy of the profile, separate from the
//! TOML model, so adding config fields later never breaks old codes. Custom
//! PNGs are not included: only the shapes travel. Version-1 codes (`RUS1-`,
//! the fixed-slot model of v0.1.0) still import and are converted to layers.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use crate::config::{Arms, Color, ConfigError, Outline, Profile};
use crate::layers::{CrossShape, Glow, Layer, RingShape, Rotation, Shape, Tip};
use crate::legacy::migrate::profile_from_v1;
use crate::legacy::model::{
    ArmsV1, CircleV1, CrossV1, DotV1, ImageV1, OutlineV1, ProfileV1, SquareV1,
};

/// Prefix of every code this version writes.
pub const PREFIX: &str = "RUS2-";
/// Prefix of v0.1.0 codes, still accepted.
pub const PREFIX_V1: &str = "RUS1-";
/// Longest accepted code (after removing whitespace). Real codes are < 200.
const MAX_CODE_CHARS: usize = 1024;
/// Largest accepted inflated payload; stops "zip bomb" codes.
const MAX_PAYLOAD: usize = 4096;
/// Name given to an imported profile that has none.
const IMPORTED_NAME: &str = "Imported";

/// An exported code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    pub code: String,
    /// The profile uses a custom PNG, which is not part of the code.
    pub image_omitted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShareCodeError {
    #[error("this is not a Rusticle share code (it should start with {PREFIX})")]
    NotACode,
    #[error("the code is damaged or incomplete")]
    Damaged,
    #[error("the code is too long")]
    TooLong,
    #[error("the code contains invalid settings: {0}")]
    Invalid(String),
}

/// Exports a profile as a share code. Image layers are left out.
pub fn encode(profile: &Profile) -> Encoded {
    let wire = WireProfile::from(profile);
    // Serializing plain structs, strings and numbers into a Vec cannot fail.
    let bytes = postcard::to_allocvec(&wire).unwrap_or_default();
    // zlib framing: its Adler-32 checksum catches mistyped characters.
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(&bytes, 10);
    Encoded {
        code: format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(packed)),
        image_omitted: profile.image_layer().is_some(),
    }
}

/// Imports a share code. Whitespace (from line wrapping in chat apps) is
/// ignored. The returned profile is validated; its name may still clash with
/// an existing profile.
pub fn decode(code: &str) -> Result<Profile, ShareCodeError> {
    let compact: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let (body, v1) = match (
        compact.strip_prefix(PREFIX),
        compact.strip_prefix(PREFIX_V1),
    ) {
        (Some(body), _) => (body, false),
        (None, Some(body)) => (body, true),
        (None, None) => return Err(ShareCodeError::NotACode),
    };
    if compact.len() > MAX_CODE_CHARS {
        return Err(ShareCodeError::TooLong);
    }
    let packed = URL_SAFE_NO_PAD
        .decode(body)
        .map_err(|_| ShareCodeError::Damaged)?;
    let bytes = if v1 {
        miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, MAX_PAYLOAD)
    } else {
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&packed, MAX_PAYLOAD)
    }
    .map_err(|_| ShareCodeError::Damaged)?;
    let mut profile = if v1 {
        profile_from_v1(&ProfileV1::from(take::<WireProfileV1>(&bytes)?))
    } else {
        Profile::from(take::<WireProfile>(&bytes)?)
    };
    profile.saved = false;
    profile.name = profile.name.trim().to_owned();
    if profile.name.is_empty() {
        profile.name = IMPORTED_NAME.to_owned();
    }
    profile.validate().map_err(|e| match e {
        ConfigError::Invalid(msg) => ShareCodeError::Invalid(msg),
        other => ShareCodeError::Invalid(other.to_string()),
    })?;
    Ok(profile)
}

/// Reads one postcard value that must fill `bytes` exactly.
fn take<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, ShareCodeError> {
    match postcard::take_from_bytes(bytes) {
        Ok((value, [])) => Ok(value),
        _ => Err(ShareCodeError::Damaged),
    }
}

// ---- wire format v2: frozen, field order matters (postcard is positional) ----

#[derive(Serialize, Deserialize)]
struct WireProfile {
    name: String,
    offset: [i32; 2],
    antialias: bool,
    layers: Vec<WireLayer>,
}

#[derive(Serialize, Deserialize)]
struct WireLayer {
    color: [u8; 4],
    opacity: f32,
    outline: WireOutline,
    /// enabled, radius, strength
    glow: (bool, u32, f32),
    /// 0 = none, 1 = 45°
    rotation: u8,
    shape: WireShape,
}

/// Variant order is part of the format: only ever append.
#[derive(Serialize, Deserialize)]
enum WireShape {
    /// length, thickness, gap; arms top, bottom, left, right; tip 0 flat,
    /// 1 arrow in, 2 arrow out
    Cross([u32; 3], [bool; 4], u8),
    Dot(u32),
    /// radius, thickness, segment gap; segments
    Ring([u32; 3], u8),
    /// size, thickness
    Square([u32; 2]),
    /// size, length, thickness
    Brackets([u32; 3]),
    /// distance, size, thickness
    Chevrons([u32; 3]),
    /// distance, length, width
    Arrows([u32; 3]),
}

impl WireShape {
    fn from_shape(s: &Shape) -> Option<Self> {
        Some(match s {
            Shape::Cross(c) => Self::Cross(
                [c.length, c.thickness, c.gap],
                [c.arms.top, c.arms.bottom, c.arms.left, c.arms.right],
                match c.tip {
                    Tip::Flat => 0,
                    Tip::ArrowIn => 1,
                    Tip::ArrowOut => 2,
                },
            ),
            Shape::Dot { radius } => Self::Dot(*radius),
            Shape::Ring(r) => Self::Ring([r.radius, r.thickness, r.segment_gap], r.segments),
            Shape::Square { size, thickness } => Self::Square([*size, *thickness]),
            Shape::Brackets {
                size,
                length,
                thickness,
            } => Self::Brackets([*size, *length, *thickness]),
            Shape::Chevrons {
                distance,
                size,
                thickness,
            } => Self::Chevrons([*distance, *size, *thickness]),
            Shape::Arrows {
                distance,
                length,
                width,
            } => Self::Arrows([*distance, *length, *width]),
            // The PNG never travels (PLAN.md §4.2).
            Shape::Image { .. } => return None,
        })
    }

    fn into_shape(self) -> Shape {
        match self {
            Self::Cross([length, thickness, gap], [top, bottom, left, right], tip) => {
                Shape::Cross(CrossShape {
                    length,
                    thickness,
                    gap,
                    arms: Arms {
                        top,
                        bottom,
                        left,
                        right,
                    },
                    tip: match tip {
                        1 => Tip::ArrowIn,
                        2 => Tip::ArrowOut,
                        _ => Tip::Flat,
                    },
                })
            }
            Self::Dot(radius) => Shape::Dot { radius },
            Self::Ring([radius, thickness, segment_gap], segments) => Shape::Ring(RingShape {
                radius,
                thickness,
                segments,
                segment_gap,
            }),
            Self::Square([size, thickness]) => Shape::Square { size, thickness },
            Self::Brackets([size, length, thickness]) => Shape::Brackets {
                size,
                length,
                thickness,
            },
            Self::Chevrons([distance, size, thickness]) => Shape::Chevrons {
                distance,
                size,
                thickness,
            },
            Self::Arrows([distance, length, width]) => Shape::Arrows {
                distance,
                length,
                width,
            },
        }
    }
}

impl From<&Profile> for WireProfile {
    fn from(p: &Profile) -> Self {
        Self {
            name: p.name.clone(),
            offset: p.offset,
            antialias: p.antialias,
            layers: p
                .layers
                .iter()
                .filter_map(|l| {
                    Some(WireLayer {
                        shape: WireShape::from_shape(&l.shape)?,
                        color: rgba(l.color),
                        opacity: l.opacity,
                        outline: wire_outline(&l.outline),
                        glow: (l.glow.enabled, l.glow.radius, l.glow.strength),
                        rotation: match l.rotation {
                            Rotation::None => 0,
                            Rotation::Diagonal => 1,
                        },
                    })
                })
                .collect(),
        }
    }
}

impl From<WireProfile> for Profile {
    fn from(w: WireProfile) -> Self {
        Self {
            name: w.name,
            offset: w.offset,
            antialias: w.antialias,
            saved: false,
            layers: w
                .layers
                .into_iter()
                .map(|l| Layer {
                    color: color(l.color),
                    opacity: l.opacity,
                    outline: Outline {
                        enabled: l.outline.enabled,
                        thickness: l.outline.thickness,
                        color: color(l.outline.color),
                    },
                    glow: Glow {
                        enabled: l.glow.0,
                        radius: l.glow.1,
                        strength: l.glow.2,
                    },
                    rotation: if l.rotation == 1 {
                        Rotation::Diagonal
                    } else {
                        Rotation::None
                    },
                    shape: l.shape.into_shape(),
                })
                .collect(),
        }
    }
}

fn wire_outline(o: &Outline) -> WireOutline {
    WireOutline {
        enabled: o.enabled,
        thickness: o.thickness,
        color: rgba(o.color),
    }
}

// ---- wire format v1 (RUS1, read only): frozen, field order matters ----

#[derive(Serialize, Deserialize)]
struct WireOutline {
    enabled: bool,
    thickness: u32,
    color: [u8; 4],
}

#[derive(Serialize, Deserialize)]
struct WireStyle {
    enabled: bool,
    color: [u8; 4],
    opacity: f32,
    outline: WireOutline,
}

#[derive(Serialize, Deserialize)]
struct WireProfileV1 {
    name: String,
    offset: [i32; 2],
    antialias: bool,
    /// length, thickness, gap
    cross: (WireStyle, [u32; 3], [bool; 4]),
    /// radius
    dot: (WireStyle, u32),
    /// radius, thickness
    circle: (WireStyle, [u32; 2]),
    /// size, thickness
    square: (WireStyle, [u32; 2]),
}

fn rgba(c: Color) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

fn color([r, g, b, a]: [u8; 4]) -> Color {
    Color { r, g, b, a }
}

fn wire_style(enabled: bool, c: Color, opacity: f32, o: &OutlineV1) -> WireStyle {
    WireStyle {
        enabled,
        color: rgba(c),
        opacity,
        outline: WireOutline {
            enabled: o.enabled,
            thickness: o.thickness,
            color: rgba(o.color),
        },
    }
}

fn outline(w: &WireOutline) -> OutlineV1 {
    OutlineV1 {
        enabled: w.enabled,
        thickness: w.thickness,
        color: color(w.color),
    }
}

impl From<&ProfileV1> for WireProfileV1 {
    fn from(p: &ProfileV1) -> Self {
        let (c, d, ci, s) = (&p.cross, &p.dot, &p.circle, &p.square);
        Self {
            name: p.name.clone(),
            offset: p.offset,
            antialias: p.antialias,
            cross: (
                wire_style(c.enabled, c.color, c.opacity, &c.outline),
                [c.length, c.thickness, c.gap],
                [c.arms.top, c.arms.bottom, c.arms.left, c.arms.right],
            ),
            dot: (
                wire_style(d.enabled, d.color, d.opacity, &d.outline),
                d.radius,
            ),
            circle: (
                wire_style(ci.enabled, ci.color, ci.opacity, &ci.outline),
                [ci.radius, ci.thickness],
            ),
            square: (
                wire_style(s.enabled, s.color, s.opacity, &s.outline),
                [s.size, s.thickness],
            ),
        }
    }
}

impl From<WireProfileV1> for ProfileV1 {
    fn from(w: WireProfileV1) -> Self {
        let (cs, [length, thickness, gap], [top, bottom, left, right]) = w.cross;
        let (ds, radius) = w.dot;
        let (cis, [c_radius, c_thickness]) = w.circle;
        let (ss, [size, s_thickness]) = w.square;
        Self {
            name: w.name,
            offset: w.offset,
            antialias: w.antialias,
            cross: CrossV1 {
                enabled: cs.enabled,
                length,
                thickness,
                gap,
                arms: ArmsV1 {
                    top,
                    bottom,
                    left,
                    right,
                },
                color: color(cs.color),
                opacity: cs.opacity,
                outline: outline(&cs.outline),
            },
            dot: DotV1 {
                enabled: ds.enabled,
                radius,
                color: color(ds.color),
                opacity: ds.opacity,
                outline: outline(&ds.outline),
            },
            circle: CircleV1 {
                enabled: cis.enabled,
                radius: c_radius,
                thickness: c_thickness,
                color: color(cis.color),
                opacity: cis.opacity,
                outline: outline(&cis.outline),
            },
            square: SquareV1 {
                enabled: ss.enabled,
                size,
                thickness: s_thickness,
                color: color(ss.color),
                opacity: ss.opacity,
                outline: outline(&ss.outline),
            },
            // The PNG never travels (PLAN.md §4.2).
            image: ImageV1::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Color;
    use crate::layers::Layer;
    use crate::presets;

    #[test]
    fn every_preset_round_trips() {
        for preset in presets::all() {
            let encoded = encode(&preset.profile);
            assert!(encoded.code.starts_with(PREFIX), "{}", encoded.code);
            assert!(!encoded.image_omitted);
            assert_eq!(
                decode(&encoded.code),
                Ok(preset.profile.clone()),
                "{}",
                preset.id
            );
        }
    }

    #[test]
    fn codes_are_short_and_url_safe() {
        for preset in presets::all() {
            let code = encode(&preset.profile).code;
            assert!(code.len() < 160, "{} is {} chars", preset.id, code.len());
            let body = &code[PREFIX.len()..];
            assert!(
                body.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
                "{code}"
            );
        }
    }

    #[test]
    fn custom_colors_offsets_and_flags_survive() {
        let mut p = presets::all()[5].profile.clone();
        p.name = "Mine ✓".into();
        p.offset = [-12, 40];
        p.antialias = false;
        // Cross + Dot (AR): layer 0 = cross, layer 1 = dot.
        p.layers[0].color = Color {
            r: 1,
            g: 2,
            b: 3,
            a: 4,
        };
        if let Shape::Cross(c) = &mut p.layers[0].shape {
            c.arms.left = false;
        }
        p.layers[1].opacity = 0.25;
        p.layers.insert(
            0,
            Layer {
                shape: Shape::Square {
                    size: 16,
                    thickness: 1,
                },
                outline: crate::config::Outline {
                    enabled: false,
                    ..Default::default()
                },
                ..Layer::default()
            },
        );
        assert_eq!(decode(&encode(&p).code), Ok(p));
    }

    #[test]
    fn image_is_dropped_with_a_warning() {
        let mut p = presets::all()[0].profile.clone();
        p.layers.insert(
            0,
            Layer {
                shape: Shape::Image {
                    path: "secret.png".into(),
                    scale: 2.0,
                },
                ..Layer::default()
            },
        );
        let encoded = encode(&p);
        assert!(encoded.image_omitted);
        let back = decode(&encoded.code).expect("decodes");
        assert_eq!(back.image_layer(), None);
        assert_eq!(back.layers, p.layers[1..]);
    }

    #[test]
    fn whitespace_and_line_breaks_are_ignored() {
        let code = encode(&presets::all()[3].profile).code;
        let (a, b) = code.split_at(12);
        let wrapped = format!("  {a}\n {b} \r\n");
        assert_eq!(decode(&wrapped), Ok(presets::all()[3].profile.clone()));
    }

    #[test]
    fn wrong_prefix_is_rejected() {
        assert_eq!(decode(""), Err(ShareCodeError::NotACode));
        assert_eq!(decode("hello"), Err(ShareCodeError::NotACode));
        assert_eq!(decode("RUS3-AAAA"), Err(ShareCodeError::NotACode));
    }

    #[test]
    fn damaged_codes_are_rejected() {
        let code = encode(&presets::all()[1].profile).code;
        assert_eq!(decode("RUS1-"), Err(ShareCodeError::Damaged));
        assert_eq!(decode("RUS1-!!!!"), Err(ShareCodeError::Damaged));
        assert_eq!(
            decode(&code[..code.len() - 6]),
            Err(ShareCodeError::Damaged)
        );
        let mut bytes = code.into_bytes();
        let mid = bytes.len() / 2;
        bytes[mid] = if bytes[mid] == b'A' { b'B' } else { b'A' };
        let flipped = String::from_utf8(bytes).expect("ascii");
        assert!(decode(&flipped).is_err());
    }

    #[test]
    fn huge_input_is_rejected_before_decoding() {
        let code = format!("{PREFIX}{}", "A".repeat(10_000));
        assert_eq!(decode(&code), Err(ShareCodeError::TooLong));
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        let mut p = presets::all()[0].profile.clone();
        p.layers[0].shape = Shape::Dot { radius: 9_999 };
        let code = encode(&p).code;
        assert!(
            matches!(decode(&code), Err(ShareCodeError::Invalid(m)) if m.contains("dot.radius"))
        );
    }

    #[test]
    fn empty_name_becomes_imported() {
        let mut p = presets::all()[0].profile.clone();
        p.name = "   ".into();
        assert_eq!(decode(&encode(&p).code).expect("decodes").name, "Imported");
    }

    // ---- version 2 ----

    use crate::config::Outline;
    use crate::layers::{CrossShape, Glow, RingShape, Rotation, Shape, Tip};

    /// One layer of every shape but Image, with non-default looks.
    fn every_shape() -> Profile {
        let shapes = [
            Shape::Cross(CrossShape {
                length: 7,
                thickness: 3,
                gap: 2,
                arms: crate::config::Arms {
                    left: false,
                    ..Default::default()
                },
                tip: Tip::ArrowOut,
            }),
            Shape::Dot { radius: 3 },
            Shape::Ring(RingShape {
                radius: 14,
                thickness: 2,
                segments: 6,
                segment_gap: 5,
            }),
            Shape::Square {
                size: 20,
                thickness: 2,
            },
            Shape::Brackets {
                size: 26,
                length: 6,
                thickness: 2,
            },
            Shape::Chevrons {
                distance: 9,
                size: 4,
                thickness: 2,
            },
            Shape::Arrows {
                distance: 16,
                length: 7,
                width: 6,
            },
        ];
        Profile {
            name: "Every Shape".into(),
            offset: [-5, 9],
            antialias: false,
            saved: false,
            layers: shapes
                .into_iter()
                .enumerate()
                .map(|(i, shape)| Layer {
                    shape,
                    color: Color {
                        r: 10 * i as u8,
                        g: 200,
                        b: 3,
                        a: 250,
                    },
                    opacity: 0.75,
                    outline: Outline {
                        enabled: i % 2 == 0,
                        thickness: 2,
                        color: Color::rgb(1, 2, 3),
                    },
                    glow: Glow {
                        enabled: i % 3 == 0,
                        radius: 9,
                        strength: 0.5,
                    },
                    rotation: if i % 2 == 1 {
                        Rotation::Diagonal
                    } else {
                        Rotation::None
                    },
                })
                .collect(),
        }
    }

    #[test]
    fn round_trip_v2_every_shape() {
        let p = every_shape();
        let encoded = encode(&p);
        assert!(encoded.code.starts_with("RUS2-"), "{}", encoded.code);
        assert!(!encoded.image_omitted);
        assert!(encoded.code.len() < 400, "{}", encoded.code.len());
        assert_eq!(decode(&encoded.code), Ok(p));
    }

    #[test]
    fn decoded_codes_are_never_saved() {
        let mut p = every_shape();
        p.saved = true;
        let back = decode(&encode(&p).code).unwrap_or_else(|e| panic!("{e}"));
        assert!(!back.saved);
    }

    /// Codes written by v0.1.0 (RUS1, fixed slots) for three presets with
    /// offset [3, -2] and the cross at 50 % opacity.
    const OLD_CODES: [(&str, &str); 3] = [
        (
            "locked_on",
            "RUS1-XchBCoAgFIThmYogiOgIrbpGFwg8hLoS9AoeyRs-FV2Is5r_O_6gnTWP8vtKQkQAfOUBsi0X65rGrnOfRHpHuJkB",
        ),
        (
            "t_shape",
            "RUS1-TcjLDYAgAAPQFqImnpzCmzM4hC7AgYQjIzASG5ZPSKCHpn3H_3zBRb9bUoIAvGRtbcaCbXZNQw1UM_9J5HuFiwU",
        ),
        (
            "square",
            "RUS1-TYuxCQAhFEOTO7C46qZwDYdwAgsHULB3JDeMX1AwgZA8iIulpZrdSw4vAQikpQwsWTOjb_pA0rW_czvg5wQ",
        ),
    ];

    #[test]
    fn old_rus1_codes_still_import() {
        for (id, code) in OLD_CODES {
            let (_, mut v1) = crate::legacy::presets_v1::all()
                .into_iter()
                .find(|(i, _)| *i == id)
                .unwrap_or_else(|| panic!("{id}"));
            v1.offset = [3, -2];
            v1.cross.opacity = 0.5;
            let want = Profile {
                saved: false,
                ..crate::legacy::migrate::profile_from_v1(&v1)
            };
            assert_eq!(decode(code), Ok(want), "{id}");
        }
    }

    #[test]
    fn image_layer_is_dropped_and_flagged() {
        let mut p = every_shape();
        p.layers.insert(
            2,
            Layer {
                shape: Shape::Image {
                    path: "C:\\Users\\me\\secret.png".into(),
                    scale: 2.0,
                },
                ..Layer::default()
            },
        );
        let encoded = encode(&p);
        assert!(encoded.code.starts_with("RUS2-"));
        assert!(encoded.image_omitted);
        let back = decode(&encoded.code).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(back, every_shape());
    }

    #[test]
    fn every_single_character_change_is_caught() {
        let code = encode(&every_shape()).code;
        let body = PREFIX.len();
        for i in body..code.len() {
            let mut bytes = code.clone().into_bytes();
            bytes[i] = if bytes[i] == b'A' { b'B' } else { b'A' };
            let changed = String::from_utf8(bytes).unwrap_or_else(|e| panic!("{e}"));
            assert!(
                decode(&changed).is_err(),
                "char {i} changed but still decodes"
            );
        }
    }
}
