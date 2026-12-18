//! Frozen copy of the version-1 crosshair model (fixed cross/dot/circle/
//! square/image slots). Kept only to read old config files and share codes,
//! and, in tests, as the pixel oracle that proves migration keeps every old
//! crosshair identical. Do not change anything in here.

pub mod migrate;
pub mod model;
pub mod presets_v1;
#[cfg(test)]
pub mod render_v1;

#[cfg(test)]
mod tests {
    use super::model::*;
    use super::presets_v1;
    use crate::presets;

    const USER_V1: &str = include_str!("../../tests/fixtures/user_v1.toml");

    #[test]
    fn frozen_presets_keep_their_ids() {
        let ids: Vec<_> = presets_v1::all().iter().map(|(id, _)| *id).collect();
        let today: Vec<_> = presets::all().iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), 12);
        for id in ids {
            assert!(today.contains(&id), "{id} is gone");
        }
    }

    #[test]
    fn users_v1_file_parses_as_config_v1() {
        let v1: ConfigV1 = toml::from_str(USER_V1).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v1.version, 1);
        assert_eq!(v1.profiles.len(), 15);
        assert!(v1.profiles.iter().all(|p| !p.image.enabled));
    }

    #[test]
    fn missing_v1_fields_use_the_v0_1_0_defaults() {
        let v1: ConfigV1 = toml::from_str("version = 1").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v1, presets_v1::default_config());
        assert_eq!(v1.default_profile, "Classic Dot");
        assert_eq!(v1.profiles.len(), 12);
    }

    #[test]
    fn v1_oracle_draws_every_frozen_preset() {
        for (id, p) in presets_v1::all() {
            let r =
                super::render_v1::render_v1(&p, 1.0, None).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(r.bgra.iter().any(|&b| b != 0), "{id} is blank");
        }
    }
}
