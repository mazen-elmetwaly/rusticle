//! General tab (PLAN.md §4.4–4.6): display mode, aim action, capture,
//! autostart, hotkeys, monitor.

use eframe::egui;
use rusticle_core::config::{AimActionKind, AimMode, DisplayMode};
use rusticle_core::display::PRIMARY;

use super::SettingsApp;
use super::keybind::{self, BindKind};

pub fn show(app: &mut SettingsApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical()
        .id_salt("general")
        .show(ui, |ui| {
            crosshair(app, ui);
            ui.separator();
            aim(app, ui);
            ui.separator();
            hotkeys(app, ui);
            ui.separator();
            display(app, ui);
            ui.separator();
            super::checker::show(app, ui);
        });
}

fn crosshair(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Crosshair");
    let names: Vec<String> = app.config.profiles.iter().map(|p| p.name.clone()).collect();
    egui::Grid::new("general_crosshair")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label("Default profile");
            egui::ComboBox::from_id_salt("default_profile")
                .selected_text(app.config.default_profile.as_str())
                .width(220.0)
                .show_ui(ui, |ui| {
                    for name in &names {
                        ui.selectable_value(&mut app.config.default_profile, name.clone(), name);
                    }
                });
            ui.end_row();

            ui.label("Monitor");
            let current = monitor_label(app, &app.config.monitor);
            egui::ComboBox::from_id_salt("monitor")
                .selected_text(current)
                .width(220.0)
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
            ui.end_row();

            ui.label("");
            ui.checkbox(
                &mut app.config.scale_with_dpi,
                "Scale with display scaling (125 %, 150 %, ...)",
            );
            ui.end_row();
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

fn aim(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Aim action");
    let names: Vec<String> = app.config.profiles.iter().map(|p| p.name.clone()).collect();
    let SettingsApp {
        config, capture, ..
    } = app;
    let aim = &mut config.aim_action;
    ui.checkbox(&mut aim.enabled, "Change the crosshair while aiming");
    ui.add_enabled_ui(aim.enabled, |ui| {
        egui::Grid::new("aim")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Aim button");
                keybind::key_field(
                    ui,
                    capture,
                    egui::Id::unique("aim_button"),
                    &mut aim.button,
                    BindKind::Single,
                );
                ui.end_row();

                ui.label("Action");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut aim.action, AimActionKind::Switch, "Switch to");
                    ui.add_enabled_ui(aim.action == AimActionKind::Switch, |ui| {
                        egui::ComboBox::from_id_salt("aim_switch_to")
                            .selected_text(aim.switch_to.as_str())
                            .width(200.0)
                            .show_ui(ui, |ui| {
                                for name in &names {
                                    ui.selectable_value(&mut aim.switch_to, name.clone(), name);
                                }
                            });
                    });
                    ui.radio_value(&mut aim.action, AimActionKind::Hide, "Hide");
                });
                ui.end_row();

                ui.label("Mode");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut aim.mode, AimMode::Hold, "Hold")
                        .on_hover_text("Active while the button is held.");
                    ui.radio_value(&mut aim.mode, AimMode::Toggle, "Toggle")
                        .on_hover_text("Each press turns it on or off.");
                });
                ui.end_row();

                ui.label("");
                ui.checkbox(
                    &mut aim.only_in_games,
                    "Only inside games from the Games tab",
                );
                ui.end_row();
            });
    });
}

fn hotkeys(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Hotkeys");
    ui.weak("Work everywhere, even in games. Leave a field empty to turn that hotkey off.");
    let SettingsApp {
        config, capture, ..
    } = app;
    let h = &mut config.hotkeys;
    egui::Grid::new("hotkeys")
        .num_columns(3)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            for (label, value) in [
                ("Show / hide crosshair", &mut h.toggle_visible),
                ("Next profile", &mut h.next_profile),
                ("Open settings", &mut h.open_settings),
            ] {
                ui.label(label);
                keybind::key_field(
                    ui,
                    capture,
                    egui::Id::unique(label),
                    value,
                    BindKind::Hotkey,
                );
                if ui.small_button("Clear").clicked() {
                    value.clear();
                }
                ui.end_row();
            }
        });
}

fn display(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Display");
    let c = &mut app.config;
    ui.radio_value(
        &mut c.display_mode,
        DisplayMode::Overlay,
        "Normal overlay (lightest; Windowed and Windowed Fullscreen)",
    );
    ui.radio_value(
        &mut c.display_mode,
        DisplayMode::Gamebar,
        "Xbox Game Bar widget (for true exclusive fullscreen)",
    );
    if c.display_mode == DisplayMode::Gamebar {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Game Bar mode needs the Rusticle widget, which comes with the MSIX \
             installer in a later version. Until it is installed, the normal overlay is used.",
        );
    }
    ui.add_space(4.0);
    ui.checkbox(
        &mut c.hide_from_capture,
        "Hide the crosshair from recordings and streams",
    )
    .on_hover_text("OBS, Discord and screenshots won't show it. You still see it.");
    ui.checkbox(&mut c.start_with_windows, "Start Rusticle with Windows");
    ui.add_space(4.0);
    ui.weak("Some tournaments ban crosshair overlays. Following each game's rules is up to you.");
}
