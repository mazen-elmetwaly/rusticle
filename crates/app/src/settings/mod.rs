//! Settings mode (`rusticle.exe --settings`). Phase 3 stub: the egui
//! window arrives in Phase 5.

use crate::overlay;

/// Window title; also used to find and focus an already-open settings window.
pub const TITLE: &str = "Rusticle Settings";

pub fn run() -> anyhow::Result<()> {
    let Some(_guard) = overlay::instance::acquire_settings()? else {
        overlay::instance::focus_window(TITLE);
        return Ok(());
    };
    overlay::show_info(
        TITLE,
        "The settings window arrives in a later version.\n\n\
         For now, edit %APPDATA%\\Rusticle\\config.toml. \
         The crosshair updates as soon as you save the file.",
    );
    Ok(())
}
