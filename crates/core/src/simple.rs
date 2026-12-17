//! The simple settings page (one screen for everyone): a crosshair is a
//! built-in preset in one of a few bright colours and three sizes. The page
//! edits a handful of fixed "targets" (the main crosshair and the weapon
//! slots) and two switches. All of its rules live here; the app only draws.

use crate::config::{Color, Profile};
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
    let c = &mut p.cross;
    if c.enabled {
        at_least_1(&mut c.length);
        at_least_1(&mut c.thickness);
        c.gap = scale(c.gap, f);
    }
    if p.dot.enabled {
        at_least_1(&mut p.dot.radius);
    }
    if p.circle.enabled {
        at_least_1(&mut p.circle.radius);
        at_least_1(&mut p.circle.thickness);
    }
    if p.square.enabled {
        at_least_1(&mut p.square.size);
        at_least_1(&mut p.square.thickness);
    }
    recolor(&mut p, look.color);
    Some(p)
}

fn scale(v: u32, f: f32) -> u32 {
    // Values are at most MAX_SIZE (128), so this never overflows.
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
        built == *p
    })
}

/// The colour every enabled shape shares, or `None` if they differ or no
/// shape is on.
pub fn shape_color(p: &Profile) -> Option<Color> {
    let mut colors = shapes(p).filter(|s| s.0).map(|s| s.1);
    let first = colors.next()?;
    colors.all(|c| c == first).then_some(first)
}

/// Gives every enabled shape the colour `color`.
pub fn recolor(p: &mut Profile, color: Color) {
    for (enabled, c) in [
        (p.cross.enabled, &mut p.cross.color),
        (p.dot.enabled, &mut p.dot.color),
        (p.circle.enabled, &mut p.circle.color),
        (p.square.enabled, &mut p.square.color),
    ] {
        if enabled {
            *c = color;
        }
    }
}

fn shapes(p: &Profile) -> impl Iterator<Item = (bool, Color)> {
    [
        (p.cross.enabled, p.cross.color),
        (p.dot.enabled, p.dot.color),
        (p.circle.enabled, p.circle.color),
        (p.square.enabled, p.square.color),
    ]
    .into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Color, Profile};
    use crate::presets;

    fn look(preset: &'static str, color: Color, size: Size) -> Look {
        Look {
            preset,
            color,
            size,
        }
    }

    const PINK: Color = Color::rgb(0xFF, 0x00, 0xFF);

    #[test]
    fn medium_is_the_preset_recoloured() {
        let built = build(&look("cross_dot", PINK, Size::Medium)).unwrap();
        let mut expected = presets::by_id("cross_dot").unwrap().profile;
        expected.cross.color = PINK;
        expected.dot.color = PINK;
        assert_eq!(built.cross, expected.cross);
        assert_eq!(built.dot, expected.dot);
        assert!(!built.circle.enabled && !built.square.enabled);
    }

    #[test]
    fn small_and_big_scale_and_keep_minimums() {
        let green = Color::rgb(0, 0xFF, 0);
        let small = build(&look("dot_classic", green, Size::Small)).unwrap();
        let big = build(&look("dot_classic", green, Size::Big)).unwrap();
        assert_eq!(small.dot.radius, 1);
        assert_eq!(big.dot.radius, 3);

        let thin_small = build(&look("cross_thin", green, Size::Small)).unwrap();
        assert_eq!(thin_small.cross.thickness, 1);
        assert_eq!(thin_small.cross.length, 2);
        assert_eq!(thin_small.cross.gap, 2);
        let thin_big = build(&look("cross_thin", green, Size::Big)).unwrap();
        assert_eq!(thin_big.cross.length, 6);
        assert_eq!(thin_big.cross.thickness, 2);
        // Outlines are never scaled.
        assert_eq!(thin_big.cross.outline.thickness, 1);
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
        p.dot.radius = 7;
        assert_eq!(detect(&p, None), None);
        let mut q = presets::by_id("cross_dot").unwrap().profile;
        q.dot.color = PINK; // two colours
        assert_eq!(detect(&q, None), None);
        assert_eq!(shape_color(&q), None);
    }

    #[test]
    fn recolor_keeps_shape() {
        let mut p = presets::by_id("locked_on").unwrap().profile;
        p.circle.radius = 20;
        recolor(&mut p, PINK);
        assert_eq!(shape_color(&p), Some(PINK));
        assert_eq!(p.circle.radius, 20);
        assert_eq!(p.cross.gap, 14);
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
}
