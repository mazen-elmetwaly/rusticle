//! Position & Size page: where the main crosshair sits, which monitor, and
//! whether it grows with Windows display scaling.

use eframe::egui::{self, Ui};
use rusticle_core::config::MAX_OFFSET;
use rusticle_core::display::PRIMARY;

use super::super::SettingsApp;
use super::{card, hint, switch_row, title};

pub fn show(ui: &mut Ui, app: &mut SettingsApp) {
    title(ui, "Position & Size", None);
    egui::ScrollArea::vertical()
        .id_salt("position")
        .show(ui, |ui| {
            card(ui, "Offset from the centre", |ui| offset(ui, app));
            card(ui, "Monitor", |ui| monitor(ui, app));
            card(ui, "Size", |ui| {
                let motion = app.motion;
                switch_row(
                    ui,
                    motion,
                    &mut app.config.scale_with_dpi,
                    "Grow with display scaling",
                    "At 125 %, 150 %, … the crosshair grows with Windows. Off keeps it pixel-exact.",
                );
                ui.add_space(6.0);
                hint(ui, "Pick Small, Medium or Large on the Crosshairs page, or exact sizes in the Designer.");
            });
        });
}

fn offset(ui: &mut Ui, app: &mut SettingsApp) {
    let main = app.config.default_profile.clone();
    let Some(p) = app.config.profiles.iter_mut().find(|p| p.name == main) else {
        hint(ui, "No main crosshair.");
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Right");
        ui.add(
            egui::DragValue::new(&mut p.offset[0])
                .range(-MAX_OFFSET..=MAX_OFFSET)
                .suffix(" px"),
        );
        ui.add_space(12.0);
        ui.label("Down");
        // Positive y in the config is down on screen.
        ui.add(
            egui::DragValue::new(&mut p.offset[1])
                .range(-MAX_OFFSET..=MAX_OFFSET)
                .suffix(" px"),
        );
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for (label, dx, dy) in [("◀", -1, 0), ("▲", 0, -1), ("▼", 0, 1), ("▶", 1, 0)] {
            if ui.button(label).on_hover_text("Nudge 1 px").clicked() {
                p.offset[0] = (p.offset[0] + dx).clamp(-MAX_OFFSET, MAX_OFFSET);
                p.offset[1] = (p.offset[1] + dy).clamp(-MAX_OFFSET, MAX_OFFSET);
            }
        }
        if ui.button("Centre").clicked() {
            p.offset = [0, 0];
        }
    });
    hint(
        ui,
        &format!(
            "For the main crosshair ({main}). The crosshair moves on screen as you change it."
        ),
    );
}

fn monitor(ui: &mut Ui, app: &mut SettingsApp) {
    let current = monitor_label(app, &app.config.monitor);
    egui::ComboBox::from_id_salt("monitor")
        .selected_text(current)
        .width(260.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(
                &mut app.config.monitor,
                PRIMARY.to_owned(),
                "Primary monitor",
            );
            for (i, m) in app.monitors.iter().enumerate() {
                let label = format!(
                    "Monitor {} ({} × {}){}",
                    i + 1,
                    m.width,
                    m.height,
                    if m.primary { ", primary" } else { "" }
                );
                ui.selectable_value(&mut app.config.monitor, m.device.clone(), label);
            }
        });
}

fn monitor_label(app: &SettingsApp, value: &str) -> String {
    if value == PRIMARY || value.is_empty() {
        return "Primary monitor".into();
    }
    match app.monitors.iter().position(|m| m.device == value) {
        Some(i) => format!("Monitor {}", i + 1),
        None => format!("{value} (not connected)"),
    }
}
