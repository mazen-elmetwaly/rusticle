//! `%APPDATA%\Rusticle\config.toml`: locate, load (never crash), save atomically.
//!
//! Shared by overlay mode and (from Phase 5) settings mode. No `unsafe` here.

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use rusticle_core::config::Config;

pub const CONFIG_FILE: &str = "config.toml";
/// Copy of a version-1 config, written once before it is upgraded.
pub const BACKUP_V1_FILE: &str = "config.v1.bak.toml";

/// `%APPDATA%\Rusticle`, created if missing.
pub fn data_dir() -> anyhow::Result<PathBuf> {
    let appdata = std::env::var_os("APPDATA").context("%APPDATA% is not set")?;
    let dir = PathBuf::from(appdata).join("Rusticle");
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    Ok(dir)
}

/// Where the log files go. A subfolder, so log writes don't wake the
/// overlay's (non-recursive) config folder watcher.
pub fn logs_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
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
    /// The file was an older version: it was copied to `config.v1.bak.toml`
    /// and the upgraded config was written in its place.
    Migrated(Config),
    /// The file is unreadable or invalid. Defaults are used in memory and the
    /// user's file is left untouched so they can fix it.
    Fallback { config: Config, reason: String },
}

impl Loaded {
    pub fn into_config(self) -> Config {
        match self {
            Self::Existing(c)
            | Self::Created(c)
            | Self::Migrated(c)
            | Self::Fallback { config: c, .. } => c,
        }
    }
}

/// Loads `config.toml` from `dir`. Never fails: on any problem it falls back
/// to the default config (PLAN.md §8). A version-1 file is backed up to
/// `config.v1.bak.toml` (an existing backup is kept) and then upgraded.
pub fn load_or_create(dir: &Path) -> Loaded {
    let path = dir.join(CONFIG_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => match Config::load_any(&text) {
            Ok(loaded) if loaded.migrated_from.is_none() => Loaded::Existing(loaded.config),
            Ok(loaded) => match upgrade(dir, &text, &loaded.config) {
                Ok(()) => Loaded::Migrated(loaded.config),
                // Running on the upgraded config in memory is fine; the old
                // file stays as it was and is upgraded on the next start.
                Err(e) => Loaded::Fallback {
                    config: loaded.config,
                    reason: format!("could not upgrade {}: {e:#}", path.display()),
                },
            },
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

/// Backs up the old file's `text` (never over an existing backup), then
/// writes the upgraded `config` over `config.toml`.
fn upgrade(dir: &Path, text: &str, config: &Config) -> anyhow::Result<()> {
    let backup = dir.join(BACKUP_V1_FILE);
    if !backup.exists() {
        std::fs::write(&backup, text).with_context(|| format!("write {}", backup.display()))?;
    }
    save_atomic(&dir.join(CONFIG_FILE), config)
}

/// Re-reads the config after a change. Unlike startup, an invalid file keeps
/// the current config instead of resetting to defaults, so a half-finished
/// hand edit doesn't wipe the crosshair. An older version is converted in
/// memory only; the file is upgraded (with a backup) on the next start.
pub fn reload(dir: &Path) -> anyhow::Result<Config> {
    let path = dir.join(CONFIG_FILE);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    Ok(Config::load_any(&text)?.config)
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

/// Absolute path of an image layer's file (relative paths live in `images\`).
pub fn image_path(data_dir: &Path, name: &str) -> PathBuf {
    let p = Path::new(name);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        images_dir(data_dir).join(p)
    }
}

/// Copies a PNG into `images\` (PLAN.md §4.1) and returns the file name to
/// store in the profile. The file must be a PNG the renderer can read. If a
/// different file with the same name exists, ` (2)`, ` (3)`, ... is added;
/// an identical file is reused.
pub fn import_image(data_dir: &Path, src: &Path) -> anyhow::Result<String> {
    let bytes = std::fs::read(src).with_context(|| format!("read {}", src.display()))?;
    rusticle_core::render::decode_png(&bytes)
        .with_context(|| format!("{} is not a usable PNG", src.display()))?;
    let dir = images_dir(data_dir);
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "image".to_owned());
    for n in 1..1000 {
        let name = if n == 1 {
            format!("{stem}.png")
        } else {
            format!("{stem} ({n}).png")
        };
        let dest = dir.join(&name);
        match std::fs::read(&dest) {
            Ok(existing) if existing == bytes => return Ok(name),
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(&dest, &bytes)
                    .with_context(|| format!("write {}", dest.display()))?;
                return Ok(name);
            }
            Err(e) => return Err(e).with_context(|| format!("read {}", dest.display())),
        }
    }
    anyhow::bail!("too many images named {stem:?}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid 1x1 PNG with the given red value.
    fn png(red: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, 1, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("header");
        w.write_image_data(&[red, 0, 0, 255]).expect("data");
        drop(w);
        out
    }

    #[test]
    fn import_copies_reuses_and_renames() {
        let dir = temp_dir("import");
        let src_dir = dir.join("src");
        std::fs::create_dir_all(&src_dir).expect("mkdir");
        let a = src_dir.join("cross.png");
        std::fs::write(&a, png(1)).expect("write");
        assert_eq!(import_image(&dir, &a).expect("import"), "cross.png");
        assert_eq!(import_image(&dir, &a).expect("same file"), "cross.png");
        std::fs::write(&a, png(2)).expect("write");
        assert_eq!(import_image(&dir, &a).expect("changed"), "cross (2).png");
        assert_eq!(
            std::fs::read(images_dir(&dir).join("cross (2).png")).expect("copied"),
            png(2)
        );
        let bad = src_dir.join("bad.png");
        std::fs::write(&bad, b"not a png").expect("write");
        assert!(import_image(&dir, &bad).is_err());
        assert!(!images_dir(&dir).join("bad.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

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
        // A profile the default config has (since v2 it has two).
        let aim = rusticle_core::slots::AIM_PROFILE;
        let config = Config {
            default_profile: aim.into(),
            ..Config::default()
        };
        save_atomic(&path, &config).expect("save");
        assert_eq!(reload(&dir).expect("reload").default_profile, aim);
        assert!(!dir.join("config.toml.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    const V1_TEXT: &str = include_str!("../../core/tests/fixtures/user_v1.toml");

    #[test]
    fn v1_file_is_backed_up_then_upgraded() {
        let dir = temp_dir("migrate");
        std::fs::write(dir.join(CONFIG_FILE), V1_TEXT).expect("write");
        let config = match load_or_create(&dir) {
            Loaded::Migrated(c) => c,
            other => panic!("expected Migrated, got {:?}", other.into_config().version),
        };
        assert_eq!(config.version, 2);
        assert_eq!(config.profiles.len(), 15);
        let backup = std::fs::read_to_string(dir.join(BACKUP_V1_FILE)).expect("backup");
        assert_eq!(backup, V1_TEXT);
        let text = std::fs::read_to_string(dir.join(CONFIG_FILE)).expect("config");
        assert!(text.starts_with("version = 2"), "{text}");
        assert_eq!(Config::from_toml(&text).expect("v2 file"), config);
        // Second start: plain v2, nothing to migrate.
        assert!(matches!(load_or_create(&dir), Loaded::Existing(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn existing_backup_is_not_overwritten() {
        let dir = temp_dir("migrate-keep");
        std::fs::write(dir.join(BACKUP_V1_FILE), "older backup").expect("write");
        std::fs::write(dir.join(CONFIG_FILE), V1_TEXT).expect("write");
        assert!(matches!(load_or_create(&dir), Loaded::Migrated(_)));
        let backup = std::fs::read_to_string(dir.join(BACKUP_V1_FILE)).expect("backup");
        assert_eq!(backup, "older backup");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reload_reads_a_v1_file_without_writing() {
        let dir = temp_dir("reload-v1");
        std::fs::write(dir.join(CONFIG_FILE), V1_TEXT).expect("write");
        assert_eq!(reload(&dir).expect("reload").profiles.len(), 15);
        let text = std::fs::read_to_string(dir.join(CONFIG_FILE)).expect("config");
        assert_eq!(text, V1_TEXT, "reload never rewrites the file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
