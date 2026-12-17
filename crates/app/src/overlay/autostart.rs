//! "Start with Windows" (PLAN.md §4.5): one value under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Current user only,
//! no admin rights, off by default. The overlay keeps the registry in step
//! with `config.start_with_windows` every time the config is loaded.

use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;

use anyhow::Context as _;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, w};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("Rusticle");
/// Longest command line we read back, in UTF-16 units.
const MAX_VALUE_CHARS: usize = 2048;

/// Makes the registry match `enabled`, pointing at `exe`. Writes only when
/// something actually differs.
pub fn sync(enabled: bool, exe: &Path) -> anyhow::Result<()> {
    let wanted = enabled.then(|| command_line(exe));
    if current()? == wanted {
        return Ok(());
    }
    match wanted {
        Some(command) => set(&command),
        None => remove(),
    }
}

/// `"C:\path\rusticle.exe"`, quoted so paths with spaces work.
fn command_line(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// The current Run value, if any.
fn current() -> anyhow::Result<Option<String>> {
    let mut buffer = vec![0u16; MAX_VALUE_CHARS];
    let mut bytes = u32::try_from(buffer.len() * 2)?;
    // SAFETY: `buffer` is writable for `bytes` bytes and outlives the call;
    // key and value names are static NUL-terminated strings.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            VALUE_NAME,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut bytes),
        )
    };
    match status {
        ERROR_SUCCESS => {
            let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            Ok(Some(String::from_utf16_lossy(&buffer[..len])))
        }
        ERROR_FILE_NOT_FOUND => Ok(None),
        other => Err(win32(other)).context("read the Run registry value"),
    }
}

fn set(command: &str) -> anyhow::Result<()> {
    let data: Vec<u16> = std::ffi::OsStr::new(command)
        .encode_wide()
        .chain(Some(0))
        .collect();
    let bytes = u32::try_from(data.len() * 2)?;
    // SAFETY: `data` is a NUL-terminated UTF-16 string of `bytes` bytes that
    // outlives the call; REG_SZ matches its type.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            VALUE_NAME,
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(win32(status)).context("write the Run registry value");
    }
    log::info!("start with Windows: on ({command})");
    Ok(())
}

fn remove() -> anyhow::Result<()> {
    // SAFETY: static NUL-terminated key and value names.
    let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE_NAME) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
        return Err(win32(status)).context("delete the Run registry value");
    }
    log::info!("start with Windows: off");
    Ok(())
}

fn win32(code: WIN32_ERROR) -> windows::core::Error {
    windows::core::Error::from_hresult(code.to_hresult())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_is_quoted() {
        assert_eq!(
            command_line(Path::new(r"C:\Program Files\Rusticle\rusticle.exe")),
            r#""C:\Program Files\Rusticle\rusticle.exe""#
        );
    }
}
