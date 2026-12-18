//! Share codes (PLAN.md §4.2): `RUS1-` + base64url(deflate(postcard(profile))).
//!
//! The payload is a frozen "wire v1" copy of the profile, separate from the
//! TOML model, so adding config fields later never breaks old codes. Custom
//! PNGs are not included: only the shape settings travel.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use crate::config::{Color, ConfigError, Profile};
use crate::layers::Shape;
use crate::legacy::migrate::profile_from_v1;
use crate::legacy::model::{
    ArmsV1, CircleV1, CrossV1, DotV1, ImageV1, OutlineV1, ProfileV1, SquareV1,
};

/// Prefix of every version-1 code.
pub const PREFIX: &str = "RUS1-";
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

/// Exports a profile as a share code.
pub fn encode(profile: &Profile) -> Encoded {
    let wire = WireProfile::from(&to_v1(profile));
    // Serializing plain structs, strings and numbers into a Vec cannot fail.
    let bytes = postcard::to_allocvec(&wire).unwrap_or_default();
    let packed = miniz_oxide::deflate::compress_to_vec(&bytes, 10);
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
    let body = compact
        .strip_prefix(PREFIX)
        .ok_or(ShareCodeError::NotACode)?;
    if compact.len() > MAX_CODE_CHARS {
        return Err(ShareCodeError::TooLong);
    }
    let packed = URL_SAFE_NO_PAD
        .decode(body)
        .map_err(|_| ShareCodeError::Damaged)?;
    let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, MAX_PAYLOAD)
        .map_err(|_| ShareCodeError::Damaged)?;
    let (wire, rest): (WireProfile, &[u8]) =
        postcard::take_from_bytes(&bytes).map_err(|_| ShareCodeError::Damaged)?;
    if !rest.is_empty() {
        return Err(ShareCodeError::Damaged);
    }
    let mut profile = Profile {
        saved: false,
        ..profile_from_v1(&ProfileV1::from(wire))
    };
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

// ---- wire format v1: frozen, field order matters (postcard is positional) ----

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
struct WireProfile {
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

impl From<&ProfileV1> for WireProfile {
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

impl From<WireProfile> for ProfileV1 {
    fn from(w: WireProfile) -> Self {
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

/// Interim (until share codes v2): the first dot, cross, full ring and
/// square layer of `p` as v1 slots. Other shapes are not exported yet.
fn to_v1(p: &Profile) -> ProfileV1 {
    let mut v1 = ProfileV1 {
        name: p.name.clone(),
        offset: p.offset,
        antialias: p.antialias,
        ..ProfileV1::default()
    };
    for l in &p.layers {
        let o = OutlineV1 {
            enabled: l.outline.enabled,
            thickness: l.outline.thickness,
            color: l.outline.color,
        };
        match &l.shape {
            Shape::Cross(c) if !v1.cross.enabled => {
                v1.cross = CrossV1 {
                    enabled: true,
                    length: c.length,
                    thickness: c.thickness,
                    gap: c.gap,
                    arms: ArmsV1 {
                        top: c.arms.top,
                        bottom: c.arms.bottom,
                        left: c.arms.left,
                        right: c.arms.right,
                    },
                    color: l.color,
                    opacity: l.opacity,
                    outline: o,
                };
            }
            Shape::Dot { radius } if !v1.dot.enabled => {
                v1.dot = DotV1 {
                    enabled: true,
                    radius: *radius,
                    color: l.color,
                    opacity: l.opacity,
                    outline: o,
                };
            }
            Shape::Ring(r) if !v1.circle.enabled => {
                v1.circle = CircleV1 {
                    enabled: true,
                    radius: r.radius,
                    thickness: r.thickness,
                    color: l.color,
                    opacity: l.opacity,
                    outline: o,
                };
            }
            Shape::Square { size, thickness } if !v1.square.enabled => {
                v1.square = SquareV1 {
                    enabled: true,
                    size: *size,
                    thickness: *thickness,
                    color: l.color,
                    opacity: l.opacity,
                    outline: o,
                };
            }
            _ => {}
        }
    }
    v1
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
        assert_eq!(decode("RUS2-AAAA"), Err(ShareCodeError::NotACode));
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
}
