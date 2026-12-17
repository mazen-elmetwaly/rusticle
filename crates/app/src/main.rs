//! `rusticle.exe`: overlay mode by default, settings mode with `--settings`.
//!
//! Launching the exe while the overlay already runs opens settings instead
//! of a second overlay (PLAN.md §2).

#![windows_subsystem = "windows"]

mod config_file;
mod logger;
mod overlay;
mod settings;

fn main() {
    if let Err(err) = run() {
        log::error!("{err:#}");
        overlay::show_error(&format!("{err:#}"));
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    let settings_mode = std::env::args_os().skip(1).any(|a| a == "--settings");
    start_logging(if settings_mode {
        "settings"
    } else {
        "rusticle"
    });
    if settings_mode {
        return settings::run();
    }
    match overlay::instance::acquire_overlay()? {
        Some(guard) => overlay::run(guard),
        None => settings::run(),
    }
}

/// Logs to `%APPDATA%\Rusticle\logs\<name>.log`. Without a data folder the
/// app still runs, just without a log.
fn start_logging(name: &str) {
    if let Ok(dir) = config_file::data_dir() {
        logger::init(&config_file::logs_dir(&dir), name);
    }
    log::info!("Rusticle {} started ({name})", env!("CARGO_PKG_VERSION"));
}

/// Starts `rusticle.exe --settings` as a separate process, so closing
/// settings frees all of its memory.
pub fn launch_settings() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe).arg("--settings").spawn()?;
    Ok(())
}
