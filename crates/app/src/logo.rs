//! The app logo (made by `tools/make_logo.py`).

/// 128 px PNG for the settings window and its header.
pub const PNG: &[u8] = include_bytes!("../assets/logo.png");

/// Resource ID of the icon `build.rs` embeds in the exe (`ICON_ID` there).
pub const ICON_RESOURCE: u16 = 1;
