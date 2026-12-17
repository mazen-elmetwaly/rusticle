//! Overlay mode: a tiny layered window that shows the crosshair, plus the
//! tray icon, passive input hooks, foreground tracking and global hotkeys.
//!
//! All `unsafe` Win32 code of the app lives under this module (CLAUDE.md).
//! There is no render loop: every profile is rasterized once into a cached
//! bitmap; a weapon switch only calls `UpdateLayeredWindow`.

pub mod dialogs;
mod foreground;
mod input;
pub mod instance;
pub mod monitor;
pub mod reload;
mod tray;
mod window;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use rusticle_core::config::{Config, Profile};
use rusticle_core::hotkeys::{HotkeyAction, HotkeyMatcher};
use rusticle_core::render::{self, RgbaImage};
use rusticle_core::switcher::{Shown, Switcher};

use crate::config_file::{self, Loaded};

pub use window::show_error;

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
    let mut exe_lookup = foreground::ExeLookup::default();
    let foreground_exe = exe_lookup.exe_for_window(foreground::current_window().0 as usize);

    let mut overlay = Overlay {
        keyboard_hook: Some(input::install_keyboard()?),
        mouse_hook: None,
        _foreground_hook: foreground::install()?,
        tray: tray::Tray::new(true)?,
        cache: HashMap::new(),
        window,
        hotkeys: HotkeyMatcher::new(&config.hotkeys),
        switcher: Switcher::new(&config),
        exe_lookup,
        foreground_exe,
        applied: None,
        user_visible: true,
        data_dir,
        config,
    };
    overlay
        .switcher
        .on_foreground(overlay.foreground_exe.as_deref());
    overlay.update_mouse_hook();
    overlay.rebuild_cache().context("draw crosshairs")?;
    overlay.apply(true);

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
        } => overlay.on_app_message(msg, wparam, lparam),
        window::Wake::MessagesHandled => overlay.on_tray(),
    })
    .context("message loop")
}

/// A profile's bitmap and where its window goes.
struct Cached {
    bitmap: window::CachedBitmap,
    x: i32,
    y: i32,
}

/// Field order matters: hooks and tray are dropped before the window.
struct Overlay {
    keyboard_hook: Option<input::Hook>,
    mouse_hook: Option<input::Hook>,
    _foreground_hook: foreground::ForegroundHook,
    tray: tray::Tray,
    /// One ready-to-show bitmap per profile name.
    cache: HashMap<String, Cached>,
    window: window::OverlayWindow,
    hotkeys: HotkeyMatcher,
    switcher: Switcher,
    exe_lookup: foreground::ExeLookup,
    foreground_exe: Option<String>,
    /// What is on screen now (None = nothing applied yet).
    applied: Option<Shown>,
    /// The user's show/hide choice (tray / F8), independent of the switcher.
    user_visible: bool,
    data_dir: PathBuf,
    config: Config,
}

impl Overlay {
    fn on_app_message(&mut self, msg: u32, wparam: usize, lparam: isize) {
        if msg == input::WM_APP_FOREGROUND {
            self.foreground_exe = self.exe_lookup.exe_for_window(wparam);
            if self.switcher.on_foreground(self.foreground_exe.as_deref()) {
                self.apply(false);
            }
            return;
        }
        match input::decode(msg, wparam, lparam) {
            Some(input::InputEvent::Key { key, down }) => {
                match self.hotkeys.on_key(key, down) {
                    Some(HotkeyAction::ToggleVisible) => self.set_user_visible(!self.user_visible),
                    Some(HotkeyAction::NextProfile) => {
                        if self.switcher.next_profile() {
                            self.apply(false);
                        }
                    }
                    Some(HotkeyAction::OpenSettings) => open_settings(),
                    None => {}
                }
                if self.switcher.on_key(key, down) {
                    self.apply(false);
                }
            }
            Some(input::InputEvent::Wheel(delta)) if self.switcher.on_wheel(delta) => {
                self.apply(false);
            }
            Some(input::InputEvent::Wheel(_)) | None => {}
        }
    }

    fn on_tray(&mut self) {
        while let Some(command) = tray::Tray::next_command() {
            match command {
                tray::TrayCommand::ToggleVisible => self.set_user_visible(!self.user_visible),
                tray::TrayCommand::OpenSettings => open_settings(),
                tray::TrayCommand::Quit => window::quit(),
            }
        }
    }

    fn set_user_visible(&mut self, visible: bool) {
        self.user_visible = visible;
        self.tray.set_visible(visible);
        let has_crosshair = matches!(self.applied, Some(Shown::Profile(_)));
        self.window.set_visible(visible && has_crosshair);
    }

    /// Puts what the switcher wants on screen. Without `force`, does nothing
    /// if that is already shown.
    fn apply(&mut self, force: bool) {
        let shown = self.switcher.shown();
        if !force && self.applied.as_ref() == Some(&shown) {
            return;
        }
        match &shown {
            Shown::Hidden => self.window.set_visible(false),
            Shown::Profile(name) => match self.cache.get(name) {
                Some(c) => {
                    if let Err(e) = self.window.show_bitmap(&c.bitmap, c.x, c.y) {
                        log::warn!("show {name:?}: {e:#}");
                    }
                    self.window.set_visible(self.user_visible);
                }
                None => {
                    log::warn!("no bitmap for profile {name:?}");
                    self.window.set_visible(false);
                }
            },
        }
        self.applied = Some(shown);
    }

    /// The mouse hook is only installed when something needs mouse input,
    /// so mouse movement costs nothing otherwise.
    fn update_mouse_hook(&mut self) {
        let needed = self.hotkeys.needs_mouse() || self.switcher.needs_mouse();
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
                self.hotkeys = HotkeyMatcher::new(&config.hotkeys);
                self.switcher = Switcher::new(&config);
                self.switcher.on_foreground(self.foreground_exe.as_deref());
                self.config = config;
                self.update_mouse_hook();
                if self.keyboard_hook.is_none() {
                    self.keyboard_hook = input::install_keyboard().ok();
                }
                if let Err(e) = self.rebuild_cache() {
                    log::warn!("redraw failed: {e:#}");
                }
                self.apply(true);
            }
            Err(e) => log::warn!("config not reloaded: {e:#}"),
        }
    }

    /// Rasterizes every profile once for the primary monitor. A profile that
    /// fails is logged and skipped.
    fn rebuild_cache(&mut self) -> anyhow::Result<()> {
        let monitor = monitor::primary().context("find primary monitor")?;
        let scale = if self.config.scale_with_dpi {
            monitor.scale
        } else {
            1.0
        };
        let mut cache = HashMap::with_capacity(self.config.profiles.len());
        for profile in &self.config.profiles {
            match self.render_profile(profile, scale, &monitor.rect) {
                Ok(cached) => {
                    cache.insert(profile.name.clone(), cached);
                }
                Err(e) => log::warn!("profile {:?} not drawn: {e:#}", profile.name),
            }
        }
        self.cache = cache;
        Ok(())
    }

    fn render_profile(
        &self,
        profile: &Profile,
        scale: f32,
        screen: &windows::Win32::Foundation::RECT,
    ) -> anyhow::Result<Cached> {
        let image = self.load_image(profile);
        let rendered = render::render(profile, scale, image.as_ref())?;
        let bitmap = window::CachedBitmap::new(&rendered)?;
        let offset = profile.offset.map(|v| (v as f32 * scale).round() as i32);
        let (x, y) = monitor::centered_origin(screen, bitmap.width(), bitmap.height(), offset);
        Ok(Cached { bitmap, x, y })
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
