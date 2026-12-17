//! Overlay mode: a tiny layered window that shows the crosshair, plus the
//! tray icon, passive input hooks and global hotkeys.
//!
//! All `unsafe` Win32 code of the app lives under this module (CLAUDE.md).
//! There is no render loop: the crosshair is drawn when something changes,
//! otherwise the thread sleeps waiting for messages or a reload signal.

mod input;
pub mod instance;
mod monitor;
mod reload;
mod tray;
mod window;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use rusticle_core::config::{Config, Profile};
use rusticle_core::hotkeys::{HotkeyAction, HotkeyMatcher};
use rusticle_core::render::{self, RgbaImage};

use crate::config_file::{self, Loaded};

pub use window::{show_error, show_info};

/// Hand edits often arrive as several writes; wait this long after the last
/// change notification before re-reading the file.
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(200);

/// Runs overlay mode until Quit. `_instance` keeps the single-instance
/// mutex held for as long as the overlay runs.
pub fn run(_instance: instance::InstanceGuard) -> anyhow::Result<()> {
    window::enable_per_monitor_dpi();

    let data_dir = config_file::data_dir()?;
    let config = match config_file::load_or_create(&data_dir) {
        Loaded::Fallback { config, reason } => {
            // A tray balloon for this arrives with notifications in Phase 6.
            log::warn!("using default config: {reason}");
            config
        }
        loaded => loaded.into_config(),
    };

    let window = window::OverlayWindow::create().context("create overlay window")?;
    input::set_target(window.hwnd());
    let mut overlay = Overlay {
        keyboard_hook: Some(input::install_keyboard()?),
        mouse_hook: None,
        tray: tray::Tray::new(true)?,
        window,
        hotkeys: HotkeyMatcher::new(&config.hotkeys),
        active: config.default_profile.clone(),
        visible: true,
        data_dir,
        config,
    };
    overlay.update_mouse_hook();
    overlay.redraw().context("draw crosshair")?;
    overlay.window.set_visible(true);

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
        window::Wake::App {
            msg,
            wparam,
            lparam,
        } => overlay.on_input(msg, wparam, lparam),
        window::Wake::MessagesHandled => overlay.on_tray(),
    })
    .context("message loop")
}

/// Field order matters: hooks and tray are dropped before the window.
struct Overlay {
    keyboard_hook: Option<input::Hook>,
    mouse_hook: Option<input::Hook>,
    tray: tray::Tray,
    window: window::OverlayWindow,
    hotkeys: HotkeyMatcher,
    /// Name of the profile currently shown (changes with "next profile").
    active: String,
    visible: bool,
    data_dir: PathBuf,
    config: Config,
}

impl Overlay {
    fn on_input(&mut self, msg: u32, wparam: usize, lparam: isize) {
        let Some(input::InputEvent::Key { key, down }) = input::decode(msg, wparam, lparam) else {
            return; // wheel tracking arrives with the switcher in Phase 4
        };
        match self.hotkeys.on_key(key, down) {
            Some(HotkeyAction::ToggleVisible) => self.set_visible(!self.visible),
            Some(HotkeyAction::NextProfile) => self.next_profile(),
            Some(HotkeyAction::OpenSettings) => open_settings(),
            None => {}
        }
    }

    fn on_tray(&mut self) {
        while let Some(command) = tray::Tray::next_command() {
            match command {
                tray::TrayCommand::ToggleVisible => self.set_visible(!self.visible),
                tray::TrayCommand::OpenSettings => open_settings(),
                tray::TrayCommand::Quit => window::quit(),
            }
        }
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.window.set_visible(visible);
        self.tray.set_visible(visible);
    }

    /// Shows the profile after the active one (wrapping around).
    fn next_profile(&mut self) {
        let profiles = &self.config.profiles;
        let current = profiles.iter().position(|p| p.name == self.active);
        let next = current.map_or(0, |i| (i + 1) % profiles.len());
        if let Some(profile) = profiles.get(next) {
            self.active = profile.name.clone();
            if let Err(e) = self.redraw() {
                log::warn!("redraw failed: {e:#}");
            }
        }
    }

    /// The mouse hook is only installed when something needs mouse input,
    /// so mouse movement costs nothing otherwise.
    fn update_mouse_hook(&mut self) {
        let config = &self.config;
        let needed = self.hotkeys.needs_mouse()
            || config.aim_action.enabled
            || config
                .game_rules
                .iter()
                .any(|r| r.enabled && r.track_mouse_wheel);
        match (needed, self.mouse_hook.is_some()) {
            (true, false) => match input::install_mouse() {
                Ok(hook) => self.mouse_hook = Some(hook),
                Err(e) => log::warn!("{e:#}"),
            },
            (false, true) => self.mouse_hook = None,
            _ => {}
        }
    }

    /// Re-reads the config; on success and if anything changed, applies it.
    /// A broken file keeps the current state.
    fn reload(&mut self) {
        match config_file::reload(&self.data_dir) {
            Ok(config) if config == self.config => {}
            Ok(config) => {
                let default_changed = config.default_profile != self.config.default_profile;
                if default_changed || config.profile(&self.active).is_none() {
                    self.active = config.default_profile.clone();
                }
                self.hotkeys = HotkeyMatcher::new(&config.hotkeys);
                self.config = config;
                self.update_mouse_hook();
                if self.keyboard_hook.is_none() {
                    self.keyboard_hook = input::install_keyboard().ok();
                }
                if let Err(e) = self.redraw() {
                    log::warn!("redraw failed: {e:#}");
                }
            }
            Err(e) => log::warn!("config not reloaded: {e:#}"),
        }
    }

    /// Renders the active profile and places it on the primary monitor.
    fn redraw(&self) -> anyhow::Result<()> {
        let config = &self.config;
        let profile = config
            .profile(&self.active)
            .or_else(|| config.profile(&config.default_profile))
            .with_context(|| format!("profile {:?} not found", self.active))?;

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
        self.window.set_pixmap(&rendered, x, y)
    }

    /// Loads the profile's custom PNG, if it has one. Failure is logged and
    /// the crosshair is drawn without the image.
    fn load_image(&self, profile: &Profile) -> Option<RgbaImage> {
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

fn open_settings() {
    if let Err(e) = crate::launch_settings() {
        log::warn!("could not open settings: {e:#}");
    }
}
