//! Overlay mode: a tiny layered window that shows the crosshair.
//!
//! All `unsafe` Win32 code of the app lives under this module (CLAUDE.md).
//! There is no render loop: the crosshair is drawn when the config changes,
//! otherwise the thread sleeps waiting for messages or a reload signal.

mod monitor;
mod reload;
mod window;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use rusticle_core::config::Config;
use rusticle_core::render::{self, RgbaImage};

use crate::config_file::{self, Loaded};

pub use window::show_error;

/// Hand edits often arrive as several writes; wait this long after the last
/// change notification before re-reading the file.
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(200);

/// Runs overlay mode until the window is closed.
pub fn run() -> anyhow::Result<()> {
    window::enable_per_monitor_dpi();

    let data_dir = config_file::data_dir()?;
    let config = match config_file::load_or_create(&data_dir) {
        Loaded::Fallback { config, reason } => {
            // Tray notification arrives with the tray in Phase 3.
            log::warn!("using default config: {reason}");
            config
        }
        loaded => loaded.into_config(),
    };

    let mut overlay = Overlay {
        window: window::OverlayWindow::create().context("create overlay window")?,
        data_dir,
        config,
    };
    overlay.redraw().context("draw crosshair")?;

    let reload_event = reload::ReloadEvent::create()?;
    let dir_watch = reload::DirWatch::new(&overlay.data_dir)?;
    let handles = [reload_event.handle(), dir_watch.handle()];

    window::run_event_loop(&handles, |wake, deadline| match wake {
        // Settings saved atomically and signalled us: reload now.
        window::Wake::Handle(0) => overlay.reload(),
        // Something in the folder changed: re-arm and debounce.
        window::Wake::Handle(_) => {
            if let Err(e) = dir_watch.rearm() {
                log::warn!("{e:#}");
            }
            *deadline = Some(Instant::now() + RELOAD_DEBOUNCE);
        }
        window::Wake::Deadline => overlay.reload(),
    })
    .context("message loop")
}

struct Overlay {
    window: window::OverlayWindow,
    data_dir: PathBuf,
    config: Config,
}

impl Overlay {
    /// Re-reads the config; on success and if anything changed, redraws.
    /// A broken file keeps the current crosshair.
    fn reload(&mut self) {
        match config_file::reload(&self.data_dir) {
            Ok(config) if config == self.config => {}
            Ok(config) => {
                self.config = config;
                if let Err(e) = self.redraw() {
                    log::warn!("redraw failed: {e:#}");
                }
            }
            Err(e) => log::warn!("config not reloaded: {e:#}"),
        }
    }

    /// Renders the default profile and places it on the primary monitor.
    fn redraw(&self) -> anyhow::Result<()> {
        let config = &self.config;
        let profile = config
            .profile(&config.default_profile)
            .with_context(|| format!("profile {:?} not found", config.default_profile))?;

        let monitor = monitor::primary().context("find primary monitor")?;
        let scale = if config.scale_with_dpi {
            monitor.scale
        } else {
            1.0
        };

        let image = self.load_image(profile);
        let rendered = render::render(profile, scale, image.as_ref())?;

        let offset = profile.offset.map(|v| (v as f32 * scale).round() as i32);
        let (x, y) =
            monitor::centered_origin(&monitor.rect, rendered.width, rendered.height, offset);
        self.window.show_pixmap(&rendered, x, y)
    }

    /// Loads the profile's custom PNG, if it has one. Failure is logged and
    /// the crosshair is drawn without the image.
    fn load_image(&self, profile: &rusticle_core::config::Profile) -> Option<RgbaImage> {
        if !profile.image.enabled {
            return None;
        }
        let path = config_file::image_path(&self.data_dir, profile);
        let decoded = std::fs::read(&path)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| Ok(render::decode_png(&bytes)?));
        match decoded {
            Ok(img) => Some(img),
            Err(e) => {
                log::warn!("image {} not loaded: {e:#}", path.display());
                None
            }
        }
    }
}
