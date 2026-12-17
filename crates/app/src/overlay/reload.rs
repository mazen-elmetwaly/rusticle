//! Hot reload triggers (PLAN.md §2): the named event `Global\RusticleReload`
//! (signalled by settings mode after an atomic save) and a change
//! notification on the config folder (hand edits). Both are kernel objects
//! the message loop waits on, so nothing polls.

use std::path::Path;

use anyhow::Context as _;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows::Win32::System::Threading::{CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SetEvent};
use windows::core::{HSTRING, w};

/// Auto-reset named event that wakes the overlay to reload its config.
pub struct ReloadEvent(HANDLE);

impl ReloadEvent {
    /// Opens or creates the event. Tries the `Global\` namespace first and
    /// falls back to `Local\` if the session isn't allowed to use it.
    pub fn create() -> anyhow::Result<Self> {
        // SAFETY: default security, auto-reset, initially unsignalled; the
        // name is a static NUL-terminated string.
        let global = unsafe { CreateEventW(None, false, false, w!("Global\\RusticleReload")) };
        let handle = match global {
            Ok(h) => h,
            Err(global_err) => {
                log::warn!("Global\\RusticleReload unavailable ({global_err}); using Local\\");
                // SAFETY: as above.
                unsafe { CreateEventW(None, false, false, w!("Local\\RusticleReload")) }
                    .context("CreateEventW(RusticleReload)")?
            }
        };
        Ok(Self(handle))
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for ReloadEvent {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateEventW and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Wakes a running overlay so it reloads the config right away (settings
/// mode calls this after each save). Returns `false` if no overlay is
/// running; the folder watcher would still catch the change.
pub fn signal_overlay() -> bool {
    for name in [w!("Global\\RusticleReload"), w!("Local\\RusticleReload")] {
        // SAFETY: the name is a static NUL-terminated string; we only ask for
        // the right to signal the event.
        let Ok(handle) = (unsafe { OpenEventW(EVENT_MODIFY_STATE, false, name) }) else {
            continue;
        };
        // SAFETY: `handle` is a live event handle opened with EVENT_MODIFY_STATE.
        let signalled = unsafe { SetEvent(handle) }.is_ok();
        // SAFETY: closes the handle opened above, exactly once.
        let _ = unsafe { CloseHandle(handle) };
        if signalled {
            return true;
        }
    }
    false
}

/// Change notification on one folder (not recursive).
pub struct DirWatch(HANDLE);

impl DirWatch {
    pub fn new(dir: &Path) -> anyhow::Result<Self> {
        let path = HSTRING::from(dir.as_os_str());
        // SAFETY: `path` is a valid NUL-terminated wide string for the call.
        let handle = unsafe {
            FindFirstChangeNotificationW(
                &path,
                false,
                FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_SIZE,
            )
        }
        .with_context(|| format!("watch {}", dir.display()))?;
        Ok(Self(handle))
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }

    /// Re-arms the notification after it fired.
    pub fn rearm(&self) -> anyhow::Result<()> {
        // SAFETY: the handle is a live change-notification handle owned by self.
        unsafe { FindNextChangeNotification(self.0) }.context("FindNextChangeNotification")
    }
}

impl Drop for DirWatch {
    fn drop(&mut self) {
        // SAFETY: the handle came from FindFirstChangeNotificationW and is closed once.
        let _ = unsafe { FindCloseChangeNotification(self.0) };
    }
}
