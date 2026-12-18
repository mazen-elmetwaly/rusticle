//! Weapon slots page: the per-weapon switch, one tile per slot (each opens
//! the crosshair picker for that slot), and the aiming dot.

use eframe::egui::{self, RichText, Ui, vec2};
use rusticle_core::slots::{AIM_PROFILE, Target};

use super::super::theme::{self, color};
use super::super::widgets::tile;
use super::super::{Page, SettingsApp};
use super::{card, crosshairs, hint, switch_row, title};

const SLOT_TILE: f32 = 150.0;

pub fn show(ui: &mut Ui, app: &mut SettingsApp) {
    title(ui, "Weapon slots", None);
    egui::ScrollArea::vertical()
        .id_salt("weapon_slots")
        .show(ui, |ui| {
            card(ui, "Fortnite weapon crosshairs", |ui| {
                let mut on = app.config.slots_enabled();
                if switch_row(
                    ui,
                    app.motion,
                    &mut on,
                    "A different crosshair for each weapon",
                    "Keys 1-5 and the pickaxe (F) each get their own. Only while Fortnite is focused.",
                ) {
                    if !on {
                        crosshairs::cancel(app);
                    }
                    app.config.set_slots_enabled(on);
                }
                if on {
                    ui.add_space(12.0);
                    slots(ui, app);
                }
            });
            card(ui, "Aiming", |ui| {
                let mut on = app.config.aim_dot_enabled();
                if switch_row(
                    ui,
                    app.motion,
                    &mut on,
                    "Tiny dot while aiming",
                    "Hold right-click in a game to swap to a small dot.",
                ) {
                    app.config.set_aim_dot_enabled(on);
                }
                if on {
                    ui.add_space(12.0);
                    aim_tile(ui, app);
                }
            });
        });
}

/// Main, 1-5 and Pickaxe. A click opens the picker for that slot.
fn slots(ui: &mut Ui, app: &mut SettingsApp) {
    let ctx = ui.ctx().clone();
    let mut open = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for target in Target::ALL {
            let hidden = app.config.target_hidden(target);
            let profile = app.config.target_profile(target).cloned();
            let tex = match (&profile, hidden) {
                (Some(p), false) => app.thumbs.profile(&ctx, p),
                _ => None,
            };
            let name = match target {
                Target::Main => "Main".to_owned(),
                Target::Slot(n) => format!("Slot {n}"),
                Target::Pickaxe => "Pickaxe".to_owned(),
            };
            let name = if hidden {
                format!("{name} · hidden")
            } else {
                name
            };
            ui.allocate_ui(vec2(SLOT_TILE, tile::HEIGHT), |ui| {
                let r = tile::tile(
                    ui,
                    app.motion,
                    tex.as_ref(),
                    &name,
                    false,
                    tile::Corner::None,
                );
                if r.clicked {
                    open = Some(target);
                }
            })
            .response
            .on_hover_text(match target.key() {
                Some(key) => format!("Shown after you press {key} in Fortnite. Click to change."),
                None => "Shown outside Fortnite and before you press a slot key. Click to change."
                    .to_owned(),
            });
        }
    });
    hint(ui, "Main is also the crosshair you see outside Fortnite.");
    if let Some(target) = open {
        crosshairs::start(app, target);
        app.open_page(&ctx, Page::Crosshairs);
    }
}

/// The aiming dot's crosshair. It is edited in the Designer.
fn aim_tile(ui: &mut Ui, app: &mut SettingsApp) {
    let ctx = ui.ctx().clone();
    let profile = app.config.profile(AIM_PROFILE).cloned();
    let tex = profile.as_ref().and_then(|p| app.thumbs.profile(&ctx, p));
    let mut edit = false;
    ui.horizontal(|ui| {
        ui.allocate_ui(vec2(SLOT_TILE, tile::HEIGHT), |ui| {
            edit = tile::tile(
                ui,
                app.motion,
                tex.as_ref(),
                AIM_PROFILE,
                false,
                tile::Corner::None,
            )
            .clicked;
        });
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new("While you aim")
                    .font(theme::body(15.0))
                    .strong(),
            );
            ui.label(
                RichText::new("Click it to change its size or colour in the Designer.")
                    .color(color::MUTED),
            );
        });
    });
    if edit
        && let Some(i) = app
            .config
            .profiles
            .iter()
            .position(|p| p.name == AIM_PROFILE)
    {
        app.selected = i;
        app.open_page(&ctx, Page::Designer);
    }
}
