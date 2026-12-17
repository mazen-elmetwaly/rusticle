//! `%APPDATA%\Rusticle\config.toml`: locate, load (never crash), save atomically.
//!
//! Shared by overlay mode and (from Phase 5) settings mode. No `unsafe` here.

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use rusticle_core::config::{Config, Profile};

pub const CONFIG_FILE: &str = "config.toml";

/// `%APPDATA%\Rusticle`, created if missing.
pub fn data_dir() -> anyhow::Result<PathBuf> {
    let appdata = std::env::var_os("APPDATA").context("%APPDATA% is not set")?;
    let dir = PathBuf::from(appdata).join("Rusticle");
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    Ok(dir)
}

/// Where custom crosshair PNGs are copied to.
pub fn images_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("images")
}

/// Result of loading the config at startup.
pub enum Loaded {
    /// The file existed and is valid.
    Existing(Config),
    /// There was no file: defaults were written to disk (first run).
    Created(Config),
    /// The file is unreadable or invalid. Defaults are used in memory and the
    /// user's file is left untouched so they can fix it.
    Fallback { config: Config, reason: String },
}

impl Loaded {
    pub fn into_config(self) -> Config {
        match self {
            Self::Existing(c) | Self::Created(c) | Self::Fallback { config: c, .. } => c,
        }
    }
}

/// Loads `config.toml` from `dir`. Never fails: on any problem it falls back
/// to the default config (PLAN.md §8).
pub fn load_or_create(dir: &Path) -> Loaded {
    let path = dir.join(CONFIG_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => match Config::from_toml(&text) {
            Ok(config) => Loaded::Existing(config),
            Err(e) => Loaded::Fallback {
                config: Config::default(),
                reason: e.to_string(),
            },
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let config = Config::default();
            match save_atomic(&path, &config) {
                Ok(()) => Loaded::Created(config),
                Err(e) => Loaded::Fallback {
                    config,
                    reason: format!("could not create {}: {e:#}", path.display()),
                },
            }
        }
        Err(e) => Loaded::Fallback {
            config: Config::default(),
            reason: format!("could not read {}: {e}", path.display()),
        },
    }
}

/// Re-reads the config after a change. Unlike startup, an invalid file keeps
/// the current config instead of resetting to defaults, so a half-finished
/// hand edit doesn't wipe the crosshair.
pub fn reload(dir: &Path) -> anyhow::Result<Config> {
    let path = dir.join(CONFIG_FILE);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    Ok(Config::from_toml(&text)?)
}

/// Writes `config` to `path` via `path.tmp` + rename, so readers never see a
/// half-written file.
pub fn save_atomic(path: &Path, config: &Config) -> anyhow::Result<()> {
    let text = config.to_toml()?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("write {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("replace {}", path.display()))?;
    Ok(())
}

/// Absolute path of a profile's custom image (relative paths live in `images\`).
pub fn image_path(data_dir: &Path, profile: &Profile) -> PathBuf {
    let p = Path::new(&profile.image.path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        images_dir(data_dir).join(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rusticle-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn first_run_creates_default_file() {
        let dir = temp_dir("create");
        assert!(matches!(load_or_create(&dir), Loaded::Created(_)));
        let text = std::fs::read_to_string(dir.join(CONFIG_FILE)).expect("written");
        assert_eq!(Config::from_toml(&text).expect("valid"), Config::default());
        assert!(matches!(load_or_create(&dir), Loaded::Existing(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn broken_file_falls_back_and_is_left_alone() {
        let dir = temp_dir("broken");
        let path = dir.join(CONFIG_FILE);
        std::fs::write(&path, "version = = 1").expect("write");
        match load_or_create(&dir) {
            Loaded::Fallback { config, reason } => {
                assert_eq!(config, Config::default());
                assert!(reason.contains("TOML"), "{reason}");
            }
            _ => panic!("expected fallback"),
        }
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            "version = = 1"
        );
        assert!(reload(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_replaces_existing_file_without_leaving_tmp() {
        let dir = temp_dir("save");
        let path = dir.join(CONFIG_FILE);
        std::fs::write(&path, "old").expect("write");
        let config = Config {
            default_profile: "Big Dot".into(),
            ..Config::default()
        };
        save_atomic(&path, &config).expect("save");
        assert_eq!(reload(&dir).expect("reload").default_profile, "Big Dot");
        assert!(!dir.join("config.toml.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
