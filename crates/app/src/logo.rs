//! The app logo (made by `tools/make_logo.py`).

/// 256 px PNG for the settings window.
pub const PNG: &[u8] = include_bytes!("../assets/logo.png");

/// Resource ID of the icon `build.rs` embeds in the exe (`assets/rusticle.rc`).
pub const ICON_RESOURCE: u16 = 1;
