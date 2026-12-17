//! Games tab (PLAN.md §4.3): game rules and their slot-key bindings.

use eframe::egui;
use rusticle_core::config::{Binding, GameRule, HIDDEN_PROFILE};

use super::SettingsApp;
use super::keybind::{self, BindKind};

pub fn show(app: &mut SettingsApp, ui: &mut egui::Ui) {
    egui::Panel::left("game_list")
        .resizable(false)
        .exact_size(210.0)
        .show(ui, |ui| list(app, ui));

    egui::ScrollArea::vertical()
        .id_salt("game_details")
        .show(ui, |ui| details(app, ui));
}

fn list(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Games");
    ui.horizontal(|ui| {
        if ui.button("Add game").clicked() {
            app.config.game_rules.push(GameRule {
                name: "New game".into(),
                enabled: true,
                exes: vec![String::new()],
                ..GameRule::default()
            });
            app.rule = app.config.game_rules.len() - 1;
        }
        if ui
            .add_enabled(
                !app.config.game_rules.is_empty(),
                egui::Button::new("Delete"),
            )
            .clicked()
            && app.rule < app.config.game_rules.len()
        {
            let removed = app.config.game_rules.remove(app.rule);
            app.info(format!("Deleted game {:?}.", removed.name));
        }
    });
    ui.separator();
    for (i, rule) in app.config.game_rules.iter().enumerate() {
        let mut label = egui::RichText::new(&rule.name);
        if !rule.enabled {
            label = label.weak();
        }
        if ui.selectable_label(app.rule == i, label).clicked() {
            app.rule = i;
        }
    }
    ui.add_space(8.0);
    ui.weak(
        "A game's slot keys only work while that game's window is focused, \
         so typing in Discord never switches crosshairs.",
    );
}

fn details(app: &mut SettingsApp, ui: &mut egui::Ui) {
    let profile_names: Vec<String> = app.config.profiles.iter().map(|p| p.name.clone()).collect();
    let SettingsApp {
        config,
        rule,
        capture,
        ..
    } = app;
    let Some(rule) = config.game_rules.get_mut(*rule) else {
        ui.weak("No games yet. Click \"Add game\".");
        return;
    };

    egui::Grid::new("rule_fields")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut rule.name);
            ui.end_row();
            ui.label("Enabled");
            ui.checkbox(&mut rule.enabled, "Switch crosshairs in this game");
            ui.end_row();
        });

    ui.add_space(6.0);
    ui.strong("Game executables");
    ui.weak("The exe name from Task Manager → Details, e.g. FortniteClient-Win64-Shipping.exe");
    let mut remove = None;
    for (i, exe) in rule.exes.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(exe)
                    .hint_text("game.exe")
                    .desired_width(320.0),
            );
            if ui.small_button("Remove").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        rule.exes.remove(i);
    }
    if ui.small_button("Add exe").clicked() {
        rule.exes.push(String::new());
    }

    ui.add_space(6.0);
    ui.strong("Slot keys");
    ui.weak("Press a key in the game → show this crosshair. \"Hidden\" hides it (e.g. pickaxe).");
    let mut remove = None;
    egui::Grid::new("bindings")
        .num_columns(3)
        .spacing([12.0, 4.0])
        .striped(true)
        .show(ui, |ui| {
            ui.label("Key");
            ui.label("Crosshair");
            ui.label("");
            ui.end_row();
            for (i, b) in rule.bindings.iter_mut().enumerate() {
                let id = egui::Id::unique(("binding", i));
                keybind::key_field(ui, capture, id, &mut b.key, BindKind::Single);
                profile_combo(ui, ("binding_profile", i), &mut b.profile, &profile_names);
                if ui.small_button("Remove").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        rule.bindings.remove(i);
    }
    if ui.button("Add key").clicked() {
        let next = (1..=9)
            .map(|n| n.to_string())
            .find(|k| !rule.bindings.iter().any(|b| &b.key == k))
            .unwrap_or_else(|| "1".into());
        rule.bindings.push(Binding {
            key: next,
            profile: profile_names.first().cloned().unwrap_or_default(),
        });
    }

    ui.add_space(6.0);
    ui.checkbox(&mut rule.track_mouse_wheel, "Mouse wheel changes slot");
    if rule.track_mouse_wheel {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "The wheel moves through the keys above in order (wheel down = next). \
             Rusticle can't see which weapon the game really selected, so this can \
             get out of sync, e.g. when a slot is empty. Press a slot key to resync.",
        );
    }
}

/// Combo box over the profile names plus "Hidden".
pub fn profile_combo(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    names: &[String],
) {
    let shown = if value == HIDDEN_PROFILE {
        "Hidden"
    } else {
        value.as_str()
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(shown)
        .width(200.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, HIDDEN_PROFILE.to_owned(), "Hidden");
            for name in names {
                ui.selectable_value(value, name.clone(), name);
            }
        });
}
