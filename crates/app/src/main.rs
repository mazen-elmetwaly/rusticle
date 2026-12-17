//! `rusticle.exe`: overlay mode by default, settings mode with `--settings`.
//!
//! Overlay mode only for now; settings mode arrives in Phase 5.

#![windows_subsystem = "windows"]

mod config_file;
mod overlay;

fn main() {
    if let Err(err) = overlay::run() {
        overlay::show_error(&format!("{err:#}"));
        std::process::exit(1);
    }
}
