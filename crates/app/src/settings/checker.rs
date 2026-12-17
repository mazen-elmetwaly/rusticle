//! Settings → General → "Check fullscreen" (PLAN.md §4.6): green/red items,
//! "Fix" with a confirmation that says exactly what changes, a backup in
//! `%APPDATA%\Rusticle\backup.toml`, and "Undo". HKLM changes run in the
//! elevated `--fix-fullscreen` / `--undo-fullscreen` helper (UAC prompt).

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use eframe::egui::{self, Color32, RichText};
use rusticle_core::fullscreen::{
    self, Backup, Change, DXGI_HONOR_FSE, FORTNITE_EXES, GAME_CONFIG_STORE, HONOR_USER_FSE, Hive,
    LAYERS_KEY, Report,
};

use super::SettingsApp;
use crate::overlay::fullscreen as fs;

pub const BACKUP_FILE: &str = "backup.toml";

#[derive(Default)]
pub struct State {
    report: Option<Report>,
    backup_exists: bool,
    confirm: Option<Pending>,
    /// A running elevated helper; the worker thread sends a status line.
    job: Option<mpsc::Receiver<Result<String, String>>>,
}

#[derive(Clone)]
enum Pending {
    Fix(Vec<Change>),
    Undo,
}

const GREEN: Color32 = Color32::from_rgb(0x3C, 0xC8, 0x5A);
const RED: Color32 = Color32::from_rgb(0xE8, 0x4A, 0x4A);

pub fn show(app: &mut SettingsApp, ui: &mut egui::Ui) {
    finish_job(app);
    ui.heading("Fullscreen");
    ui.label(
        "In Fortnite's Fullscreen mode the overlay works while Windows \
         fullscreen optimizations are on (the default). This reads only \
         Windows settings; it never touches Fortnite's files.",
    );
    ui.horizontal(|ui| {
        let busy = app.checker.job.is_some();
        if ui
            .add_enabled(!busy, egui::Button::new("Check fullscreen"))
            .clicked()
        {
            refresh(app);
        }
        if busy {
            ui.spinner();
            ui.weak("Waiting for the administrator step…");
        }
        if app.checker.backup_exists
            && ui
                .add_enabled(!busy, egui::Button::new("Undo fixes"))
                .on_hover_text("Restore the values saved before the last fix.")
                .clicked()
        {
            app.checker.confirm = Some(Pending::Undo);
        }
    });

    let Some(report) = app.checker.report.clone() else {
        return;
    };
    ui.add_space(4.0);
    let busy = app.checker.job.is_some();
    let g = report.global;
    item(
        ui,
        !g.disabled(),
        "Fullscreen optimizations (all games)",
        |ui| {
            ui.weak(format!(
                "{} = {}, {} = {}, {} = {}",
                fullscreen::FSE_BEHAVIOR_MODE,
                show_dword(g.fse_behavior_mode),
                HONOR_USER_FSE,
                show_dword(g.honor_user),
                DXGI_HONOR_FSE,
                show_dword(g.dxgi_honor),
            ));
        },
    );
    if g.disabled() && ui.add_enabled(!busy, egui::Button::new("Fix…")).clicked() {
        app.checker.confirm = Some(Pending::Fix(fullscreen::global_fix(&g)));
    }

    for f in &report.flagged {
        item(ui, false, &exe_title(&f.value.path, f.value.hive), |ui| {
            ui.weak(format!("Compatibility flags: {}", f.flags.join(" ")));
        });
        if ui
            .add_enabled(!busy, egui::Button::new("Fix…").small())
            .clicked()
        {
            app.checker.confirm = Some(Pending::Fix(vec![Change::DeleteLayer(f.value.clone())]));
        }
    }
    for v in &report.clean {
        item(ui, true, &exe_title(&v.path, v.hive), |ui| {
            ui.weak("No compatibility flags");
        });
    }
    if report.flagged.is_empty() && report.clean.is_empty() {
        item(ui, true, "Fortnite exes", |ui| {
            ui.weak(format!(
                "No compatibility settings for {}",
                FORTNITE_EXES.join(", ")
            ));
        });
    }
    ui.add_space(4.0);
    if report.all_ok() {
        ui.colored_label(GREEN, "All good. The crosshair should show in Fullscreen.");
    } else {
        ui.colored_label(
            RED,
            "Fix the red items, then restart Fortnite. Or switch Fortnite to \
             Windowed Fullscreen.",
        );
    }

    confirm_dialog(app, ui.ctx());
}

fn show_dword(v: Option<u32>) -> String {
    v.map_or_else(|| "not set".to_owned(), |v| v.to_string())
}

fn exe_title(path: &str, hive: Hive) -> String {
    let scope = match hive {
        Hive::Hkcu => "you",
        Hive::Hklm => "all users",
    };
    format!("{path} ({scope})")
}

fn item(ui: &mut egui::Ui, ok: bool, title: &str, detail: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let (mark, color) = if ok { ("✔", GREEN) } else { ("✖", RED) };
        ui.label(RichText::new(mark).color(color).strong());
        ui.vertical(|ui| {
            ui.label(title);
            detail(ui);
        });
    });
}

fn backup_path(app: &SettingsApp) -> PathBuf {
    app.data_dir.join(BACKUP_FILE)
}

pub(super) fn refresh(app: &mut SettingsApp) {
    let layers = fs::read_layers();
    let report = fullscreen::check(fs::read_global(), &layers, &FORTNITE_EXES);
    log::info!(
        "fullscreen check: global ok = {}, flagged = {}",
        !report.global.disabled(),
        report.flagged.len()
    );
    app.checker.backup_exists = backup_path(app).exists();
    app.checker.report = Some(report);
}

/// Plain-language description of one change for the confirmation dialog.
fn describe(change: &Change) -> String {
    match change {
        Change::SetGlobal { name, value } => {
            format!("Set HKEY_CURRENT_USER\\{GAME_CONFIG_STORE} → {name} to {value}.")
        }
        Change::DeleteLayer(v) => {
            let hive = match v.hive {
                Hive::Hkcu => "HKEY_CURRENT_USER",
                Hive::Hklm => "HKEY_LOCAL_MACHINE (needs administrator; Windows will ask)",
            };
            format!(
                "Remove the compatibility flags \"{}\" for {} under {hive}\\{LAYERS_KEY}. \
                 This is the same as unticking them in the exe's Properties → Compatibility.",
                v.data.trim(),
                v.path
            )
        }
    }
}

fn confirm_dialog(app: &mut SettingsApp, ctx: &egui::Context) {
    let Some(pending) = app.checker.confirm.clone() else {
        return;
    };
    let mut decision = None;
    let modal = egui::Modal::new(egui::Id::unique("fullscreen_confirm")).show(ctx, |ui| {
        ui.set_width(480.0);
        match &pending {
            Pending::Fix(changes) => {
                ui.heading("Fix fullscreen settings?");
                ui.label("This will change these Windows settings:");
                for c in changes {
                    ui.label(format!("• {}", describe(c)));
                }
                ui.label(
                    "The old values are saved first, so \"Undo fixes\" can put them \
                     back. Restart Fortnite afterwards.",
                );
            }
            Pending::Undo => {
                ui.heading("Undo the fullscreen fixes?");
                ui.label(
                    "This puts back the values saved before the fixes. Values for \
                     all users need administrator rights; Windows will ask.",
                );
            }
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Apply").clicked() {
                decision = Some(true);
            }
            if ui.button("Cancel").clicked() {
                decision = Some(false);
            }
        });
    });
    if modal.should_close() && decision.is_none() {
        decision = Some(false);
    }
    match decision {
        Some(true) => {
            app.checker.confirm = None;
            let result = match pending {
                Pending::Fix(changes) => apply_fix(app, ctx, &changes),
                Pending::Undo => apply_undo(app, ctx),
            };
            match result {
                Ok(msg) => app.info(msg),
                Err(e) => app.error(format!("{e:#}")),
            }
            refresh(app);
        }
        Some(false) => app.checker.confirm = None,
        None => {}
    }
}

fn load_backup(path: &Path) -> anyhow::Result<Backup> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Backup::from_toml(&text)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Backup::default()),
        Err(e) => Err(e.into()),
    }
}

fn save_backup(path: &Path, backup: &Backup) -> anyhow::Result<()> {
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, backup.to_toml()?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn apply_fix(
    app: &mut SettingsApp,
    ctx: &egui::Context,
    changes: &[Change],
) -> anyhow::Result<String> {
    let Some(report) = &app.checker.report else {
        anyhow::bail!("run the check first");
    };
    // Backup first: if anything below fails, Undo can still restore.
    let path = backup_path(app);
    let mut backup = load_backup(&path)?;
    backup.record(&report.global, changes);
    save_backup(&path, &backup)?;
    fs::apply_hkcu(changes)?;
    let needs_admin = changes
        .iter()
        .any(|c| matches!(c, Change::DeleteLayer(v) if v.hive == Hive::Hklm));
    if needs_admin {
        start_job(app, ctx, fs::FIX_ARG.to_owned(), "Fixed. Restart Fortnite.");
        return Ok("Waiting for administrator approval…".into());
    }
    Ok("Fixed. Restart Fortnite for it to take effect.".into())
}

fn apply_undo(app: &mut SettingsApp, ctx: &egui::Context) -> anyhow::Result<String> {
    let path = backup_path(app);
    let backup = load_backup(&path)?;
    fs::restore(&backup, Hive::Hkcu)?;
    if backup.layers.iter().any(|v| v.hive == Hive::Hklm) {
        let args = format!("{} \"{}\"", fs::UNDO_ARG, path.display());
        start_job(app, ctx, args, "Fixes undone. Restart Fortnite.");
        return Ok("Waiting for administrator approval…".into());
    }
    std::fs::remove_file(&path)?;
    Ok("Fixes undone. Restart Fortnite for it to take effect.".into())
}

/// Runs the elevated helper on a worker thread so the window keeps drawing.
fn start_job(app: &mut SettingsApp, ctx: &egui::Context, args: String, done: &'static str) {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    let undo = args.starts_with(fs::UNDO_ARG);
    let backup = backup_path(app);
    let spawned = std::thread::Builder::new()
        .name("fullscreen-helper".into())
        .spawn(move || {
            let result = match fs::run_elevated(&args) {
                Ok(true) => {
                    if undo {
                        let _ = std::fs::remove_file(&backup);
                    }
                    Ok(done.to_owned())
                }
                Ok(false) => Err("The administrator step failed; see the log.".to_owned()),
                Err(e) => Err(format!("The administrator step did not run: {e:#}")),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    match spawned {
        Ok(_) => app.checker.job = Some(rx),
        Err(e) => app.error(format!("could not start the helper: {e}")),
    }
}

fn finish_job(app: &mut SettingsApp) {
    let Some(rx) = &app.checker.job else { return };
    let result = match rx.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return,
        Err(mpsc::TryRecvError::Disconnected) => Err("The helper stopped unexpectedly.".into()),
    };
    app.checker.job = None;
    match result {
        Ok(msg) => app.info(msg),
        Err(msg) => app.error(msg),
    }
    refresh(app);
}
