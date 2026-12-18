//! Overlay mode: a tiny layered window that shows the crosshair, plus the
//! tray icon, passive input hooks, foreground tracking and global hotkeys.
//!
//! All `unsafe` Win32 code of the app lives under this module (CLAUDE.md).
//! There is no render loop: every profile is rasterized once into a cached
//! bitmap; a weapon switch only calls `UpdateLayeredWindow`.

mod autostart;
pub mod dialogs;
mod foreground;
pub mod fullscreen;
mod input;
pub mod instance;
pub mod monitor;
pub mod reload;
#[expect(dead_code, reason = "the Volt settings window reads it from Task 8")]
pub mod sysparams;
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
/// Resolution / DPI / monitor changes arrive as a burst of messages; redraw
/// once the burst is over.
const DISPLAY_DEBOUNCE: Duration = Duration::from_millis(300);
/// A game often switches to exclusive fullscreen a moment after it gets
/// focus, so the fullscreen check runs once more this long after focus.
const FULLSCREEN_RECHECK: Duration = Duration::from_secs(5);

/// Runs overlay mode until Quit. `_instance` keeps the single-instance
/// mutex held for as long as the overlay runs.
pub fn run(_instance: instance::InstanceGuard) -> anyhow::Result<()> {
    window::enable_per_monitor_dpi();

    let data_dir = config_file::data_dir()?;
    let mut startup_problem = None;
    let config = match config_file::load_or_create(&data_dir) {
        Loaded::Fallback { config, reason } => {
            log::warn!("using default config: {reason}");
            startup_problem = Some(reason);
            config
        }
        Loaded::Migrated(config) => {
            log::info!(
                "config upgraded to version {}; the old file is kept as {}",
                config.version,
                config_file::BACKUP_V1_FILE
            );
            config
        }
        loaded => loaded.into_config(),
    };

    let window = window::OverlayWindow::create().context("create overlay window")?;
    input::set_target(window.hwnd());
    let mut exe_lookup = foreground::ExeLookup::default();
    let foreground_exe = exe_lookup.exe_for_window(foreground::current_window().0 as usize);

    let show = config.show_crosshair;
    let mut overlay = Overlay {
        keyboard_hook: Some(input::install_keyboard()?),
        mouse_hook: None,
        _foreground_hook: foreground::install()?,
        tray: tray::Tray::new(show)?,
        cache: HashMap::new(),
        window,
        hotkeys: HotkeyMatcher::new(&config.hotkeys),
        switcher: Switcher::new(&config),
        exe_lookup,
        foreground_exe,
        applied: None,
        user_visible: show,
        monitor: None,
        notified: None,
        fullscreen_warned: false,
        fullscreen_recheck: None,
        data_dir,
        config,
    };
    overlay.apply_system_settings(None);
    if let Some(reason) = startup_problem {
        overlay.notify_config_problem(&reason, true);
    }
    overlay
        .switcher
        .on_foreground(overlay.foreground_exe.as_deref());
    overlay.update_mouse_hook();
    overlay.rebuild_cache().context("draw crosshairs")?;
    overlay.apply(true);

    let reload_event = reload::ReloadEvent::create()?;
    let dir_watch = reload::DirWatch::new(&overlay.data_dir)?;
    let handles = [reload_event.handle(), dir_watch.handle()];

    // Two debounce timers share the loop's single deadline.
    let mut reload_due: Option<Instant> = None;
    let mut display_due: Option<Instant> = None;
    window::run_event_loop(&handles, |wake, deadline| {
        match wake {
            // Settings saved atomically and signalled us: reload now.
            window::Wake::Handle(0) => {
                reload_due = None;
                overlay.reload();
            }
            // Something in the folder changed: re-arm and debounce.
            window::Wake::Handle(_) => {
                if let Err(e) = dir_watch.rearm() {
                    log::warn!("{e:#}");
                }
                reload_due = Some(Instant::now() + RELOAD_DEBOUNCE);
            }
            window::Wake::Deadline => {
                let now = Instant::now();
                if reload_due.is_some_and(|d| d <= now) {
                    reload_due = None;
                    overlay.reload();
                }
                if display_due.is_some_and(|d| d <= now) {
                    display_due = None;
                    overlay.on_display_change();
                }
                if overlay.fullscreen_recheck.is_some_and(|d| d <= now) {
                    overlay.fullscreen_recheck = None;
                    overlay.check_exclusive_fullscreen();
                }
            }
            window::Wake::App {
                msg: window::WM_APP_DISPLAY,
                ..
            } => display_due = Some(Instant::now() + DISPLAY_DEBOUNCE),
            window::Wake::App {
                msg,
                wparam,
                lparam,
            } => overlay.on_app_message(msg, wparam, lparam),
            window::Wake::MessagesHandled => overlay.on_tray(),
        }
        *deadline = [reload_due, display_due, overlay.fullscreen_recheck]
            .into_iter()
            .flatten()
            .min();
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
    /// The user's show/hide choice (settings switch, tray, F8), independent
    /// of the switcher.
    user_visible: bool,
    /// The monitor the cache was drawn for; a display change that leaves it
    /// the same (same bounds and scale) needs no redraw.
    monitor: Option<monitor::Monitor>,
    /// Last config problem shown as a notification (shown once until fixed).
    notified: Option<String>,
    /// The exclusive-fullscreen warning is shown once per session.
    fullscreen_warned: bool,
    /// One delayed re-check after a game gets focus.
    fullscreen_recheck: Option<Instant>,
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
            self.fullscreen_recheck = None;
            if !self.fullscreen_warned && self.game_focused() {
                self.check_exclusive_fullscreen();
                if !self.fullscreen_warned {
                    self.fullscreen_recheck = Some(Instant::now() + FULLSCREEN_RECHECK);
                }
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
            Ok(config) if config == self.config => self.notified = None,
            Ok(config) => {
                self.notified = None;
                let previous = std::mem::replace(&mut self.config, config);
                self.apply_system_settings(Some(&previous));
                // The settings ON/OFF switch; F8 and the tray still toggle
                // at runtime without touching the file.
                if previous.show_crosshair != self.config.show_crosshair {
                    self.user_visible = self.config.show_crosshair;
                    self.tray.set_visible(self.user_visible);
                }
                self.hotkeys = HotkeyMatcher::new(&self.config.hotkeys);
                self.switcher = Switcher::new(&self.config);
                self.switcher.on_foreground(self.foreground_exe.as_deref());
                self.update_mouse_hook();
                if self.keyboard_hook.is_none() {
                    self.keyboard_hook = input::install_keyboard().ok();
                }
                if let Err(e) = self.rebuild_cache() {
                    log::warn!("redraw failed: {e:#}");
                }
                self.apply(true);
            }
            Err(e) => {
                log::warn!("config not reloaded: {e:#}");
                self.notify_config_problem(&format!("{e:#}"), false);
            }
        }
    }

    /// Applies the settings that live outside the crosshair bitmaps (capture
    /// exclusion, autostart). `previous` is the config before a reload, so
    /// unchanged settings are left alone; `None` applies everything.
    fn apply_system_settings(&mut self, previous: Option<&Config>) {
        let c = &self.config;
        if previous.is_none_or(|p| p.hide_from_capture != c.hide_from_capture) {
            match self.window.set_exclude_from_capture(c.hide_from_capture) {
                Ok(()) => log::info!("hide from capture: {}", c.hide_from_capture),
                Err(e) => log::warn!("hide from capture not applied: {e:#}"),
            }
        }
        if previous.is_none_or(|p| p.start_with_windows != c.start_with_windows) {
            let result = std::env::current_exe()
                .map_err(anyhow::Error::from)
                .and_then(|exe| autostart::sync(c.start_with_windows, &exe));
            if let Err(e) = result {
                log::warn!("start with Windows not applied: {e:#}");
            }
        }
    }

    /// Tells the user (once per distinct problem) that config.toml is broken.
    fn notify_config_problem(&mut self, reason: &str, using_defaults: bool) {
        if self.notified.as_deref() == Some(reason) {
            return;
        }
        self.notified = Some(reason.to_owned());
        let what = if using_defaults {
            "Using the default crosshairs."
        } else {
            "Keeping the current crosshairs."
        };
        self.tray.notify(
            "Rusticle: config.toml has a problem",
            &format!("{what} {reason}"),
        );
    }

    /// True if the focused window belongs to an enabled game rule's exe.
    fn game_focused(&self) -> bool {
        let Some(exe) = self.foreground_exe.as_deref() else {
            return false;
        };
        self.config
            .game_rules
            .iter()
            .filter(|r| r.enabled)
            .flat_map(|r| &r.exes)
            .any(|e| e.eq_ignore_ascii_case(exe))
    }

    /// PLAN.md §4.6: a game in true exclusive fullscreen hides normal
    /// overlays. Warn once per session, while that game is focused.
    fn check_exclusive_fullscreen(&mut self) {
        if self.fullscreen_warned || !self.game_focused() {
            return;
        }
        if fullscreen::exclusive_fullscreen_running() {
            self.fullscreen_warned = true;
            log::warn!("game is in exclusive fullscreen; overlay may be hidden");
            self.tray.notify(
                "Crosshair may be hidden",
                "The game is in exclusive fullscreen. In Rusticle settings, open More \
                 settings → General → Check fullscreen, or play in Windowed Fullscreen.",
            );
        }
    }

    /// Re-centres and redraws after a resolution, DPI or monitor change,
    /// but only if the chosen monitor's bounds or scale really changed.
    fn on_display_change(&mut self) {
        match monitor::chosen(&self.config.monitor) {
            Ok(m) if Some(m) == self.monitor => {}
            Ok(m) => {
                log::info!("display changed: {:?}, scale {}", m.rect, m.scale);
                if let Err(e) = self.rebuild_cache() {
                    log::warn!("redraw failed: {e:#}");
                }
                self.apply(true);
            }
            Err(e) => log::warn!("display change: {e:#}"),
        }
    }

    /// Rasterizes every profile once for the chosen monitor. A profile that
    /// fails is logged and skipped.
    fn rebuild_cache(&mut self) -> anyhow::Result<()> {
        let monitor = monitor::chosen(&self.config.monitor).context("find monitor")?;
        self.monitor = Some(monitor);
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
        let (name, _) = profile.image_layer()?;
        let path = config_file::image_path(&self.data_dir, name);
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
