//! Fullscreen Checker, Windows side (PLAN.md §4.6): reads and fixes the
//! registry settings `core::fullscreen` judges, runs the elevated
//! `--fix-fullscreen` / `--undo-fullscreen` helper for HKLM, and asks the
//! shell whether an exclusive-fullscreen D3D app is running.
//!
//! Only Windows settings are read or written. The game, its process and its
//! files are never touched (PLAN.md §3).

use std::path::Path;

use anyhow::Context as _;
use rusticle_core::fullscreen::{
    Backup, Change, DXGI_HONOR_FSE, FORTNITE_EXES, FSE_BEHAVIOR_MODE, GAME_CONFIG_STORE, GlobalFso,
    HONOR_USER_FSE, Hive, LAYERS_KEY, LayerValue, check,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0,
    WIN32_ERROR,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_SZ, REG_VALUE_TYPE,
    RRF_RT_REG_DWORD, RegCloseKey, RegDeleteKeyValueW, RegEnumValueW, RegGetValueW, RegOpenKeyExW,
    RegSetKeyValueW,
};
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    QUNS_RUNNING_D3D_FULL_SCREEN, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    SHQueryUserNotificationState, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, PWSTR, w};

/// Command-line switches of the elevated helper.
pub const FIX_ARG: &str = "--fix-fullscreen";
pub const UNDO_ARG: &str = "--undo-fullscreen";

/// Longest value name (a full exe path) we read, in UTF-16 units.
const MAX_NAME_CHARS: usize = 16_384;
/// Largest value data we read, in bytes.
const MAX_DATA_BYTES: usize = 64 * 1024;

fn root(hive: Hive) -> HKEY {
    match hive {
        Hive::Hkcu => HKEY_CURRENT_USER,
        Hive::Hklm => HKEY_LOCAL_MACHINE,
    }
}

fn win32(code: WIN32_ERROR) -> windows::core::Error {
    windows::core::Error::from_hresult(code.to_hresult())
}

/// The three global DWORDs from `HKCU\System\GameConfigStore`.
pub fn read_global() -> GlobalFso {
    GlobalFso {
        fse_behavior_mode: read_dword(GAME_CONFIG_STORE, FSE_BEHAVIOR_MODE),
        honor_user: read_dword(GAME_CONFIG_STORE, HONOR_USER_FSE),
        dxgi_honor: read_dword(GAME_CONFIG_STORE, DXGI_HONOR_FSE),
    }
}

fn read_dword(key: &str, name: &str) -> Option<u32> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: `value` is a writable u32 and `bytes` its size; both outlive
    // the call; the strings are NUL-terminated HSTRINGs.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            &name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut bytes),
        )
    };
    (status == ERROR_SUCCESS).then_some(value)
}

/// Every string value under the HKCU and HKLM `Layers` keys.
pub fn read_layers() -> Vec<LayerValue> {
    let mut all = Vec::new();
    for hive in [Hive::Hkcu, Hive::Hklm] {
        match read_layers_in(hive) {
            Ok(mut values) => all.append(&mut values),
            Err(e) => log::warn!("fullscreen check: {hive:?} Layers not read: {e:#}"),
        }
    }
    all
}

/// An open registry key, closed on drop.
struct Key(HKEY);

impl Key {
    fn open_read(hive: Hive, path: &str) -> anyhow::Result<Option<Self>> {
        let path = HSTRING::from(path);
        let mut key = HKEY::default();
        // SAFETY: `key` is a writable out-pointer that lives for the call.
        let status = unsafe { RegOpenKeyExW(root(hive), &path, None, KEY_READ, &raw mut key) };
        match status {
            ERROR_SUCCESS => Ok(Some(Self(key))),
            ERROR_FILE_NOT_FOUND => Ok(None),
            other => Err(win32(other)).context("open registry key"),
        }
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by RegOpenKeyExW and is closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn read_layers_in(hive: Hive) -> anyhow::Result<Vec<LayerValue>> {
    let Some(key) = Key::open_read(hive, LAYERS_KEY)? else {
        return Ok(Vec::new());
    };
    let mut values = Vec::new();
    let mut name = vec![0u16; MAX_NAME_CHARS];
    let mut data = vec![0u8; MAX_DATA_BYTES];
    for index in 0.. {
        let mut name_len = name.len() as u32;
        let mut data_len = data.len() as u32;
        let mut kind = 0u32;
        // SAFETY: both buffers are writable for the lengths passed and
        // outlive the call; `key` is open for reading.
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &raw mut name_len,
                None,
                Some(&raw mut kind),
                Some(data.as_mut_ptr()),
                Some(&raw mut data_len),
            )
        };
        match status {
            ERROR_SUCCESS => {}
            ERROR_NO_MORE_ITEMS => break,
            // One oversized or odd value shouldn't hide the rest.
            other => {
                log::warn!(
                    "fullscreen check: skipped a Layers value ({:?})",
                    win32(other)
                );
                continue;
            }
        }
        if REG_VALUE_TYPE(kind) != REG_SZ {
            continue;
        }
        let path = String::from_utf16_lossy(&name[..name_len as usize]);
        let units: Vec<u16> = data[..data_len as usize]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| u16::from_le_bytes(b))
            .take_while(|&c| c != 0)
            .collect();
        values.push(LayerValue {
            hive,
            path,
            data: String::from_utf16_lossy(&units),
        });
    }
    Ok(values)
}

fn set_dword(name: &str, value: u32) -> anyhow::Result<()> {
    let (key, name_w) = (HSTRING::from(GAME_CONFIG_STORE), HSTRING::from(name));
    // SAFETY: `value` is a live u32 of the size passed; strings are HSTRINGs.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &key,
            &name_w,
            REG_DWORD.0,
            Some((&raw const value).cast()),
            size_of::<u32>() as u32,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(win32(status)).with_context(|| format!("set {name}"));
    }
    Ok(())
}

fn delete_value(hive: Hive, key: &str, name: &str) -> anyhow::Result<()> {
    let (key, name_w) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY: NUL-terminated HSTRING key and value names.
    let status = unsafe { RegDeleteKeyValueW(root(hive), &key, &name_w) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
        return Err(win32(status)).with_context(|| format!("delete {name}"));
    }
    Ok(())
}

fn set_string(hive: Hive, key: &str, name: &str, value: &str) -> anyhow::Result<()> {
    let (key, name_w) = (HSTRING::from(key), HSTRING::from(name));
    let data: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    // SAFETY: `data` is a NUL-terminated UTF-16 string of the byte length
    // passed and outlives the call.
    let status = unsafe {
        RegSetKeyValueW(
            root(hive),
            &key,
            &name_w,
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            u32::try_from(data.len() * 2)?,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(win32(status)).with_context(|| format!("restore {name}"));
    }
    Ok(())
}

/// Applies the changes that live in HKCU (no admin rights needed).
pub fn apply_hkcu(changes: &[Change]) -> anyhow::Result<()> {
    for change in changes {
        match change {
            Change::SetGlobal { name, value } => set_dword(name, *value)?,
            Change::DeleteLayer(v) if v.hive == Hive::Hkcu => {
                delete_value(Hive::Hkcu, LAYERS_KEY, &v.path)?;
            }
            Change::DeleteLayer(_) => {}
        }
        log::info!("fullscreen fix: {change:?}");
    }
    Ok(())
}

/// Restores what a fix changed in `hive`: the global DWORDs (HKCU) and the
/// deleted Layers values.
pub fn restore(backup: &Backup, hive: Hive) -> anyhow::Result<()> {
    if hive == Hive::Hkcu {
        for g in &backup.global {
            match g.value {
                Some(v) => set_dword(&g.name, v)?,
                None => delete_value(Hive::Hkcu, GAME_CONFIG_STORE, &g.name)?,
            }
        }
    }
    for v in backup.layers.iter().filter(|v| v.hive == hive) {
        set_string(hive, LAYERS_KEY, &v.path, &v.data)?;
    }
    log::info!("fullscreen undo: {hive:?} restored");
    Ok(())
}

/// Runs `rusticle.exe <args>` elevated (UAC prompt) and waits for it.
/// Returns Ok(true) if it succeeded, Ok(false) if it ran and failed, and an
/// error if it could not start (e.g. the user said No to UAC).
pub fn run_elevated(args: &str) -> anyhow::Result<bool> {
    let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
    let params = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: windows::core::PCWSTR(exe.as_ptr()),
        lpParameters: windows::core::PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: `info` is initialised with its size; the strings outlive the
    // call. On success it fills `hProcess`, which we own and close below.
    unsafe { ShellExecuteExW(&raw mut info) }.context("start the elevated helper")?;
    let process = OwnedHandle(info.hProcess);
    // SAFETY: `process` is our own child's handle (never a game process).
    if unsafe { WaitForSingleObject(process.0, INFINITE) } != WAIT_OBJECT_0 {
        anyhow::bail!("waiting for the elevated helper failed");
    }
    let mut code = 1u32;
    // SAFETY: as above; `code` is a writable u32.
    unsafe { GetExitCodeProcess(process.0, &raw mut code) }.context("helper exit code")?;
    Ok(code == 0)
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: the handle came from ShellExecuteExW and is closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

/// Entry point of the elevated helper. `--fix-fullscreen` deletes the
/// flagged HKLM Layers values of the Fortnite exes (the settings window has
/// already backed them up); `--undo-fullscreen <backup.toml>` restores the
/// HKLM values from that backup. Returns the process exit code.
pub fn elevated_main(args: &[String]) -> i32 {
    let result = match args.first().map(String::as_str) {
        Some(FIX_ARG) => fix_hklm(),
        Some(UNDO_ARG) => match args.get(1) {
            Some(path) => undo_hklm(Path::new(path)),
            None => Err(anyhow::anyhow!("{UNDO_ARG} needs the backup file path")),
        },
        _ => Err(anyhow::anyhow!("unknown helper command")),
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            log::error!("elevated helper: {e:#}");
            1
        }
    }
}

fn fix_hklm() -> anyhow::Result<()> {
    let hklm: Vec<LayerValue> = read_layers_in(Hive::Hklm)?;
    let report = check(GlobalFso::default(), &hklm, &FORTNITE_EXES);
    for item in &report.flagged {
        delete_value(Hive::Hklm, LAYERS_KEY, &item.value.path)?;
        log::info!("fullscreen fix: deleted HKLM flags for {}", item.value.path);
    }
    Ok(())
}

fn undo_hklm(backup_path: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(backup_path)
        .with_context(|| format!("read {}", backup_path.display()))?;
    let backup = Backup::from_toml(&text)?;
    restore(&backup, Hive::Hklm)
}

/// True if a Direct3D app is running in exclusive fullscreen right now
/// (`QUNS_RUNNING_D3D_FULL_SCREEN`), which hides normal overlays.
pub fn exclusive_fullscreen_running() -> bool {
    // SAFETY: no arguments; returns a plain enum value.
    let state = unsafe { SHQueryUserNotificationState() };
    matches!(state, Ok(s) if s == QUNS_RUNNING_D3D_FULL_SCREEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Round trip on the real HKCU registry with a fake exe path that does
    /// not exist, cleaned up at the end. Run by hand:
    /// `cargo test -p rusticle -- --ignored hkcu_fix_and_undo`.
    #[test]
    #[ignore = "writes to HKCU (a fake value, removed again)"]
    fn hkcu_fix_and_undo_round_trip() {
        let path = r"C:\RusticleCheckerTest\FortniteGame\FortniteClient-Win64-Shipping.exe";
        let data = "~ DISABLEDXMAXIMIZEDWINDOWEDMODE";
        set_string(Hive::Hkcu, LAYERS_KEY, path, data).expect("seed");

        let report = check(read_global(), &read_layers(), &FORTNITE_EXES);
        let item = report
            .flagged
            .iter()
            .find(|f| f.value.path == path)
            .expect("fake value is flagged")
            .clone();
        assert_eq!(item.value.data, data);

        let changes = [Change::DeleteLayer(item.value.clone())];
        let mut backup = Backup::default();
        backup.record(&report.global, &changes);
        apply_hkcu(&changes).expect("fix");
        assert!(!read_layers().iter().any(|v| v.path == path), "deleted");

        // Undo restores only what the fix touched (no global values here).
        assert!(backup.global.is_empty());
        restore(&backup, Hive::Hkcu).expect("undo");
        let back = read_layers();
        assert!(
            back.iter().any(|v| v.path == path && v.data == data),
            "restored"
        );

        delete_value(Hive::Hkcu, LAYERS_KEY, path).expect("cleanup");
        assert!(!read_layers().iter().any(|v| v.path == path), "cleaned up");
    }
}
