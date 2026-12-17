//! Single instance via named mutexes (PLAN.md §2), per user session.

use anyhow::Context as _;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow};
use windows::core::{HSTRING, PCWSTR, w};

const OVERLAY_MUTEX: PCWSTR = w!("Local\\RusticleOverlay");
const SETTINGS_MUTEX: PCWSTR = w!("Local\\RusticleSettings");

/// Holds a named mutex for the life of the process; closed on drop.
pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateMutexW and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// `Some(guard)` if this is the only overlay, `None` if one is already running.
pub fn acquire_overlay() -> anyhow::Result<Option<InstanceGuard>> {
    acquire(OVERLAY_MUTEX)
}

/// `Some(guard)` if no settings window is open yet.
pub fn acquire_settings() -> anyhow::Result<Option<InstanceGuard>> {
    acquire(SETTINGS_MUTEX)
}

fn acquire(name: PCWSTR) -> anyhow::Result<Option<InstanceGuard>> {
    // SAFETY: default security, not initially owned (the mutex is only used
    // as a named marker); `name` is a static NUL-terminated string.
    let handle = unsafe { CreateMutexW(None, false, name) }.context("CreateMutexW")?;
    // SAFETY: reads this thread's last-error value, set by CreateMutexW above.
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let guard = InstanceGuard(handle);
    Ok(if existed { None } else { Some(guard) })
}

/// Brings the top-level window with this exact title to the foreground.
pub fn focus_window(title: &str) {
    let title = HSTRING::from(title);
    // SAFETY: `title` is a valid NUL-terminated string for the call.
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR::null(), &title) } {
        // SAFETY: `hwnd` was just returned by FindWindowW; a stale handle
        // only makes the call fail.
        let _ = unsafe { SetForegroundWindow(hwnd) };
    }
}
