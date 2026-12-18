//! The simple page: the first thing everyone sees. Pick a crosshair, a
//! colour and a size; two switches; everything else is behind
//! "More settings". The rules live in `rusticle_core::look` and `slots`; the look in
//! `theme` (Sun = picked, Go = on).

use std::collections::HashMap;

use eframe::egui::{
    self, Color32, FontId, Rect, RichText, Sense, Stroke, TextureHandle, pos2, vec2,
};
use rusticle_core::config::{Color, Profile};
use rusticle_core::look::{self, Look, PALETTE, Size};
use rusticle_core::presets;
use rusticle_core::slots::Target;

use super::preview;
use super::theme::{self, GO, INK, LINE, LOBBY, LOBBY_HI, MIST, NIGHT, ON_SUN, SUN};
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

const TILE: f32 = 78.0;
const SWATCH: f32 = 32.0;
const PREVIEW_WIDTH: f32 = 300.0;
const HEADING: f32 = 20.0;
const MARGIN: i8 = 16;

/// Frame for the top bar.
pub fn header_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(NIGHT)
        .inner_margin(egui::Margin::symmetric(MARGIN, 10))
}

/// Frame for the bottom bar with the two switches.
pub fn footer_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(LOBBY)
        .stroke(Stroke::new(1.0, LINE))
        .inner_margin(egui::Margin::symmetric(MARGIN, 12))
}

/// Frame for the middle of the page.
pub fn body_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(NIGHT)
        .inner_margin(egui::Margin::symmetric(MARGIN, 8))
}

/// The top bar: logo, name and the big on/off switch.
pub fn header(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if let Some(logo) = logo(app, ui.ctx()) {
            ui.add(egui::Image::new(&logo).fit_to_exact_size(vec2(36.0, 36.0)));
        }
        ui.add_space(2.0);
        ui.label(
            RichText::new("Rusticle")
                .font(theme::display_font(28.0))
                .color(INK),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let on = &mut app.config.show_crosshair;
            switch(ui, on, 1.35).on_hover_text("Show or hide the crosshair on your screen.");
            let text = if *on { "Crosshair on" } else { "Crosshair off" };
            let color = if *on { INK } else { MIST };
            ui.label(
                RichText::new(text)
                    .font(theme::display_font(19.0))
                    .color(color),
            );
        });
    });
}

/// The bottom bar: the two switches and "More settings".
pub fn footer(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            let mut slots = app.config.slots_enabled();
            if switch_row(
                ui,
                &mut slots,
                "A different crosshair for each weapon",
                "In Fortnite, keys 1-5 and the pickaxe (F) each get their own.",
            ) {
                app.config.set_slots_enabled(slots);
                app.simple.target = None;
            }
            ui.add_space(8.0);
            let mut aim = app.config.aim_dot_enabled();
            if switch_row(
                ui,
                &mut aim,
                "Tiny dot while aiming",
                "Hold right-click in a game to swap to a small dot.",
            ) {
                app.config.set_aim_dot_enabled(aim);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Max), |ui| {
            let button = egui::Button::new(RichText::new("More settings").size(14.5).color(MIST))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::new(1.0, LINE));
            if ui
                .add(button)
                .on_hover_text(
                    "Exact sizes, your own image, share codes, hotkeys, fullscreen check",
                )
                .clicked()
            {
                app.tab = Tab::Designer;
            }
        });
    });
}

/// The middle: the game-scene preview on the left, the three steps on the
/// right.
pub fn show(app: &mut SettingsApp, ui: &mut egui::Ui) {
    let target = current_target(app);
    egui::Panel::left("simple_preview")
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().inner_margin(egui::Margin {
            right: MARGIN,
            ..Default::default()
        }))
        .exact_size(PREVIEW_WIDTH + f32::from(MARGIN))
        .show(ui, |ui| preview_panel(app, ui, target));

    egui::ScrollArea::vertical()
        .id_salt("simple_steps")
        .show(ui, |ui| {
            if app.config.slots_enabled() {
                target_row(app, ui, target);
                ui.add_space(14.0);
            }
            steps(app, ui, target);
            ui.add_space(8.0);
        });
}

fn current_target(app: &mut SettingsApp) -> Target {
    if !app.config.slots_enabled() {
        app.simple.target = None;
    }
    *app.simple.target.get_or_insert(Target::Main)
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::display_font(HEADING))
            .color(INK),
    );
    ui.add_space(6.0);
}

/// "Which crosshair are you changing?": Main, 1-5, Pickaxe.
fn target_row(app: &mut SettingsApp, ui: &mut egui::Ui, current: Target) {
    heading(ui, "Which crosshair are you changing?");
    let labels: Vec<String> = Target::ALL.iter().map(|t| t.label()).collect();
    let selected = Target::ALL.iter().position(|&t| t == current);
    let width = ui.available_width().min(520.0);
    if let Some(i) = segmented(ui, "targets", &labels, selected, width, true)
        && let Some(&t) = Target::ALL.get(i)
    {
        app.simple.target = Some(t);
    }
}

/// 1. Pick a crosshair, 2. Color, 3. Size.
fn steps(app: &mut SettingsApp, ui: &mut egui::Ui, target: Target) {
    let ctx = ui.ctx().clone();
    let profile = app.config.target_profile(target).cloned();
    let hidden = app.config.target_hidden(target);
    let look = profile
        .as_ref()
        .and_then(|p| look::detect(p, app.simple.hints.get(&target)));
    let color = look
        .and_then(|l| l.color)
        .or_else(|| profile.as_ref().and_then(look::shape_color))
        .unwrap_or(PALETTE[0].1);
    let size = look.map_or(Size::Medium, |l| l.size);
    let mut picked: Option<Look> = None;
    let mut hide = false;
    let mut recolor: Option<Color> = None;

    heading(ui, "1. Pick a crosshair");
    let columns = ((ui.available_width() + 8.0) / (TILE + 8.0))
        .floor()
        .max(1.0) as usize;
    egui::Grid::new("simple_tiles")
        .spacing([8.0, 10.0])
        .show(ui, |ui| {
            let mut i = 0;
            if target == Target::Pickaxe {
                if tile(ui, None, "None", hidden).clicked() {
                    hide = true;
                }
                i += 1;
            }
            for preset in presets::all() {
                let tile_look = Look {
                    color: Some(color),
                    size,
                    ..Look::of(preset.id)
                };
                let selected = !hidden && look.is_some_and(|l| l.preset == preset.id);
                let tex = app.previews.look_thumbnail(&ctx, &tile_look);
                if tile(
                    ui,
                    Some(tex.as_ref()),
                    short_name(&preset.profile),
                    selected,
                )
                .clicked()
                {
                    picked = Some(tile_look);
                }
                i += 1;
                if i % columns == 0 {
                    ui.end_row();
                }
            }
        });

    let has_crosshair = profile.is_some() && !hidden;
    ui.add_space(18.0);
    ui.add_enabled_ui(has_crosshair, |ui| {
        heading(ui, "2. Color");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (name, c) in PALETTE {
                if swatch(ui, c, has_crosshair && c == color)
                    .on_hover_text(name)
                    .clicked()
                {
                    recolor = Some(c);
                }
            }
        });
    })
    .response
    .on_disabled_hover_text("Pick a crosshair first.");

    ui.add_space(18.0);
    ui.add_enabled_ui(look.is_some() && !hidden, |ui| {
        heading(ui, "3. Size");
        let labels: Vec<String> = Size::ALL.iter().map(|s| s.label().to_owned()).collect();
        let selected = look.and_then(|_| Size::ALL.iter().position(|&s| s == size));
        if let Some(i) = segmented(ui, "sizes", &labels, selected, 330.0, false)
            && let (Some(&s), Some(l)) = (Size::ALL.get(i), look)
        {
            picked = Some(Look { size: s, ..l });
        }
    })
    .response
    .on_disabled_hover_text("Pick a crosshair first.");

    // Apply after drawing, so this frame stayed consistent.
    if hide {
        app.config.set_target_hidden(target);
    } else if let Some(l) = picked {
        set_look(app, target, l);
    } else if let Some(c) = recolor {
        match look {
            Some(l) => set_look(
                app,
                target,
                Look {
                    color: Some(c),
                    ..l
                },
            ),
            // A crosshair made in "More settings": keep its shape.
            None => {
                if let Some(mut p) = profile {
                    look::recolor(&mut p, c);
                    app.config.set_target_profile(target, p);
                }
            }
        }
    }
}

fn set_look(app: &mut SettingsApp, target: Target, look: Look) {
    if let Some(p) = look::build(&look) {
        app.config.set_target_profile(target, p);
        app.simple.hints.insert(target, look);
    }
}

fn preview_panel(app: &mut SettingsApp, ui: &mut egui::Ui, target: Target) {
    ui.add_space(4.0);
    let side = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(side, side * 0.86), Sense::hover());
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
                // As big as fits, up to 4x, in whole pixels so it stays sharp.
                let zoom = (rect.height() * ppp * 0.7 / px).floor().clamp(1.0, 4.0);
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
                theme::display_font(20.0),
                Color32::from_rgb(0x1E, 0x3A, 0x1A),
            );
        }
    }
    ui.add_space(10.0);
    let caption = match target.key() {
        Some(key) => format!("You'll see this after pressing {key} in Fortnite."),
        None if app.config.slots_enabled() => {
            "You'll see this outside Fortnite, and before you press a slot key.".into()
        }
        None => "This is your crosshair. Changes show on screen right away.".into(),
    };
    ui.label(RichText::new(caption).size(14.0).color(MIST));
    if !app.config.show_crosshair {
        ui.add_space(6.0);
        ui.label(
            RichText::new("Your crosshair is off. Turn it on at the top.")
                .size(14.0)
                .color(SUN),
        );
    }
}

/// "Thin Cross (SMG)" -> "Thin Cross": the tile has little room.
fn short_name(p: &Profile) -> &str {
    p.name.split(" (").next().unwrap_or(&p.name)
}

/// A crosshair tile. `tex` is `None` for the Pickaxe's "None" choice, and
/// `Some(None)` when the picture could not be drawn.
fn tile(
    ui: &mut egui::Ui,
    tex: Option<Option<&TextureHandle>>,
    name: &str,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(TILE, TILE + 20.0), Sense::click());
    let box_rect = Rect::from_min_size(rect.min, vec2(TILE, TILE));
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.rect_filled(box_rect, 10.0, if hovered { LOBBY_HI } else { LOBBY });
    match tex {
        Some(Some(tex)) => {
            let ppp = ui.ctx().pixels_per_point();
            let px = tex.resolution().into_iter().max().unwrap_or(1) as f32;
            let zoom = (TILE * 0.75 * ppp / px).min(1.0);
            preview::paint_centered(ui, box_rect, tex, zoom);
        }
        Some(None) => {}
        None => {
            // A ring with a slash: "no crosshair".
            let c = box_rect.center();
            let r = TILE * 0.2;
            let stroke = Stroke::new(3.0, MIST);
            painter.circle_stroke(c, r, stroke);
            let d = r * std::f32::consts::FRAC_1_SQRT_2;
            painter.line_segment([pos2(c.x - d, c.y + d), pos2(c.x + d, c.y - d)], stroke);
        }
    }
    let stroke = if selected {
        Stroke::new(3.0, SUN)
    } else {
        Stroke::new(1.0, if hovered { MIST } else { LINE })
    };
    painter.rect_stroke(box_rect, 10.0, stroke, egui::StrokeKind::Inside);
    painter.text(
        pos2(rect.center().x, box_rect.bottom() + 11.0),
        egui::Align2::CENTER_CENTER,
        name,
        FontId::proportional(12.5),
        if selected { SUN } else { MIST },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn swatch(ui: &mut egui::Ui, c: Color, selected: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(SWATCH + 10.0, SWATCH + 10.0), Sense::click());
    let painter = ui.painter();
    let center = rect.center();
    if selected {
        painter.circle_stroke(center, SWATCH / 2.0 + 3.5, Stroke::new(3.0, SUN));
    } else if response.hovered() {
        painter.circle_stroke(center, SWATCH / 2.0 + 3.5, Stroke::new(1.5, MIST));
    }
    let fill = Color32::from_rgb(c.r, c.g, c.b);
    painter.circle(center, SWATCH / 2.0, fill, Stroke::new(2.0, Color32::BLACK));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row of joined choices in one pill; the picked one is filled with Sun.
/// Returns the index clicked this frame.
fn segmented(
    ui: &mut egui::Ui,
    id: &str,
    labels: &[String],
    selected: Option<usize>,
    width: f32,
    compact: bool,
) -> Option<usize> {
    let height = 40.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter().clone();
    let radius = height / 2.0;
    let enabled = ui.is_enabled();
    painter.rect_filled(rect, radius, LOBBY);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, LINE),
        egui::StrokeKind::Inside,
    );
    let n = labels.len().max(1) as f32;
    let seg = rect.width() / n;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(rect.left() + seg * i as f32, rect.top()),
            vec2(seg, height),
        );
        let response = ui
            .interact(r, ui.make_persistent_id((id, i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let is_selected = selected == Some(i);
        if is_selected {
            painter.rect_filled(r.shrink(3.0), radius - 3.0, SUN);
        } else if response.hovered() && enabled {
            painter.rect_filled(r.shrink(3.0), radius - 3.0, LOBBY_HI);
        }
        let color = if is_selected { ON_SUN } else { INK };
        let size = if compact { 16.0 } else { 17.0 };
        painter.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            label,
            theme::display_font(size),
            color,
        );
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A big switch with a title and one line of help. Returns true if flipped.
fn switch_row(ui: &mut egui::Ui, on: &mut bool, title: &str, help: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        changed = switch(ui, on, 1.15).changed();
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                RichText::new(title)
                    .font(theme::display_font(17.0))
                    .color(INK),
            );
            ui.label(RichText::new(help).size(13.5).color(MIST));
        });
    });
    changed
}

/// An on/off switch, `scale` times the widget height. Go green when on.
fn switch(ui: &mut egui::Ui, on: &mut bool, scale: f32) -> egui::Response {
    let size = ui.spacing().interact_size.y * scale * vec2(2.0, 1.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let radius = rect.height() / 2.0;
    let off = if response.hovered() { MIST } else { LINE };
    let track = egui::lerp(egui::Rgba::from(off)..=egui::Rgba::from(GO), t);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, Color32::from(track));
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(3.0),
            radius + 3.0,
            Stroke::new(2.0, SUN),
            egui::StrokeKind::Outside,
        );
    }
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    painter.circle_filled(pos2(x, rect.center().y), radius * 0.78, INK);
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
