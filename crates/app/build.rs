//! Windows build steps:
//! 1. Delay-load the DLLs only the settings window uses (OpenGL for egui,
//!    the common file dialog, IME and DWM for winit). Overlay mode never
//!    calls into them, so they are never mapped into the always-running
//!    overlay process, which keeps its working set under the 10 MB target
//!    (PLAN.md §1).
//! 2. Embed the app icon and version info (name, version, description that
//!    Explorer and Task Manager show) with the Windows SDK's `rc.exe`. The
//!    `.rc` file is generated so the version always matches Cargo.toml. If
//!    the SDK can't be found the build still succeeds, just without them.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if !msvc {
        return;
    }
    for dll in ["opengl32.dll", "comdlg32.dll", "imm32.dll", "dwmapi.dll"] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    embed_icon();
}

/// Icon resource ID; `src/logo.rs` loads the same ID for the tray.
const ICON_ID: u16 = 1;

fn embed_icon() {
    println!("cargo:rerun-if-changed=assets/rusticle.ico");
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe (Windows SDK) not found: building without the app icon");
        return;
    };
    let (Some(out), Some(manifest_dir)) = (
        std::env::var_os("OUT_DIR").map(PathBuf::from),
        std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from),
    ) else {
        println!("cargo:warning=OUT_DIR not set: building without the app icon");
        return;
    };
    let ico = manifest_dir.join("assets").join("rusticle.ico");
    let script = out.join("rusticle.rc");
    if let Err(e) = std::fs::write(&script, resource_script(&ico)) {
        println!("cargo:warning=could not write {}: {e}", script.display());
        return;
    }
    let res = out.join("rusticle.res");
    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&script)
        .status();
    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res.display()),
        Ok(s) => println!("cargo:warning=rc.exe failed ({s}): building without the app icon"),
        Err(e) => {
            println!("cargo:warning=could not run rc.exe ({e}): building without the app icon")
        }
    }
}

/// The icon plus a VERSIONINFO block built from the package metadata.
fn resource_script(ico: &Path) -> String {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let version = env("CARGO_PKG_VERSION");
    let part = |k: &str| env(k).parse::<u16>().unwrap_or(0);
    let numbers = format!(
        "{},{},{},0",
        part("CARGO_PKG_VERSION_MAJOR"),
        part("CARGO_PKG_VERSION_MINOR"),
        part("CARGO_PKG_VERSION_PATCH")
    );
    // rc strings use C escapes, so double every backslash in the path.
    let ico = ico.display().to_string().replace('\\', "\\\\");
    let description = env("CARGO_PKG_DESCRIPTION").replace('"', "'");
    // No `#include <winver.h>`: outside a Visual Studio developer prompt
    // rc.exe has no INCLUDE path and can't find it. Its values, written out:
    // VS_VERSION_INFO = 1, VOS_NT_WINDOWS32 = 0x40004, VFT_APP = 0x1.
    format!(
        r#"{ICON_ID} ICON "{ico}"

1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Rusticle"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "rusticle"
      VALUE "LegalCopyright", "MIT License"
      VALUE "OriginalFilename", "rusticle.exe"
      VALUE "ProductName", "Rusticle"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}

/// The newest x64 `rc.exe` under `Windows Kits\10\bin\<version>\`.
fn find_rc() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
        .join(r"Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&base)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join(r"x64\rc.exe").is_file())
        .collect();
    // Version folders are named 10.0.<build>.0; compare numerically.
    versions.sort_by_key(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| {
                n.split('.')
                    .map(|part| part.parse::<u32>().unwrap_or(0))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    versions.pop().map(|p| p.join(r"x64\rc.exe"))
}
