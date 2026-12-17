//! The simple page: the first thing everyone sees. Pick a crosshair, a
//! colour and a size; two switches; everything else is behind
//! "More settings ›". The rules live in `rusticle_core::simple`.

use std::collections::HashMap;

use eframe::egui::{self, Color32, RichText, Sense, Stroke, TextureHandle, vec2};
use rusticle_core::config::{Color, Profile};
use rusticle_core::presets;
use rusticle_core::simple::{self, Look, PALETTE, Size, Target};

use super::preview::{self, Backdrop};
use super::{SettingsApp, Tab};

/// What the simple page remembers while it is open.
#[derive(Default)]
pub struct State {
    /// Which crosshair the three steps edit (Main unless weapon slots are on).
    target: Option<Target>,
    /// The look last picked per target. Some looks draw the same pixels, so
    /// this keeps the highlight on the tile the user actually clicked.
    hints: HashMap<Target, Look>,
    logo: Option<TextureHandle>,
}

const TILE: f32 = 76.0;
const SWATCH: f32 = 34.0;
const PREVIEW_WIDTH: f32 = 290.0;
const BIG: f32 = 19.0;
const ACCENT: Color32 = Color32::from_rgb(0x2B, 0xFF, 0x6A);

/// The top bar: logo, name and the big ON/OFF switch.
pub fn header(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if let Some(logo) = logo(app, ui.ctx()) {
            ui.add(egui::Image::new(&logo).fit_to_exact_size(vec2(32.0, 32.0)));
        }
        ui.label(RichText::new("Rusticle").size(24.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let on = &mut app.config.show_crosshair;
            switch(ui, on, 1.3).on_hover_text("Show or hide the crosshair on your screen.");
            let text = if *on { "Crosshair ON" } else { "Crosshair OFF" };
            ui.label(RichText::new(text).size(BIG).strong());
        });
    });
    ui.add_space(6.0);
}

/// The bottom bar: the two switches and "More settings ›".
pub fn footer(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    let mut slots = app.config.slots_enabled();
    if switch_row(
        ui,
        &mut slots,
        "Different crosshair for each weapon slot",
        "In Fortnite, keys 1-5 and F (pickaxe) each get their own crosshair.",
    ) {
        app.config.set_slots_enabled(slots);
        app.simple.target = None;
    }
    ui.add_space(6.0);
    let mut aim = app.config.aim_dot_enabled();
    if switch_row(
        ui,
        &mut aim,
        "Small dot while aiming",
        "While you hold right-click in a game, the crosshair turns into a tiny dot.",
    ) {
        app.config.set_aim_dot_enabled(aim);
    }
    ui.add_space(4.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui
            .button(RichText::new("More settings ›").size(15.0))
            .on_hover_text("Exact sizes, your own image, share codes, hotkeys, fullscreen check…")
            .clicked()
        {
            app.tab = Tab::Designer;
        }
    });
    ui.add_space(4.0);
}

/// The middle: preview on the left, the three steps on the right.
pub fn show(app: &mut SettingsApp, ui: &mut egui::Ui) {
    let target = current_target(app);
    egui::Panel::left("simple_preview")
        .resizable(false)
        .exact_size(PREVIEW_WIDTH)
        .show(ui, |ui| preview_panel(app, ui, target));

    egui::ScrollArea::vertical()
        .id_salt("simple_steps")
        .show(ui, |ui| {
            ui.add_space(4.0);
            if app.config.slots_enabled() {
                target_row(app, ui, target);
                ui.add_space(10.0);
            }
            steps(app, ui, target);
        });
}

fn current_target(app: &mut SettingsApp) -> Target {
    if !app.config.slots_enabled() {
        app.simple.target = None;
    }
    *app.simple.target.get_or_insert(Target::Main)
}

/// "Which one are you changing?": Main, 1-5, Pickaxe.
fn target_row(app: &mut SettingsApp, ui: &mut egui::Ui, current: Target) {
    ui.label(
        RichText::new("Which one are you changing?")
            .size(BIG)
            .strong(),
    );
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for t in Target::ALL {
            let selected = t == current;
            let label = RichText::new(t.label()).size(17.0);
            let button = egui::Button::new(label).selected(selected).min_size(vec2(
                if matches!(t, Target::Slot(_)) {
                    44.0
                } else {
                    80.0
                },
                38.0,
            ));
            let hover = match t.key() {
                Some(key) => format!("The crosshair you get after pressing {key} in Fortnite."),
                None => "The crosshair outside Fortnite, and before you press a slot key.".into(),
            };
            if ui.add(button).on_hover_text(hover).clicked() {
                app.simple.target = Some(t);
            }
        }
    });
}

/// 1. Pick a crosshair, 2. Color, 3. Size.
fn steps(app: &mut SettingsApp, ui: &mut egui::Ui, target: Target) {
    let ctx = ui.ctx().clone();
    let profile = app.config.target_profile(target).cloned();
    let hidden = app.config.target_hidden(target);
    let look = profile
        .as_ref()
        .and_then(|p| simple::detect(p, app.simple.hints.get(&target)));
    let color = look
        .map(|l| l.color)
        .or_else(|| profile.as_ref().and_then(simple::shape_color))
        .unwrap_or(PALETTE[0].1);
    let size = look.map_or(Size::Medium, |l| l.size);
    let mut picked: Option<Look> = None;
    let mut hide = false;
    let mut recolor: Option<Color> = None;

    ui.label(RichText::new("1. Pick a crosshair").size(BIG).strong());
    ui.add_space(4.0);
    let columns = ((ui.available_width() / (TILE + 8.0)).floor() as usize).max(1);
    egui::Grid::new("simple_tiles")
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            let mut i = 0;
            if target == Target::Pickaxe {
                if none_tile(ui, hidden).clicked() {
                    hide = true;
                }
                i += 1;
            }
            for preset in presets::all() {
                let tile_look = Look {
                    preset: preset.id,
                    color,
                    size,
                };
                let selected = !hidden && look.is_some_and(|l| l.preset == preset.id);
                let tex = app.previews.look_thumbnail(&ctx, &tile_look);
                if tile(ui, tex.as_ref(), short_name(&preset.profile), selected).clicked() {
                    picked = Some(tile_look);
                }
                i += 1;
                if i % columns == 0 {
                    ui.end_row();
                }
            }
        });

    ui.add_space(14.0);
    let has_crosshair = profile.is_some() && !hidden;
    ui.add_enabled_ui(has_crosshair, |ui| {
        ui.label(RichText::new("2. Color").size(BIG).strong());
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (name, c) in PALETTE {
                let selected = has_crosshair && c == color;
                if swatch(ui, c, selected).on_hover_text(name).clicked() {
                    recolor = Some(c);
                }
            }
        });
    })
    .response
    .on_disabled_hover_text("Pick a crosshair first.");

    ui.add_space(14.0);
    ui.add_enabled_ui(look.is_some() && !hidden, |ui| {
        ui.label(RichText::new("3. Size").size(BIG).strong());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for s in Size::ALL {
                let button = egui::Button::new(RichText::new(s.label()).size(17.0))
                    .selected(look.is_some() && s == size)
                    .min_size(vec2(96.0, 38.0));
                if ui.add(button).clicked()
                    && let Some(l) = look
                {
                    picked = Some(Look { size: s, ..l });
                }
            }
        });
    })
    .response
    .on_disabled_hover_text("Pick a crosshair first.");

    // Apply after drawing, so this frame stayed consistent.
    if hide {
        app.config.set_target_hidden(target);
    } else if let Some(l) = picked {
        if let Some(p) = simple::build(&l) {
            app.config.set_target_profile(target, p);
            app.simple.hints.insert(target, l);
        }
    } else if let Some(c) = recolor {
        match look {
            Some(l) => {
                let l = Look { color: c, ..l };
                if let Some(p) = simple::build(&l) {
                    app.config.set_target_profile(target, p);
                    app.simple.hints.insert(target, l);
                }
            }
            // A crosshair made in "More settings": keep its shape.
            None => {
                if let Some(mut p) = profile {
                    simple::recolor(&mut p, c);
                    app.config.set_target_profile(target, p);
                }
            }
        }
    }
}

fn preview_panel(app: &mut SettingsApp, ui: &mut egui::Ui, target: Target) {
    ui.add_space(4.0);
    let width = ui.available_width() - 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, width), Sense::hover());
    ui.painter()
        .rect_filled(rect, 10.0, Backdrop::Grass.color());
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
                let side = tex.resolution().into_iter().max().unwrap_or(1) as f32;
                // As big as fits, up to 4x, in whole pixels so it stays sharp.
                let zoom = (rect.width() * ppp * 0.8 / side).floor().clamp(1.0, 4.0);
                preview::paint_centered(ui, rect, tex, zoom);
            }
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
        },
        None => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "No crosshair",
                egui::FontId::proportional(18.0),
                Color32::WHITE,
            );
        }
    }
    ui.add_space(6.0);
    let caption = match target.key() {
        Some(key) => format!("Shows after you press {key} in Fortnite."),
        None if app.config.slots_enabled() => {
            "Shows outside Fortnite and before you press a slot key.".into()
        }
        None => "This is your crosshair. It changes on screen right away.".into(),
    };
    ui.label(RichText::new(caption).size(14.0));
    if !app.config.show_crosshair {
        ui.add_space(4.0);
        ui.colored_label(
            ui.visuals().warn_fg_color,
            RichText::new("The crosshair is OFF. Turn it ON at the top.").size(14.0),
        );
    }
}

/// "Thin Cross (SMG)" -> "Thin Cross": the tile has little room.
fn short_name(p: &Profile) -> &str {
    p.name.split(" (").next().unwrap_or(&p.name)
}

fn tile(
    ui: &mut egui::Ui,
    tex: Option<&TextureHandle>,
    name: &str,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(TILE, TILE + 18.0), Sense::click());
    let box_rect = egui::Rect::from_min_size(rect.min, vec2(TILE, TILE));
    let painter = ui.painter();
    painter.rect_filled(box_rect, 8.0, Backdrop::Dark.color());
    if let Some(tex) = tex {
        let ppp = ui.ctx().pixels_per_point();
        let side = tex.resolution().into_iter().max().unwrap_or(1) as f32;
        let zoom = (TILE * 0.8 * ppp / side).min(1.0);
        preview::paint_centered(ui, box_rect, tex, zoom);
    }
    let stroke = if selected {
        Stroke::new(3.0, ACCENT)
    } else if response.hovered() {
        Stroke::new(1.5, Color32::from_gray(160))
    } else {
        Stroke::new(1.0, Color32::from_gray(70))
    };
    painter.rect_stroke(box_rect, 8.0, stroke, egui::StrokeKind::Inside);
    painter.text(
        egui::pos2(rect.center().x, box_rect.bottom() + 10.0),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(12.5),
        ui.visuals().text_color(),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The Pickaxe's "no crosshair" choice.
fn none_tile(ui: &mut egui::Ui, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(TILE, TILE + 18.0), Sense::click());
    let box_rect = egui::Rect::from_min_size(rect.min, vec2(TILE, TILE));
    let painter = ui.painter();
    painter.rect_filled(box_rect, 8.0, Backdrop::Dark.color());
    painter.text(
        box_rect.center(),
        egui::Align2::CENTER_CENTER,
        "⊘",
        egui::FontId::proportional(30.0),
        Color32::from_gray(170),
    );
    let stroke = if selected {
        Stroke::new(3.0, ACCENT)
    } else {
        Stroke::new(1.0, Color32::from_gray(70))
    };
    painter.rect_stroke(box_rect, 8.0, stroke, egui::StrokeKind::Inside);
    painter.text(
        egui::pos2(rect.center().x, box_rect.bottom() + 10.0),
        egui::Align2::CENTER_CENTER,
        "None",
        egui::FontId::proportional(12.5),
        ui.visuals().text_color(),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn swatch(ui: &mut egui::Ui, c: Color, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(SWATCH + 6.0, SWATCH + 6.0), Sense::click());
    let painter = ui.painter();
    let center = rect.center();
    let fill = Color32::from_rgb(c.r, c.g, c.b);
    if selected {
        painter.circle_stroke(center, SWATCH / 2.0 + 2.0, Stroke::new(3.0, Color32::WHITE));
    }
    painter.circle(
        center,
        SWATCH / 2.0 - 1.0,
        fill,
        Stroke::new(1.5, Color32::BLACK),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A big switch with a title and one line of help. Returns true if flipped.
fn switch_row(ui: &mut egui::Ui, on: &mut bool, title: &str, help: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        changed = switch(ui, on, 1.1).changed();
        ui.vertical(|ui| {
            ui.label(RichText::new(title).size(17.0).strong());
            ui.label(RichText::new(help).size(13.5).weak());
        });
    });
    changed
}

/// An iOS-style on/off switch, `scale` times the text height.
fn switch(ui: &mut egui::Ui, on: &mut bool, scale: f32) -> egui::Response {
    let size = ui.spacing().interact_size.y * scale * vec2(2.0, 1.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let radius = rect.height() / 2.0;
    let track = if *on {
        Color32::from_rgb(0x1F, 0xB8, 0x4E)
    } else {
        Color32::from_gray(90)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, radius, track);
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    painter.circle_filled(egui::pos2(x, rect.center().y), radius * 0.8, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn logo(app: &mut SettingsApp, ctx: &egui::Context) -> Option<TextureHandle> {
    if app.simple.logo.is_none() {
        let img = rusticle_core::render::decode_png(crate::logo::PNG).ok()?;
        let size = [img.width as usize, img.height as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba);
        app.simple.logo = Some(ctx.load_texture("logo", image, egui::TextureOptions::LINEAR));
    }
    app.simple.logo.clone()
}
