//! Tray icon: only a launcher (PLAN.md §2): Show crosshair, Open Settings, Quit.

use anyhow::Context as _;
use rusticle_core::presets;
use rusticle_core::render;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{
    NIF_INFO, NIIF_WARNING, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};

const ID_SHOW: &str = "show";
const ID_SETTINGS: &str = "settings";
const ID_QUIT: &str = "quit";

/// tray-icon has no notification API and doesn't expose the shell id of its
/// icon (an internal per-process counter). The icon lives on its own hidden
/// window, so we find the id by asking the shell which small id exists there.
const MAX_PROBED_UID: u32 = 64;

pub enum TrayCommand {
    ToggleVisible,
    OpenSettings,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    show: CheckMenuItem,
    /// Shell id of our icon (see `MAX_PROBED_UID`); None if not found.
    uid: Option<u32>,
}

impl Tray {
    pub fn new(visible: bool) -> anyhow::Result<Self> {
        // We never read icon click events; a no-op handler stops them piling
        // up in tray-icon's channel.
        TrayIconEvent::set_event_handler(Some(|_| {}));

        let show = CheckMenuItem::with_id(ID_SHOW, "Show crosshair", true, visible, None);
        let settings = MenuItem::with_id(ID_SETTINGS, "Open Settings", true, None);
        let quit = MenuItem::with_id(ID_QUIT, "Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[&show, &settings, &PredefinedMenuItem::separator(), &quit])
            .context("build tray menu")?;

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Rusticle")
            .with_icon(app_icon()?)
            .build()
            .context("create tray icon")?;
        let uid = find_uid(hwnd_of(&icon));
        if uid.is_none() {
            log::warn!("tray icon id not found; notifications are off");
        }
        Ok(Self { icon, show, uid })
    }

    /// Keeps the "Show crosshair" tick in sync with the real state.
    pub fn set_visible(&self, visible: bool) {
        self.show.set_checked(visible);
    }

    /// Shows a Windows notification from the tray icon (PLAN.md §8: e.g. a
    /// broken config). Failure is only logged.
    pub fn notify(&self, title: &str, text: &str) {
        let Some(uid) = self.uid else {
            log::warn!("{title}: {text}");
            return;
        };
        let mut data = NOTIFYICONDATAW {
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_WARNING,
            ..icon_data(hwnd_of(&self.icon), uid)
        };
        copy_wide(&mut data.szInfoTitle, title);
        copy_wide(&mut data.szInfo, text);
        // SAFETY: `data` is fully initialised with its size set and lives for
        // the call; hWnd/uID name the icon tray-icon added for this process.
        if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.as_bool() {
            log::warn!("tray notification not shown: {title}: {text}");
        }
    }

    /// Next pending menu command, if any. Called after window messages were
    /// handled (menu clicks arrive as messages), so this never polls.
    pub fn next_command() -> Option<TrayCommand> {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let command = match event.id().0.as_str() {
                ID_SHOW => TrayCommand::ToggleVisible,
                ID_SETTINGS => TrayCommand::OpenSettings,
                ID_QUIT => TrayCommand::Quit,
                _ => continue,
            };
            return Some(command);
        }
        None
    }
}

fn hwnd_of(icon: &TrayIcon) -> HWND {
    HWND(icon.window_handle() as _)
}

fn icon_data(hwnd: HWND, uid: u32) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: uid,
        ..Default::default()
    }
}

/// The shell id of the icon on `hwnd`: an `NIM_MODIFY` that changes nothing
/// (no flags) only succeeds for an icon that exists.
fn find_uid(hwnd: HWND) -> Option<u32> {
    (0..=MAX_PROBED_UID).find(|&uid| {
        let data = icon_data(hwnd, uid);
        // SAFETY: `data` is initialised with its size set and outlives the
        // call; with no flags set the shell changes nothing.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.as_bool()
    })
}

/// Copies `text` into a fixed UTF-16 buffer, truncated and NUL-terminated.
fn copy_wide(dst: &mut [u16], text: &str) {
    let max = dst.len().saturating_sub(1);
    let mut n = 0;
    for (slot, unit) in dst.iter_mut().zip(text.encode_utf16().take(max)) {
        *slot = unit;
        n += 1;
    }
    if let Some(end) = dst.get_mut(n) {
        *end = 0;
    }
}

/// The app logo from the exe's resources (no decoding, so it costs the
/// overlay nothing). Falls back to the Static Cross preset, drawn by our own
/// renderer, when the exe was built without the icon.
fn app_icon() -> anyhow::Result<Icon> {
    match Icon::from_resource(crate::logo::ICON_RESOURCE, None) {
        Ok(icon) => return Ok(icon),
        Err(e) => log::warn!("app icon resource not loaded: {e}"),
    }
    let profile = presets::by_id("cross_static")
        .context("cross_static preset missing")?
        .profile;
    let rendered = render::render(&profile, 1.0, None)?;
    Icon::from_rgba(rendered.to_straight_rgba(), rendered.width, rendered.height)
        .context("tray icon image")
}
