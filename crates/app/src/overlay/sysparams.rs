//! Read-only Windows settings the settings window follows.

use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::BOOL;

/// Whether "Animation effects" (Settings → Accessibility → Visual effects) is
/// on. Animations stay on if Windows cannot be asked.
pub fn animations_enabled() -> bool {
    let mut on = BOOL::from(true);
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL through pvParam, which
    // points at `on`, a live local BOOL; uiParam must be 0 and nothing is saved.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    match result {
        Ok(()) => on.as_bool(),
        Err(e) => {
            log::debug!("SPI_GETCLIENTAREAANIMATION failed: {e}");
            true
        }
    }
}
