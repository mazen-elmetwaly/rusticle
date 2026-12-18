//! Converts version-1 profiles and configs to the layer model.
//!
//! Each enabled v1 slot becomes one layer, in the v1 renderer's draw order
//! (image, square, circle, cross, dot), so the layer renderer draws the
//! same pixels.

use super::model::{ArmsV1, ConfigV1, OutlineV1, ProfileV1};
use crate::config::{Arms, CONFIG_VERSION, Color, Config, Outline, Profile};
use crate::layers::{CrossShape, Glow, Layer, RingShape, Rotation, Shape, Tip};

fn outline(o: &OutlineV1) -> Outline {
    Outline {
        enabled: o.enabled,
        thickness: o.thickness,
        color: o.color,
    }
}

fn arms(a: &ArmsV1) -> Arms {
    Arms {
        top: a.top,
        bottom: a.bottom,
        left: a.left,
        right: a.right,
    }
}

fn layer(shape: Shape, color: Color, opacity: f32, o: &OutlineV1) -> Layer {
    Layer {
        color,
        opacity,
        outline: outline(o),
        glow: Glow::default(),
        rotation: Rotation::None,
        shape,
    }
}

/// Converts one v1 profile. Old profiles become Saved crosshairs.
pub fn profile_from_v1(p: &ProfileV1) -> Profile {
    let mut layers = Vec::new();
    if p.image.enabled {
        layers.push(Layer {
            shape: Shape::Image {
                path: p.image.path.clone(),
                scale: p.image.scale,
            },
            ..Layer::default()
        });
    }
    let s = &p.square;
    if s.enabled {
        layers.push(layer(
            Shape::Square {
                size: s.size,
                thickness: s.thickness,
            },
            s.color,
            s.opacity,
            &s.outline,
        ));
    }
    let c = &p.circle;
    if c.enabled {
        layers.push(layer(
            Shape::Ring(RingShape {
                radius: c.radius,
                thickness: c.thickness,
                segments: 0,
                segment_gap: 0,
            }),
            c.color,
            c.opacity,
            &c.outline,
        ));
    }
    let x = &p.cross;
    if x.enabled {
        layers.push(layer(
            Shape::Cross(CrossShape {
                length: x.length,
                thickness: x.thickness,
                gap: x.gap,
                arms: arms(&x.arms),
                tip: Tip::Flat,
            }),
            x.color,
            x.opacity,
            &x.outline,
        ));
    }
    let d = &p.dot;
    if d.enabled {
        layers.push(layer(
            Shape::Dot { radius: d.radius },
            d.color,
            d.opacity,
            &d.outline,
        ));
    }
    Profile {
        name: p.name.clone(),
        offset: p.offset,
        antialias: p.antialias,
        saved: true,
        layers,
    }
}

/// Converts a whole v1 config. Everything but the profiles carries over as is.
pub fn config_from_v1(c: ConfigV1) -> Config {
    Config {
        version: CONFIG_VERSION,
        default_profile: c.default_profile,
        display_mode: c.display_mode,
        show_crosshair: c.show_crosshair,
        hide_from_capture: c.hide_from_capture,
        start_with_windows: c.start_with_windows,
        monitor: c.monitor,
        scale_with_dpi: c.scale_with_dpi,
        hotkeys: c.hotkeys,
        aim_action: c.aim_action,
        game_rules: c.game_rules,
        profiles: c.profiles.iter().map(profile_from_v1).collect(),
    }
}

/// The v0.1.0 first-run config (12 profiles, Fortnite rule), upgraded.
/// Tests of profile editing and switching use it as a well-known fixture.
#[cfg(test)]
pub(crate) fn old_default_config() -> Config {
    config_from_v1(super::presets_v1::default_config())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, HIDDEN_PROFILE};
    use crate::layers::Shape;
    use crate::legacy::model::ConfigV1;

    const USER_V1: &str = include_str!("../../tests/fixtures/user_v1.toml");

    fn kinds(p: &crate::config::Profile) -> Vec<&'static str> {
        p.layers
            .iter()
            .map(|l| match l.shape {
                Shape::Image { .. } => "image",
                Shape::Square { .. } => "square",
                Shape::Ring(_) => "ring",
                Shape::Cross(_) => "cross",
                Shape::Dot { .. } => "dot",
                _ => "other",
            })
            .collect()
    }

    #[test]
    fn migrates_users_real_config() {
        let v1: ConfigV1 = toml::from_str(USER_V1).unwrap_or_else(|e| panic!("{e}"));
        let loaded = Config::load_any(USER_V1).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(loaded.migrated_from, Some(1));
        let c = &loaded.config;
        assert_eq!(c.version, 2);
        assert_eq!(c.profiles.len(), 15);
        assert_eq!(c.default_profile, "My Crosshair");
        assert!(!c.show_crosshair);
        assert_eq!(c.hotkeys, v1.hotkeys);
        assert_eq!(c.aim_action, v1.aim_action);
        assert_eq!(c.aim_action.switch_to, "Micro Dot (ADS)");
        assert_eq!(c.game_rules, v1.game_rules);
        assert_eq!(c.game_rules[0].bindings[5].profile, HIDDEN_PROFILE);
        for (new, old) in c.profiles.iter().zip(&v1.profiles) {
            assert_eq!(new.name, old.name);
            assert_eq!(new.offset, old.offset);
            assert_eq!(new.antialias, old.antialias);
            assert!(new.saved, "{}", new.name);
            let mut want = Vec::new();
            for (on, kind) in [
                (old.image.enabled, "image"),
                (old.square.enabled, "square"),
                (old.circle.enabled, "ring"),
                (old.cross.enabled, "cross"),
                (old.dot.enabled, "dot"),
            ] {
                if on {
                    want.push(kind);
                }
            }
            assert_eq!(kinds(new), want, "{}", new.name);
        }
        // "Cross + Dot (AR)" in the user's file: top arm off, dot disabled.
        let ar = c
            .profile("Cross + Dot (AR)")
            .unwrap_or_else(|| panic!("AR"));
        assert_eq!(kinds(ar), ["cross"]);
        match &ar.layers[0].shape {
            Shape::Cross(cs) => {
                assert!(!cs.arms.top && cs.arms.left);
                assert_eq!((cs.length, cs.thickness, cs.gap), (4, 3, 4));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn migrated_layers_keep_colour_opacity_and_outline() {
        let v1 = crate::legacy::presets_v1::all();
        let (_, micro) = v1
            .iter()
            .find(|(id, _)| *id == "dot_micro")
            .unwrap_or_else(|| panic!("micro"));
        let p = profile_from_v1(micro);
        let l = &p.layers[0];
        assert_eq!(l.color, micro.dot.color);
        assert!((l.opacity - 0.9).abs() < 1e-6);
        assert_eq!(l.outline.enabled, micro.dot.outline.enabled);
        assert_eq!(l.outline.thickness, micro.dot.outline.thickness);
        assert!(!l.glow.enabled);
    }

    #[test]
    fn disabled_image_with_empty_path_is_dropped() {
        let v1: ConfigV1 = toml::from_str(USER_V1).unwrap_or_else(|e| panic!("{e}"));
        assert!(v1.profiles.iter().all(|p| !p.image.enabled));
        let c = config_from_v1(v1);
        assert!(c.profiles.iter().all(|p| p.image_layer().is_none()));
    }

    #[test]
    fn every_old_preset_renders_identically() {
        use crate::legacy::render_v1::render_v1;
        use crate::render::render;
        for (id, v1) in crate::legacy::presets_v1::all() {
            let p = profile_from_v1(&v1);
            for scale in [1.0, 1.25, 2.0] {
                let old = render_v1(&v1, scale, None).unwrap_or_else(|e| panic!("{id}: {e}"));
                let new = render(&p, scale, None).unwrap_or_else(|e| panic!("{id}: {e}"));
                assert_eq!(old, new, "{id} at {scale}");
            }
        }
    }

    #[test]
    fn users_real_config_renders_identically() {
        use crate::legacy::render_v1::render_v1;
        use crate::render::render;
        let v1: ConfigV1 = toml::from_str(USER_V1).unwrap_or_else(|e| panic!("{e}"));
        for old in &v1.profiles {
            let new = profile_from_v1(old);
            for scale in [1.0, 1.5] {
                let a = render_v1(old, scale, None).unwrap_or_else(|e| panic!("{e}"));
                let b = render(&new, scale, None).unwrap_or_else(|e| panic!("{e}"));
                assert_eq!(a, b, "{} at {scale}", old.name);
            }
        }
    }

    #[test]
    fn old_image_profile_renders_identically() {
        use crate::legacy::model::ImageV1;
        use crate::legacy::render_v1::render_v1;
        use crate::render::{RgbaImage, render};
        let img = RgbaImage {
            width: 5,
            height: 3,
            rgba: [200, 10, 30, 180].repeat(15),
        };
        let (_, mut v1) = crate::legacy::presets_v1::all().remove(8); // Locked On
        v1.image = ImageV1 {
            enabled: true,
            path: "x.png".into(),
            scale: 2.5,
        };
        let p = profile_from_v1(&v1);
        for scale in [1.0, 1.25] {
            let a = render_v1(&v1, scale, Some(&img)).unwrap_or_else(|e| panic!("{e}"));
            let b = render(&p, scale, Some(&img)).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(a, b, "at {scale}");
        }
    }
}
