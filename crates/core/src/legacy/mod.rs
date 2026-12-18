//! Frozen copy of the version-1 crosshair model (fixed cross/dot/circle/
//! square/image slots). Kept only to read old config files and share codes,
//! and, in tests, as the pixel oracle that proves migration keeps every old
//! crosshair identical. Do not change anything in here.

pub mod model;
pub mod presets_v1;
#[cfg(test)]
pub mod render_v1;

#[cfg(test)]
mod tests {
    use super::model::*;
    use super::presets_v1;
    use super::render_v1::render_v1;
    use crate::config;
    use crate::presets;
    use crate::render::render;

    fn outline(o: &config::Outline) -> OutlineV1 {
        OutlineV1 {
            enabled: o.enabled,
            thickness: o.thickness,
            color: o.color,
        }
    }

    /// Today's `Profile` written as a `ProfileV1` (field by field).
    fn to_v1(p: &config::Profile) -> ProfileV1 {
        ProfileV1 {
            name: p.name.clone(),
            offset: p.offset,
            antialias: p.antialias,
            cross: CrossV1 {
                enabled: p.cross.enabled,
                length: p.cross.length,
                thickness: p.cross.thickness,
                gap: p.cross.gap,
                arms: ArmsV1 {
                    top: p.cross.arms.top,
                    bottom: p.cross.arms.bottom,
                    left: p.cross.arms.left,
                    right: p.cross.arms.right,
                },
                color: p.cross.color,
                opacity: p.cross.opacity,
                outline: outline(&p.cross.outline),
            },
            dot: DotV1 {
                enabled: p.dot.enabled,
                radius: p.dot.radius,
                color: p.dot.color,
                opacity: p.dot.opacity,
                outline: outline(&p.dot.outline),
            },
            circle: CircleV1 {
                enabled: p.circle.enabled,
                radius: p.circle.radius,
                thickness: p.circle.thickness,
                color: p.circle.color,
                opacity: p.circle.opacity,
                outline: outline(&p.circle.outline),
            },
            square: SquareV1 {
                enabled: p.square.enabled,
                size: p.square.size,
                thickness: p.square.thickness,
                color: p.square.color,
                opacity: p.square.opacity,
                outline: outline(&p.square.outline),
            },
            image: ImageV1 {
                enabled: p.image.enabled,
                path: p.image.path.clone(),
                scale: p.image.scale,
            },
        }
    }

    #[test]
    fn v1_oracle_matches_current_renderer() {
        let current = presets::all();
        assert_eq!(current.len(), 12);
        for preset in &current {
            let v1 = to_v1(&preset.profile);
            for scale in [1.0, 1.25, 2.0] {
                let old = render_v1(&v1, scale, None)
                    .unwrap_or_else(|e| panic!("{} v1 render: {e}", preset.id));
                let new = render(&preset.profile, scale, None)
                    .unwrap_or_else(|e| panic!("{} render: {e}", preset.id));
                assert_eq!(old, new, "{} at {scale}", preset.id);
            }
        }
    }

    #[test]
    fn frozen_presets_equal_todays_presets() {
        let current = presets::all();
        let frozen = presets_v1::all();
        assert_eq!(frozen.len(), current.len());
        for (f, c) in frozen.iter().zip(&current) {
            assert_eq!(f.0, c.id);
            assert_eq!(f.1, to_v1(&c.profile), "{}", c.id);
        }
    }

    #[test]
    fn frozen_default_config_equals_todays_default() {
        let today = config::Config::default();
        let frozen = ConfigV1::default();
        assert_eq!(frozen.version, 1);
        assert_eq!(frozen.default_profile, today.default_profile);
        assert_eq!(frozen.display_mode, today.display_mode);
        assert_eq!(frozen.show_crosshair, today.show_crosshair);
        assert_eq!(frozen.hide_from_capture, today.hide_from_capture);
        assert_eq!(frozen.start_with_windows, today.start_with_windows);
        assert_eq!(frozen.monitor, today.monitor);
        assert_eq!(frozen.scale_with_dpi, today.scale_with_dpi);
        assert_eq!(frozen.hotkeys, today.hotkeys);
        assert_eq!(frozen.aim_action, today.aim_action);
        assert_eq!(frozen.game_rules, today.game_rules);
        let profiles: Vec<_> = today.profiles.iter().map(to_v1).collect();
        assert_eq!(frozen.profiles, profiles);
    }

    #[test]
    fn real_v1_file_parses_as_config_v1() {
        let text = config::Config::default()
            .to_toml()
            .unwrap_or_else(|e| panic!("{e}"));
        let v1: ConfigV1 = toml::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v1, ConfigV1::default());
    }
}
