//! Profiles tab (PLAN.md §4.2): list, rename, duplicate, delete, reorder,
//! share codes and the built-in preset library.

use eframe::egui;
use rusticle_core::config::{Dot, Profile};
use rusticle_core::sharecode;

use super::SettingsApp;
use super::preview::Backdrop;

#[derive(Default)]
pub struct State {
    /// Rename text box and the profile name it was filled from.
    rename: String,
    rename_source: Option<String>,
    import: String,
    export: Option<sharecode::Encoded>,
    /// Profile waiting for delete confirmation.
    confirm_delete: Option<usize>,
}

const THUMB: f32 = 72.0;
const CARD_WIDTH: f32 = 124.0;

pub fn show(app: &mut SettingsApp, ui: &mut egui::Ui) {
    egui::Panel::left("profile_list")
        .resizable(false)
        .exact_size(250.0)
        .show(ui, |ui| list(app, ui));

    egui::ScrollArea::vertical()
        .id_salt("profile_details")
        .show(ui, |ui| {
            rename(app, ui);
            ui.separator();
            share(app, ui);
            ui.separator();
            library(app, ui);
        });

    confirm_delete(app, ui.ctx());
}

fn list(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Your profiles");
    let n = app.config.profiles.len();
    ui.horizontal_wrapped(|ui| {
        if ui.button("New").clicked() {
            let blank = Profile {
                dot: Dot {
                    enabled: true,
                    ..Dot::default()
                },
                ..Profile::default()
            };
            app.selected = app.config.add_profile(blank);
        }
        if ui.button("Duplicate").clicked()
            && let Some(i) = app.config.duplicate_profile(app.selected)
        {
            app.selected = i;
        }
        if ui
            .add_enabled(n > 1, egui::Button::new("Delete…"))
            .clicked()
        {
            app.profiles.confirm_delete = Some(app.selected);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(app.selected > 0, egui::Button::new("Move up"))
            .clicked()
        {
            app.config.move_profile(app.selected, app.selected - 1);
            app.selected -= 1;
        }
        if ui
            .add_enabled(app.selected + 1 < n, egui::Button::new("Move down"))
            .clicked()
        {
            app.config.move_profile(app.selected, app.selected + 1);
            app.selected += 1;
        }
        let is_default = app
            .config
            .profiles
            .get(app.selected)
            .is_some_and(|p| p.name == app.config.default_profile);
        if ui
            .add_enabled(!is_default, egui::Button::new("Set as default"))
            .on_hover_text("Shown when no game rule applies.")
            .clicked()
            && let Some(p) = app.config.profiles.get(app.selected)
        {
            app.config.default_profile = p.name.clone();
        }
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("profile_list_scroll")
        .show(ui, |ui| {
            for (i, p) in app.config.profiles.iter().enumerate() {
                let label = if p.name == app.config.default_profile {
                    format!("★ {}", p.name)
                } else {
                    p.name.clone()
                };
                if ui.selectable_label(app.selected == i, label).clicked() {
                    app.selected = i;
                }
            }
        });
}

fn rename(app: &mut SettingsApp, ui: &mut egui::Ui) {
    let Some(current) = app
        .config
        .profiles
        .get(app.selected)
        .map(|p| p.name.clone())
    else {
        return;
    };
    let st = &mut app.profiles;
    if st.rename_source.as_deref() != Some(current.as_str()) {
        st.rename.clone_from(&current);
        st.rename_source = Some(current.clone());
    }
    ui.heading("Selected profile");
    let mut submit = false;
    ui.horizontal(|ui| {
        ui.label("Name");
        let edit = ui.add(egui::TextEdit::singleline(&mut st.rename).desired_width(240.0));
        submit |= edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        submit |= ui
            .add_enabled(st.rename.trim() != current, egui::Button::new("Rename"))
            .clicked();
    });
    ui.weak("Renaming also updates the default profile, the aim action and key bindings.");
    if submit {
        let new_name = st.rename.clone();
        match app.config.rename_profile(app.selected, &new_name) {
            Ok(()) => app.profiles.rename_source = None,
            Err(e) => app.error(e.to_string()),
        }
    }
}

fn share(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Share codes");
    ui.horizontal(|ui| {
        if ui.button("Copy share code").clicked()
            && let Some(p) = app.config.profiles.get(app.selected)
        {
            let encoded = sharecode::encode(p);
            ui.ctx().copy_text(encoded.code.clone());
            let msg = format!("Share code for {:?} copied to the clipboard.", p.name);
            app.profiles.export = Some(encoded);
            app.info(msg);
        }
        ui.weak("for the selected profile");
    });
    if let Some(export) = &app.profiles.export {
        let mut code = export.code.as_str();
        ui.add(
            egui::TextEdit::multiline(&mut code)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .code_editor(),
        );
        if export.image_omitted {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "This profile uses a custom PNG. The code only contains the shape \
                 settings; the image itself is not included.",
            );
        }
    }
    ui.add_space(6.0);
    ui.label("Import a code:");
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.profiles.import)
                .hint_text("RUS1-…")
                .desired_width(360.0),
        );
        if ui
            .add_enabled(
                !app.profiles.import.trim().is_empty(),
                egui::Button::new("Import"),
            )
            .clicked()
        {
            match sharecode::decode(&app.profiles.import) {
                Ok(profile) => {
                    app.selected = app.config.add_profile(profile);
                    let name = app.config.profiles[app.selected].name.clone();
                    app.profiles.import.clear();
                    app.info(format!("Imported as {name:?}."));
                }
                Err(e) => app.error(format!("Can't import: {e}.")),
            }
        }
    });
}

fn library(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Preset library");
    ui.weak("Built-in Fortnite-style crosshairs. \"Add\" makes an editable copy.");
    ui.add_space(4.0);
    let ctx = ui.ctx().clone();
    let mut add = None;
    let columns = ((ui.available_width() / CARD_WIDTH).floor() as usize).max(1);
    egui::Grid::new("preset_library")
        .spacing([6.0, 6.0])
        .show(ui, |ui| {
            for (i, (preset, tex)) in app.previews.thumbnails(&ctx).iter().enumerate() {
                ui.vertical_centered(|ui| {
                    ui.set_width(CARD_WIDTH - 6.0);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(THUMB, THUMB), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 4.0, Backdrop::Dark.color());
                    // Big presets are shrunk to fit; small ones stay pixel-exact.
                    let ppp = ui.ctx().pixels_per_point();
                    let side = tex.resolution().into_iter().max().unwrap_or(1) as f32;
                    let zoom = (THUMB * ppp / side).min(1.0);
                    super::preview::paint_centered(ui, rect, tex, zoom);
                    ui.label(egui::RichText::new(&preset.profile.name).small());
                    if ui.small_button("Add").clicked() {
                        add = Some(preset.profile.clone());
                    }
                });
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
    if let Some(profile) = add {
        app.selected = app.config.add_profile(profile);
        let name = app.config.profiles[app.selected].name.clone();
        app.info(format!("Added {name:?}. Edit it in the Designer tab."));
    }
}

fn confirm_delete(app: &mut SettingsApp, ctx: &egui::Context) {
    let Some(index) = app.profiles.confirm_delete else {
        return;
    };
    let Some(name) = app.config.profiles.get(index).map(|p| p.name.clone()) else {
        app.profiles.confirm_delete = None;
        return;
    };
    let uses = app.config.profile_uses(&name);
    let mut decision = None;
    let modal = egui::Modal::new(egui::Id::unique("confirm_delete")).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.heading(format!("Delete {name:?}?"));
        if uses.is_empty() {
            ui.label("Nothing else uses this profile.");
        } else {
            ui.label("It is used by:");
            for u in &uses {
                ui.label(format!("• {u}"));
            }
            ui.label("Those will switch to the default profile.");
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Delete").clicked() {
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
            app.profiles.confirm_delete = None;
            match app.config.delete_profile(index) {
                Ok(()) => app.info(format!("Deleted {name:?}.")),
                Err(e) => app.error(e.to_string()),
            }
        }
        Some(false) => app.profiles.confirm_delete = None,
        None => {}
    }
}
