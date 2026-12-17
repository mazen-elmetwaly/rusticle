//! Tray icon: only a launcher (PLAN.md §2): Show crosshair, Open Settings, Quit.

use anyhow::Context as _;
use rusticle_core::presets;
use rusticle_core::render;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

const ID_SHOW: &str = "show";
const ID_SETTINGS: &str = "settings";
const ID_QUIT: &str = "quit";

pub enum TrayCommand {
    ToggleVisible,
    OpenSettings,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    show: CheckMenuItem,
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
        Ok(Self { _icon: icon, show })
    }

    /// Keeps the "Show crosshair" tick in sync with the real state.
    pub fn set_visible(&self, visible: bool) {
        self.show.set_checked(visible);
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

/// The tray icon is the Static Cross preset, drawn by our own renderer.
fn app_icon() -> anyhow::Result<Icon> {
    let profile = presets::by_id("cross_static")
        .context("cross_static preset missing")?
        .profile;
    let rendered = render::render(&profile, 1.0, None)?;
    // Premultiplied BGRA -> straight RGBA.
    let mut rgba = rendered.bgra;
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let a = u16::from(p[3]);
        for c in &mut p[..3] {
            *c = (u16::from(*c) * 255 + a / 2)
                .checked_div(a)
                .map_or(0, |v| v.min(255) as u8);
        }
    }
    Icon::from_rgba(rgba, rendered.width, rendered.height).context("tray icon image")
}
