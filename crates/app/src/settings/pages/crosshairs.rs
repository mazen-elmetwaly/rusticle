//! Crosshairs page: search, category chips, a scrolling grid of tiles, and
//! the side panel that previews a pick live (Use keeps it, Cancel puts back
//! what was there).

use eframe::egui::{self, RichText, Sense, Ui, vec2};
use rusticle_core::config::Profile;
use rusticle_core::look::{self, Look, Size};
use rusticle_core::picker::Picker;
use rusticle_core::presets::{self, Category, Preset};
use rusticle_core::slots::Target;

use super::super::theme::{self, color};
use super::super::widgets::{self, button, icons, side_panel, tile};
use super::super::{SettingsApp, thumbs};

/// Narrowest tile; the grid fits as many columns as it can.
const MIN_TILE: f32 = 132.0;
const GAP: f32 = 14.0;

/// An open pick and what it is showing now.
pub struct Pick {
    picker: Picker,
    shown: Shown,
}

/// What the open pick is previewing on the target.
#[derive(Debug, Clone, PartialEq)]
enum Shown {
    /// Nothing clicked yet: the target still shows what it had.
    Unchanged,
    Look(Look),
    /// A Saved crosshair, by its profile name.
    Saved(String),
    /// "No crosshair" (weapon slots only).
    Hidden,
}

/// Opens a pick for `target`, cancelling an open pick for another target.
pub fn start(app: &mut SettingsApp, target: Target) {
    if let Some(pick) = &app.pick {
        if pick.picker.target() == target {
            return;
        }
        cancel(app);
    }
    app.pick = Some(Pick {
        picker: Picker::start(&app.config, target),
        shown: Shown::Unchanged,
    });
}

/// Keeps the previewed crosshair.
pub fn commit(app: &mut SettingsApp) {
    if let Some(pick) = app.pick.take() {
        pick.picker.commit(&mut app.config);
    }
}

/// Puts back what the target had when the pick started.
pub fn cancel(app: &mut SettingsApp) {
    if let Some(pick) = app.pick.take() {
        pick.picker.cancel(&mut app.config);
    }
}

/// The target a new pick is for, and the open pick (started on demand).
fn pick(app: &mut SettingsApp) -> &mut Pick {
    let target = app
        .pick
        .as_ref()
        .map_or(Target::Main, |p| p.picker.target());
    app.pick.get_or_insert_with(|| Pick {
        picker: Picker::start(&app.config, target),
        shown: Shown::Unchanged,
    })
}

fn preview_look(app: &mut SettingsApp, look: Look) {
    let p = pick(app);
    p.shown = Shown::Look(look);
    let picker = p.picker.clone();
    picker.preview(&mut app.config, &look);
}

/// Debug screenshot runs: preview a preset as if its tile was clicked.
#[cfg(debug_assertions)]
pub fn debug_preview(app: &mut SettingsApp, preset: &'static str) {
    preview_look(app, Look::of(preset));
}

fn preview_saved(app: &mut SettingsApp, profile: Profile) {
    let p = pick(app);
    p.shown = Shown::Saved(profile.name.clone());
    let picker = p.picker.clone();
    picker.preview_profile(&mut app.config, &profile);
}

/// One tile in the grid.
#[derive(Clone, Copy)]
enum Item {
    Preset(&'static Preset),
    /// Index into `config.profiles`.
    Saved(usize),
}

/// What a click in the grid asks for, applied after drawing.
enum Action {
    Preview(Look),
    PreviewSaved(usize),
    Save(Look),
    Unsave(Look),
    DeleteSaved(usize),
}

pub fn show(ui: &mut Ui, app: &mut SettingsApp) {
    let motion = app.motion;
    let open = app.pick.is_some();
    side_panel::show(ui, motion, open, |ui| side(ui, app));

    let items = items(app);
    let count = if app.show_saved {
        format!("{} saved", items.len())
    } else if app.search.trim().is_empty() && app.category.is_none() {
        format!("{} styles", items.len())
    } else {
        format!("{} shown", items.len())
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new("Crosshairs").font(theme::heading(30.0)));
        ui.add_space(6.0);
        ui.label(RichText::new(count).color(color::MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            search_box(ui, &mut app.search);
        });
    });
    ui.add_space(12.0);
    chips(ui, app);
    ui.add_space(14.0);

    if items.is_empty() {
        let text = if app.show_saved {
            "Nothing saved yet. Click the heart on a crosshair to keep it here."
        } else {
            "No crosshair matches your search."
        };
        ui.label(RichText::new(text).color(color::MUTED));
        return;
    }
    if let Some(action) = grid(ui, app, &items) {
        apply(app, action);
    }
    confirm_remove(app, ui.ctx());
}

/// The presets matching the search and category, or the Saved crosshairs.
fn items(app: &SettingsApp) -> Vec<Item> {
    if app.show_saved {
        let q = app.search.trim().to_lowercase();
        return app
            .config
            .profiles
            .iter()
            .enumerate()
            .filter(|(_, p)| p.saved && (q.is_empty() || p.name.to_lowercase().contains(&q)))
            .map(|(i, _)| Item::Saved(i))
            .collect();
    }
    presets::search(&app.search, app.category)
        .into_iter()
        .map(Item::Preset)
        .collect()
}

fn search_box(ui: &mut Ui, text: &mut String) {
    egui::Frame::NONE
        .fill(color::TILE)
        .stroke(egui::Stroke::new(1.0, color::LINE))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::search(ui.painter(), rect, color::MUTED);
                ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text("Search crosshairs")
                        .frame(egui::Frame::NONE)
                        .desired_width(220.0),
                );
            });
        });
}

/// Saved, All, then one chip per category.
fn chips(ui: &mut Ui, app: &mut SettingsApp) {
    let motion = app.motion;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        if widgets::chip::chip(ui, motion, "Saved", app.show_saved).clicked() {
            app.show_saved = true;
        }
        let all = !app.show_saved && app.category.is_none();
        if widgets::chip::chip(ui, motion, "All", all).clicked() {
            app.show_saved = false;
            app.category = None;
        }
        for c in Category::ALL {
            let on = !app.show_saved && app.category == Some(c);
            if widgets::chip::chip(ui, motion, c.label(), on).clicked() {
                app.show_saved = false;
                app.category = Some(c);
            }
        }
    });
}

/// The tile grid; only the visible rows are drawn.
fn grid(ui: &mut Ui, app: &mut SettingsApp, items: &[Item]) -> Option<Action> {
    let ctx = ui.ctx().clone();
    let width = ui.available_width();
    let columns = ((width + GAP) / (MIN_TILE + GAP)).floor().max(1.0) as usize;
    let tile_w = (width - GAP * (columns as f32 - 1.0)) / columns as f32;
    let rows = items.len().div_ceil(columns);
    let selected = selected(app);
    let mut action = None;
    ui.spacing_mut().item_spacing.y = GAP;
    egui::ScrollArea::vertical()
        .id_salt("crosshair_grid")
        .auto_shrink([false, false])
        .show_rows(ui, tile::HEIGHT, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    let from = row * columns;
                    for item in items.iter().skip(from).take(columns) {
                        ui.allocate_ui(vec2(tile_w, tile::HEIGHT), |ui| {
                            if let Some(a) = draw_item(ui, app, &ctx, *item, &selected) {
                                action = Some(a);
                            }
                        });
                    }
                });
            }
        });
    action
}

/// Which tile is highlighted: the open pick's, else the main crosshair's.
#[derive(Debug, PartialEq)]
enum Selected {
    Preset(&'static str),
    Saved(String),
    None,
}

fn selected(app: &SettingsApp) -> Selected {
    match app.pick.as_ref().map(|p| &p.shown) {
        Some(Shown::Look(l)) => return Selected::Preset(l.preset),
        Some(Shown::Saved(name)) => return Selected::Saved(name.clone()),
        Some(Shown::Hidden) => return Selected::None,
        Some(Shown::Unchanged) | None => {}
    }
    let target = app
        .pick
        .as_ref()
        .map_or(Target::Main, |p| p.picker.target());
    match app.config.target_profile(target) {
        Some(p) => look::detect(p, None).map_or(Selected::None, |l| Selected::Preset(l.preset)),
        None => Selected::None,
    }
}

fn draw_item(
    ui: &mut Ui,
    app: &mut SettingsApp,
    ctx: &egui::Context,
    item: Item,
    selected: &Selected,
) -> Option<Action> {
    match item {
        Item::Preset(preset) => {
            let look = Look::of(preset.id);
            let tex = app.thumbs.look(ctx, &look);
            let saved = app.config.saved_look(&look).is_some();
            let r = tile::tile(
                ui,
                app.motion,
                tex.as_ref(),
                preset.name,
                *selected == Selected::Preset(preset.id),
                tile::Corner::Heart { saved },
            );
            if r.corner_clicked {
                return Some(if saved {
                    Action::Unsave(look)
                } else {
                    Action::Save(look)
                });
            }
            r.clicked.then_some(Action::Preview(look))
        }
        Item::Saved(index) => {
            let profile = app.config.profiles.get(index)?.clone();
            let tex = app.thumbs.profile(ctx, &profile);
            let is_selected = *selected == Selected::Saved(profile.name.clone());
            let r = tile::tile(
                ui,
                app.motion,
                tex.as_ref(),
                &profile.name,
                is_selected,
                tile::Corner::Delete,
            );
            if r.corner_clicked {
                return Some(Action::DeleteSaved(index));
            }
            r.clicked.then_some(Action::PreviewSaved(index))
        }
    }
}

fn apply(app: &mut SettingsApp, action: Action) {
    match action {
        Action::Preview(look) => preview_look(app, look),
        Action::PreviewSaved(index) => {
            if let Some(p) = app.config.profiles.get(index).cloned() {
                preview_saved(app, p);
            }
        }
        Action::Save(look) => {
            if let Some(i) = app.config.save_look(&look) {
                let name = app.config.profiles[i].name.clone();
                app.info(format!("Saved {name:?}."));
            }
        }
        Action::Unsave(look) => {
            if let Some(i) = app.config.saved_look(&look) {
                ask_remove(app, i);
            }
        }
        Action::DeleteSaved(i) => ask_remove(app, i),
    }
}

/// Removing a Saved crosshair can't be undone, so it asks first.
fn ask_remove(app: &mut SettingsApp, index: usize) {
    app.confirm_remove = app.config.profiles.get(index).map(|p| p.name.clone());
}

fn confirm_remove(app: &mut SettingsApp, ctx: &egui::Context) {
    let Some(name) = app.confirm_remove.clone() else {
        return;
    };
    let Some(index) = app.config.profiles.iter().position(|p| p.name == name) else {
        app.confirm_remove = None;
        return;
    };
    let mut decision = None;
    let modal = egui::Modal::new(egui::Id::unique("confirm_remove")).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.label(RichText::new(format!("Remove {name:?}?")).font(theme::heading(20.0)));
        ui.label("It will be deleted from Saved. This can't be undone.");
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if button::primary(ui, "Remove").clicked() {
                decision = Some(true);
            }
            if button::secondary(ui, "Cancel").clicked() {
                decision = Some(false);
            }
        });
    });
    if modal.should_close() && decision.is_none() {
        decision = Some(false);
    }
    match decision {
        Some(true) => {
            app.confirm_remove = None;
            delete_saved(app, index);
        }
        Some(false) => app.confirm_remove = None,
        None => {}
    }
}

fn delete_saved(app: &mut SettingsApp, index: usize) {
    let name = app
        .config
        .profiles
        .get(index)
        .map(|p| p.name.clone())
        .unwrap_or_default();
    // While a pick is open, the crosshair Cancel would put back is in use.
    let result = match &app.pick {
        Some(pick) => pick.picker.delete_saved(&mut app.config, index),
        None => app.config.delete_saved(index),
    };
    match result {
        Ok(()) => {
            app.thumbs.evict_profiles();
            app.info(format!("Removed {name:?} from Saved."));
        }
        Err(e) => app.error(format!("Can't remove {name:?}: {e}.")),
    }
}

// ---- side panel ----

fn target_name(target: Target) -> String {
    match target {
        Target::Main => "Main crosshair".into(),
        Target::Slot(n) => format!("Weapon slot {n}"),
        Target::Pickaxe => "Pickaxe".into(),
    }
}

fn side(ui: &mut Ui, app: &mut SettingsApp) {
    let Some(target) = app.pick.as_ref().map(|p| p.picker.target()) else {
        return;
    };
    let shown = app.pick.as_ref().map(|p| p.shown.clone());
    ui.label(RichText::new("Choosing for").color(color::MUTED));
    ui.label(RichText::new(target_name(target)).font(theme::heading(22.0)));
    ui.add_space(10.0);

    big_preview(ui, app, target);
    ui.add_space(8.0);
    let name = match &shown {
        Some(Shown::Look(l)) => presets::by_id(l.preset).map_or("", |p| p.name).to_owned(),
        Some(Shown::Saved(n)) => n.clone(),
        Some(Shown::Hidden) => "No crosshair".into(),
        Some(Shown::Unchanged) | None => "Click a crosshair to try it".into(),
    };
    ui.label(RichText::new(name).font(theme::body(15.0)).strong());
    ui.add_space(12.0);

    if let Some(Shown::Look(look)) = shown {
        look_controls(ui, app, look);
    }
    if target != Target::Main
        && widgets::button::secondary(ui, "No crosshair")
            .on_hover_text("Hide the crosshair while this slot is selected.")
            .clicked()
    {
        app.config.set_target_hidden(target);
        if let Some(p) = &mut app.pick {
            p.shown = Shown::Hidden;
        }
    }

    ui.add_space(16.0);
    ui.horizontal(|ui| {
        if button::primary(ui, "Use this crosshair").clicked() {
            commit(app);
        }
        if button::secondary(ui, "Cancel").clicked() {
            cancel(app);
        }
    });
}

/// Colour, size, glow, outline and Save for a library look.
fn look_controls(ui: &mut Ui, app: &mut SettingsApp, look: Look) {
    let motion = app.motion;
    let mut next = look;
    ui.label(RichText::new("Colour").color(color::MUTED));
    if let Some(c) = widgets::color_row::color_row(ui, look.color) {
        next.color = c;
    }
    ui.add_space(10.0);
    ui.label(RichText::new("Size").color(color::MUTED));
    ui.horizontal(|ui| {
        for size in Size::ALL {
            if widgets::chip::chip(ui, motion, size.label(), look.size == size).clicked() {
                next.size = size;
            }
        }
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let mut glow = look.glow;
        if widgets::switch(ui, motion, &mut glow, egui::Id::unique("side_glow")).clicked() {
            next.glow = glow;
        }
        ui.label("Glow");
        ui.add_space(18.0);
        let mut outline = look.outline;
        if widgets::switch(ui, motion, &mut outline, egui::Id::unique("side_outline")).clicked() {
            next.outline = outline;
        }
        ui.label("Outline");
    });
    ui.add_space(10.0);
    let saved = app.config.saved_look(&look).is_some();
    let label = if saved { "In Saved" } else { "Save" };
    if ui
        .add_enabled_ui(!saved, |ui| widgets::button::secondary(ui, label))
        .inner
        .on_hover_text("Keep this version (colour and size) in Saved.")
        .clicked()
    {
        apply(app, Action::Save(look));
    }
    if next != look {
        preview_look(app, next);
    }
    ui.add_space(6.0);
}

/// The target's crosshair over the little game scene.
fn big_preview(ui: &mut Ui, app: &mut SettingsApp, target: Target) {
    let width = ui.available_width().min(side_panel::WIDTH - 40.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, width * 0.7), Sense::hover());
    theme::paint_scene(ui.painter(), rect);
    let ctx = ui.ctx().clone();
    let shown = if app.config.target_hidden(target) {
        None
    } else {
        app.config.target_profile(target).cloned()
    };
    match shown {
        Some(profile) => match app.previews.designer(&ctx, &profile) {
            Ok(tex) => {
                let ppp = ctx.pixels_per_point();
                let px = tex.resolution().into_iter().max().unwrap_or(1) as f32;
                // As big as fits, up to 3x, in whole pixels so it stays sharp.
                let zoom = (rect.height() * ppp * 0.7 / px).floor().clamp(1.0, 3.0);
                thumbs::paint_centered(ui, rect, tex, zoom);
            }
            Err(e) => {
                ui.colored_label(color::DANGER, e);
            }
        },
        None => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No crosshair",
                theme::heading(20.0),
                egui::Color32::from_rgb(0x1E, 0x3A, 0x1A),
            );
        }
    }
}
