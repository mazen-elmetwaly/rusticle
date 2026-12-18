//! "Looks": a built-in preset in a colour, a size, with glow and outline on
//! or off. This is what the crosshair library's side panel edits. All the
//! rules live here; the app only draws.

use crate::config::{Color, Profile};
use crate::layers::{Layer, Shape};
use crate::presets::{self, Preset};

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
            Self::Small => "S",
            Self::Medium => "M",
            Self::Big => "L",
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

/// The colours offered next to "custom": bright ones that stand out on any
/// map.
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

/// One choice in the library: which preset, which colour (`None` keeps the
/// preset's own colours), which size, and glow and outline on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Look {
    pub preset: &'static str,
    pub color: Option<Color>,
    pub size: Size,
    /// On keeps the preset's glow, or lights every layer if it has none.
    pub glow: bool,
    /// On keeps the preset's outlines, or outlines every layer if it has none.
    pub outline: bool,
}

impl Look {
    /// The preset exactly as designed.
    pub fn of(preset: &'static str) -> Self {
        let layers = presets::by_id(preset).map_or(&[][..], |p| &p.profile.layers);
        Self {
            preset,
            color: None,
            size: Size::Medium,
            glow: layers.iter().any(|l| l.glow.enabled),
            outline: layers.is_empty() || layers.iter().any(|l| l.outline.enabled),
        }
    }
}

/// The profile for `look` (named after the preset), or `None` for an
/// unknown preset id.
pub fn build(look: &Look) -> Option<Profile> {
    Some(build_from(presets::by_id(look.preset)?, look))
}

fn build_from(preset: &Preset, look: &Look) -> Profile {
    let mut p = preset.profile.clone();
    let f = look.size.factor();
    for layer in &mut p.layers {
        scale_shape(&mut layer.shape, f);
    }
    if let Some(c) = look.color {
        recolor(&mut p, c);
    }
    let any_glow = p.layers.iter().any(|l| l.glow.enabled);
    let any_outline = p.layers.iter().any(|l| l.outline.enabled);
    for l in coloured_mut(&mut p) {
        if !look.glow {
            l.glow.enabled = false;
        } else if !any_glow {
            l.glow.enabled = true;
        }
        if !look.outline {
            l.outline.enabled = false;
        } else if !any_outline {
            l.outline.enabled = true;
        }
    }
    p
}

/// Scales sizes and distances by `f`. Lines, dots and rings never shrink to
/// nothing; gaps and distances may close. Outlines are never scaled.
fn scale_shape(shape: &mut Shape, f: f32) {
    let scale = |v: u32| (v as f32 * f).round() as u32;
    let at_least_1 = |v: &mut u32| *v = scale(*v).max(1);
    match shape {
        Shape::Cross(c) => {
            at_least_1(&mut c.length);
            at_least_1(&mut c.thickness);
            c.gap = scale(c.gap);
        }
        Shape::Dot { radius } => at_least_1(radius),
        Shape::Ring(r) => {
            at_least_1(&mut r.radius);
            at_least_1(&mut r.thickness);
            r.segment_gap = scale(r.segment_gap);
        }
        Shape::Square { size, thickness } => {
            at_least_1(size);
            *size = (*size).max(2);
            at_least_1(thickness);
        }
        Shape::Brackets {
            size,
            length,
            thickness,
        } => {
            at_least_1(size);
            *size = (*size).max(2);
            at_least_1(length);
            at_least_1(thickness);
        }
        Shape::Chevrons {
            distance,
            size,
            thickness,
        } => {
            *distance = scale(*distance);
            at_least_1(size);
            at_least_1(thickness);
        }
        Shape::Arrows {
            distance,
            length,
            width,
        } => {
            *distance = scale(*distance);
            at_least_1(length);
            at_least_1(width);
        }
        Shape::Image { .. } => {}
    }
}

/// The look that draws exactly `p` (its name, offset and Saved flag
/// aside), if there is one. A profile changed in the Designer usually has
/// none. Some looks draw the same (Big Dot small is Classic Dot medium), so
/// `hint`, the look the user last picked, wins when it fits.
pub fn detect(p: &Profile, hint: Option<&Look>) -> Option<Look> {
    if let Some(h) = hint
        && build(h).is_some_and(|b| same_drawing(&b, p))
    {
        return Some(*h);
    }
    let colors = [None, shape_color(p)];
    presets::all()
        .iter()
        .filter(|preset| same_kinds(&preset.profile.layers, &p.layers))
        .find_map(|preset| {
            let mut tries = Size::ALL.into_iter().flat_map(|size| {
                [true, false].into_iter().flat_map(move |glow| {
                    [true, false].into_iter().flat_map(move |outline| {
                        colors.into_iter().map(move |color| Look {
                            preset: preset.id,
                            color,
                            size,
                            glow,
                            outline,
                        })
                    })
                })
            });
            tries.find(|look| same_drawing(&build_from(preset, look), p))
        })
}

fn same_drawing(a: &Profile, b: &Profile) -> bool {
    a.antialias == b.antialias && a.layers == b.layers
}

fn same_kinds(a: &[Layer], b: &[Layer]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            std::mem::discriminant(&x.shape) == std::mem::discriminant(&y.shape)
                && x.rotation == y.rotation
        })
}

/// The colour every coloured layer shares, or `None` if they differ or there
/// is no coloured layer (image layers have no colour).
pub fn shape_color(p: &Profile) -> Option<Color> {
    let mut colors = p
        .layers
        .iter()
        .filter(|l| !matches!(l.shape, Shape::Image { .. }))
        .map(|l| l.color);
    let first = colors.next()?;
    colors.all(|c| c == first).then_some(first)
}

/// Gives every coloured layer the colour `color`.
pub fn recolor(p: &mut Profile, color: Color) {
    for l in coloured_mut(p) {
        l.color = color;
    }
}

fn coloured_mut(p: &mut Profile) -> impl Iterator<Item = &mut Layer> {
    p.layers
        .iter_mut()
        .filter(|l| !matches!(l.shape, Shape::Image { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::Shape;
    use crate::presets;

    const PINK: Color = Color::rgb(0xFF, 0x00, 0xFF);

    fn same_drawing(a: &Profile, b: &Profile) -> bool {
        a.layers == b.layers && a.antialias == b.antialias
    }

    #[test]
    fn natural_look_builds_the_preset_itself() {
        for preset in presets::all() {
            let built = build(&Look::of(preset.id)).unwrap_or_else(|| panic!("{}", preset.id));
            assert_eq!(built.layers, preset.profile.layers, "{}", preset.id);
        }
    }

    #[test]
    fn build_then_detect_round_trips_every_preset_and_size() {
        for preset in presets::all() {
            for size in Size::ALL {
                for color in [None, Some(PINK)] {
                    let look = Look {
                        size,
                        color,
                        ..Look::of(preset.id)
                    };
                    let mut p = build(&look).unwrap_or_else(|| panic!("{look:?}"));
                    p.name = "Anything".into();
                    p.offset = [5, -5];
                    // With the user's last pick as the hint, that pick wins.
                    assert_eq!(detect(&p, Some(&look)), Some(look), "{look:?}");
                    // Without it, some look that draws the same is found.
                    let found = detect(&p, None).unwrap_or_else(|| panic!("{look:?}"));
                    let again = build(&found).unwrap_or_else(|| panic!("{found:?}"));
                    assert!(same_drawing(&again, &p), "{look:?} -> {found:?}");
                }
            }
        }
    }

    #[test]
    fn color_none_keeps_multicolour() {
        let p = build(&Look::of("locked_chevron")).unwrap_or_else(|| panic!("preset"));
        let colours: std::collections::HashSet<_> = p.layers.iter().map(|l| l.color).collect();
        assert!(colours.len() >= 2, "{colours:?}");
        let pink = build(&Look {
            color: Some(PINK),
            ..Look::of("locked_chevron")
        })
        .unwrap_or_else(|| panic!("preset"));
        assert!(pink.layers.iter().all(|l| l.color == PINK));
    }

    #[test]
    fn glow_toggle_off_clears_all_glow() {
        let glowing = presets::all()
            .iter()
            .find(|p| p.profile.layers.iter().any(|l| l.glow.enabled))
            .unwrap_or_else(|| panic!("no glowing preset"));
        let natural = Look::of(glowing.id);
        assert!(natural.glow);
        let off = build(&Look {
            glow: false,
            ..natural
        })
        .unwrap_or_else(|| panic!("build"));
        assert!(off.layers.iter().all(|l| !l.glow.enabled));
    }

    #[test]
    fn glow_toggle_on_lights_a_plain_preset() {
        let natural = Look::of("cross_static");
        assert!(!natural.glow);
        let on = build(&Look {
            glow: true,
            ..natural
        })
        .unwrap_or_else(|| panic!("build"));
        assert!(on.layers.iter().all(|l| l.glow.enabled));
    }

    #[test]
    fn outline_toggle_off_removes_every_outline() {
        let natural = Look::of("locked_on");
        assert!(natural.outline);
        let off = build(&Look {
            outline: false,
            ..natural
        })
        .unwrap_or_else(|| panic!("build"));
        assert!(off.layers.iter().all(|l| !l.outline.enabled));
    }

    #[test]
    fn sizes_never_reach_zero() {
        for preset in presets::all() {
            let p = build(&Look {
                size: Size::Small,
                ..Look::of(preset.id)
            })
            .unwrap_or_else(|| panic!("{}", preset.id));
            p.validate()
                .unwrap_or_else(|e| panic!("{} small: {e}", preset.id));
            for l in &p.layers {
                let sizes: Vec<u32> = match &l.shape {
                    Shape::Cross(c) => vec![c.length, c.thickness],
                    Shape::Dot { radius } => vec![*radius],
                    Shape::Ring(r) => vec![r.radius, r.thickness],
                    Shape::Square { size, thickness } => vec![*size, *thickness],
                    Shape::Brackets {
                        size,
                        length,
                        thickness,
                    } => vec![*size, *length, *thickness],
                    Shape::Chevrons {
                        size, thickness, ..
                    } => vec![*size, *thickness],
                    Shape::Arrows { length, width, .. } => vec![*length, *width],
                    Shape::Image { .. } => vec![1],
                };
                assert!(sizes.iter().all(|&v| v >= 1), "{} {sizes:?}", preset.id);
            }
        }
    }

    #[test]
    fn small_and_big_scale_the_old_presets_as_before() {
        let radius = |look: Look| match build(&look).map(|p| p.layers[0].shape.clone()) {
            Some(Shape::Dot { radius }) => radius,
            other => panic!("{other:?}"),
        };
        let classic = Look::of("dot_classic");
        assert_eq!(
            radius(Look {
                size: Size::Small,
                ..classic
            }),
            1
        );
        assert_eq!(
            radius(Look {
                size: Size::Big,
                ..classic
            }),
            3
        );
    }

    #[test]
    fn unknown_preset_builds_nothing() {
        assert!(build(&Look::of("nope")).is_none());
    }

    #[test]
    fn hand_made_profile_has_no_look() {
        let mut p = build(&Look::of("dot_classic")).unwrap_or_else(|| panic!("build"));
        p.layers[0].shape = Shape::Dot { radius: 7 };
        assert_eq!(detect(&p, None), None);
    }

    #[test]
    fn palette_has_eight_named_colours() {
        assert_eq!(PALETTE.len(), 8);
        assert_eq!(PALETTE[0], ("Green", Color::rgb(0, 0xFF, 0)));
    }
}
