//! Keybinds page: global hotkeys and the aim button.

use eframe::egui::{self, Ui};
use rusticle_core::config::{AimActionKind, AimMode};

use super::super::SettingsApp;
use super::super::keybind::{self, BindKind};
use super::{card, hint, switch_row, title};

pub fn show(ui: &mut Ui, app: &mut SettingsApp) {
    title(ui, "Keybinds", None);
    egui::ScrollArea::vertical()
        .id_salt("keybinds")
        .show(ui, |ui| {
            card(ui, "Hotkeys", |ui| hotkeys(ui, app));
            card(ui, "Aim button", |ui| aim(ui, app));
            hint(
                ui,
                "Weapon slot keys are set per game on the Settings page.",
            );
        });
}

fn hotkeys(ui: &mut Ui, app: &mut SettingsApp) {
    hint(
        ui,
        "They work everywhere, even in games. Leave a field empty to turn that hotkey off.",
    );
    ui.add_space(6.0);
    let SettingsApp {
        config, capture, ..
    } = app;
    let h = &mut config.hotkeys;
    egui::Grid::new("hotkeys")
        .num_columns(3)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            for (label, value) in [
                ("Show / hide crosshair", &mut h.toggle_visible),
                ("Next crosshair", &mut h.next_profile),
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

fn aim(ui: &mut Ui, app: &mut SettingsApp) {
    let names: Vec<String> = app.config.profiles.iter().map(|p| p.name.clone()).collect();
    let motion = app.motion;
    let SettingsApp {
        config, capture, ..
    } = app;
    let aim = &mut config.aim_action;
    switch_row(
        ui,
        motion,
        &mut aim.enabled,
        "Change the crosshair while aiming",
        "Swap to another crosshair, or hide it, while the aim button is down.",
    );
    ui.add_space(8.0);
    ui.add_enabled_ui(aim.enabled, |ui| {
        egui::Grid::new("aim")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Button");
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
                ui.checkbox(&mut aim.only_in_games, "Only inside games with a rule");
                ui.end_row();
            });
    });
}
