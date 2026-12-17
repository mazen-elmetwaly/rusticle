//! Delay-load the DLLs only the settings window uses (OpenGL for egui, the
//! common file dialog, IME and DWM for winit). Overlay mode never calls into
//! them, so they are never mapped into the always-running overlay process,
//! which keeps its working set under the 10 MB target (PLAN.md §1).

fn main() {
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if !msvc {
        return;
    }
    for dll in ["opengl32.dll", "comdlg32.dll", "imm32.dll", "dwmapi.dll"] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
}
