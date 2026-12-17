//! `rusticle.exe`: overlay mode by default, settings mode with `--settings`.
//!
//! Phase 1: overlay mode only, with a hardcoded cross. Settings arrive in Phase 5.

#![windows_subsystem = "windows"]

mod overlay;

fn main() {
    if let Err(err) = overlay::run() {
        overlay::show_error(&format!("{err:#}"));
        std::process::exit(1);
    }
}
