//! `rusticle.exe`: overlay mode by default, settings mode with `--settings`.
//!
//! Launching the exe while the overlay already runs opens settings instead
//! of a second overlay (PLAN.md §2).

#![windows_subsystem = "windows"]

mod config_file;
mod overlay;
mod settings;

fn main() {
    if let Err(err) = run() {
        overlay::show_error(&format!("{err:#}"));
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    if std::env::args_os().skip(1).any(|a| a == "--settings") {
        return settings::run();
    }
    match overlay::instance::acquire_overlay()? {
        Some(guard) => overlay::run(guard),
        None => settings::run(),
    }
}

/// Starts `rusticle.exe --settings` as a separate process, so closing
/// settings frees all of its memory.
pub fn launch_settings() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe).arg("--settings").spawn()?;
    Ok(())
}
