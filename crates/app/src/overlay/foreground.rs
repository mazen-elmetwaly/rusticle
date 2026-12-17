//! Foreground exe tracking (PLAN.md §3, §7).
//!
//! `EVENT_SYSTEM_FOREGROUND` tells us when the foreground window changes;
//! we then look up its exe file name **once** and cache it, never per key.
//!
//! The exe name comes from a process snapshot (`CreateToolhelp32Snapshot`),
//! which lists names by PID without opening any handle to the game process.
//! That is stricter than PLAN.md's `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`
//! route, which would still open a (limited) handle to the game.

use anyhow::Context as _;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, GetWindowThreadProcessId, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS,
};

use super::input;

/// Installed foreground WinEvent hook; removed on drop.
pub struct ForegroundHook(HWINEVENTHOOK);

impl Drop for ForegroundHook {
    fn drop(&mut self) {
        // SAFETY: the hook came from SetWinEventHook and is removed once.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

/// Starts posting [`input::WM_APP_FOREGROUND`] (wparam = HWND) to the
/// overlay window on every foreground change. Out-of-context, so the
/// callback runs on our own thread and nothing is loaded into other processes.
pub fn install() -> anyhow::Result<ForegroundHook> {
    // SAFETY: `on_foreground` matches WINEVENTPROC; no module handle is
    // needed for an out-of-context hook.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    anyhow::ensure!(
        !hook.is_invalid(),
        "SetWinEventHook(EVENT_SYSTEM_FOREGROUND) failed"
    );
    Ok(ForegroundHook(hook))
}

unsafe extern "system" fn on_foreground(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    input::post(input::WM_APP_FOREGROUND, hwnd.0 as usize, 0);
}

/// The current foreground window (for the initial state at startup).
pub fn current_window() -> HWND {
    // SAFETY: no arguments; may return a null HWND.
    unsafe { GetForegroundWindow() }
}

/// Looks up the exe file name of the process that owns `hwnd`.
/// Caches the last PID so repeated events for the same app are free.
#[derive(Default)]
pub struct ExeLookup {
    last: Option<(u32, Option<String>)>,
}

impl ExeLookup {
    pub fn exe_for_window(&mut self, hwnd_value: usize) -> Option<String> {
        let hwnd = HWND(hwnd_value as *mut core::ffi::c_void);
        let mut pid = 0u32;
        // SAFETY: `pid` is a valid out-pointer; a stale/null HWND yields 0.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == 0 {
            return None;
        }
        if let Some((cached_pid, name)) = &self.last
            && *cached_pid == pid
        {
            return name.clone();
        }
        let name = match exe_name_for_pid(pid) {
            Ok(name) => name,
            Err(e) => {
                log::warn!("{e:#}");
                None
            }
        };
        self.last = Some((pid, name.clone()));
        name
    }
}

/// Owned snapshot handle; closed on drop.
struct Snapshot(HANDLE);

impl Drop for Snapshot {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateToolhelp32Snapshot and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Exe file name (e.g. `FortniteClient-Win64-Shipping.exe`) of `pid`, from a
/// process snapshot. Never opens the process itself.
pub fn exe_name_for_pid(pid: u32) -> anyhow::Result<Option<String>> {
    // SAFETY: plain flags; returns an owned snapshot handle.
    let snapshot = Snapshot(
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
            .context("CreateToolhelp32Snapshot")?,
    );
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>())?,
        ..Default::default()
    };
    // SAFETY: `entry` is a writable PROCESSENTRY32W with dwSize set.
    let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) }.is_ok();
    while more {
        if entry.th32ProcessID == pid {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            return Ok(Some(String::from_utf16_lossy(&entry.szExeFile[..len])));
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot.0, &mut entry) }.is_ok();
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_own_exe_name_without_opening_the_process() {
        let name = exe_name_for_pid(std::process::id())
            .expect("snapshot")
            .expect("own pid is listed");
        let expected = std::env::current_exe().expect("exe");
        let expected = expected.file_name().and_then(|n| n.to_str()).expect("name");
        assert!(name.eq_ignore_ascii_case(expected), "{name} vs {expected}");
    }

    #[test]
    fn unknown_pid_is_none() {
        // PIDs are multiples of 4, so 3 never exists.
        assert_eq!(exe_name_for_pid(3).expect("snapshot"), None);
    }
}
