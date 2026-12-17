//! Designer tab (PLAN.md §4.1): shape editor with a live preview.

use eframe::egui::{self, Slider};
use rusticle_core::config::{
    Color, IMAGE_SCALE_RANGE, MAX_OFFSET, MAX_OUTLINE, MAX_SIZE, MAX_THICKNESS, Outline,
};

use super::SettingsApp;
use super::preview::{self, Backdrop};

pub struct State {
    zoom: u32,
    backdrop: Backdrop,
}

impl Default for State {
    fn default() -> Self {
        Self {
            zoom: 4,
            backdrop: Backdrop::Dark,
        }
    }
}

const PREVIEW_HEIGHT: f32 = 300.0;

pub fn show(app: &mut SettingsApp, ui: &mut egui::Ui) {
    profile_picker(app, ui);
    ui.separator();

    egui::Panel::right("designer_preview")
        .resizable(false)
        .exact_size(320.0)
        .show(ui, |ui| preview_panel(app, ui));

    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical()
        .id_salt("designer_controls")
        .show(ui, |ui| {
            let picking = app.picker.is_some();
            let Some(p) = app.config.profiles.get_mut(app.selected) else {
                return;
            };

            ui.horizontal(|ui| {
                ui.checkbox(&mut p.antialias, "Anti-aliasing")
                    .on_hover_text("Off gives a pixel-sharp crosshair.");
                ui.separator();
                ui.label("Offset X");
                ui.add(egui::DragValue::new(&mut p.offset[0]).range(-MAX_OFFSET..=MAX_OFFSET));
                ui.label("Y");
                ui.add(egui::DragValue::new(&mut p.offset[1]).range(-MAX_OFFSET..=MAX_OFFSET));
                if ui.small_button("Center").clicked() {
                    p.offset = [0, 0];
                }
            });
            ui.add_space(4.0);

            let c = &mut p.cross;
            section(ui, "Cross", &mut c.enabled, |ui| {
                ui.add(Slider::new(&mut c.length, 0..=MAX_SIZE).text("Arm length"));
                ui.add(Slider::new(&mut c.thickness, 1..=MAX_THICKNESS).text("Thickness"));
                ui.add(Slider::new(&mut c.gap, 0..=MAX_SIZE).text("Gap"));
                ui.horizontal(|ui| {
                    ui.label("Arms:");
                    ui.checkbox(&mut c.arms.top, "Top");
                    ui.checkbox(&mut c.arms.bottom, "Bottom");
                    ui.checkbox(&mut c.arms.left, "Left");
                    ui.checkbox(&mut c.arms.right, "Right");
                });
                style(ui, &mut c.color, &mut c.opacity, &mut c.outline);
            });

            let d = &mut p.dot;
            section(ui, "Dot", &mut d.enabled, |ui| {
                ui.add(Slider::new(&mut d.radius, 1..=MAX_SIZE).text("Radius"));
                style(ui, &mut d.color, &mut d.opacity, &mut d.outline);
            });

            let ci = &mut p.circle;
            section(ui, "Circle", &mut ci.enabled, |ui| {
                ui.add(Slider::new(&mut ci.radius, 1..=MAX_SIZE).text("Radius"));
                ui.add(Slider::new(&mut ci.thickness, 1..=MAX_THICKNESS).text("Thickness"));
                style(ui, &mut ci.color, &mut ci.opacity, &mut ci.outline);
            });

            let s = &mut p.square;
            section(ui, "Square", &mut s.enabled, |ui| {
                ui.add(Slider::new(&mut s.size, 2..=MAX_SIZE * 2).text("Size"));
                ui.add(Slider::new(&mut s.thickness, 1..=MAX_THICKNESS).text("Thickness"));
                style(ui, &mut s.color, &mut s.opacity, &mut s.outline);
            });

            let img = &mut p.image;
            let mut choose = false;
            let has_file = !img.path.trim().is_empty();
            egui::CollapsingHeader::new("Custom image (PNG)")
                .default_open(img.enabled)
                .show(ui, |ui| {
                    ui.add_enabled(
                        has_file,
                        egui::Checkbox::new(&mut img.enabled, "Show image"),
                    );
                    ui.horizontal(|ui| {
                        let label = if picking {
                            "Choosing…"
                        } else {
                            "Choose PNG…"
                        };
                        choose = ui.add_enabled(!picking, egui::Button::new(label)).clicked();
                        if has_file {
                            ui.monospace(&img.path);
                        } else {
                            ui.weak("No image chosen");
                        }
                    });
                    ui.add(
                        Slider::new(&mut img.scale, IMAGE_SCALE_RANGE)
                            .logarithmic(true)
                            .text("Scale"),
                    );
                    ui.weak("The file is copied into %APPDATA%\\Rusticle\\images.");
                });
            if choose {
                app.choose_image(&ctx);
            }
        });
}

/// Combo box that picks which profile the designer edits.
pub fn profile_picker(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("Profile:");
        let current = app
            .config
            .profiles
            .get(app.selected)
            .map_or("", |p| p.name.as_str());
        egui::ComboBox::from_id_salt("designer_profile")
            .selected_text(current)
            .width(240.0)
            .show_ui(ui, |ui| {
                for (i, p) in app.config.profiles.iter().enumerate() {
                    ui.selectable_value(&mut app.selected, i, &p.name);
                }
            });
        if app
            .config
            .profiles
            .get(app.selected)
            .is_some_and(|p| p.name == app.config.default_profile)
        {
            ui.weak("(default profile)");
        }
    });
}

/// A collapsible shape section whose header has an on/off checkbox.
fn section(ui: &mut egui::Ui, title: &str, enabled: &mut bool, body: impl FnOnce(&mut egui::Ui)) {
    let id = ui.make_persistent_id(title);
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, *enabled)
        .show_header(ui, |ui| {
            ui.checkbox(enabled, egui::RichText::new(title).strong());
        })
        .body(|ui| {
            ui.add_enabled_ui(*enabled, body);
        });
}

/// Colour, opacity and outline controls shared by every shape.
fn style(ui: &mut egui::Ui, color: &mut Color, opacity: &mut f32, outline: &mut Outline) {
    ui.horizontal(|ui| {
        ui.label("Color");
        color_button(ui, color);
        ui.add(
            Slider::new(opacity, 0.0..=1.0)
                .text("Opacity")
                .custom_formatter(|v, _| format!("{:.0} %", v * 100.0))
                .custom_parser(|s| {
                    s.trim_end_matches([' ', '%'])
                        .parse::<f64>()
                        .ok()
                        .map(|v| v / 100.0)
                }),
        );
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut outline.enabled, "Outline");
        ui.add_enabled_ui(outline.enabled, |ui| {
            ui.add(Slider::new(&mut outline.thickness, 0..=MAX_OUTLINE).text("px"));
            color_button(ui, &mut outline.color);
        });
    });
}

fn color_button(ui: &mut egui::Ui, color: &mut Color) {
    let mut rgba = [color.r, color.g, color.b, color.a];
    if ui.color_edit_button_srgba_unmultiplied(&mut rgba).changed() {
        let [r, g, b, a] = rgba;
        *color = Color { r, g, b, a };
    }
}

fn preview_panel(app: &mut SettingsApp, ui: &mut egui::Ui) {
    ui.heading("Preview");
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, PREVIEW_HEIGHT), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 6.0, app.designer.backdrop.color());

    let ctx = ui.ctx().clone();
    let zoom = app.designer.zoom as f32;
    let mut size = None;
    if let Some(profile) = app.config.profiles.get(app.selected) {
        match app.previews.designer(&ctx, profile) {
            Ok(tex) => {
                preview::paint_centered(ui, rect, tex, zoom);
                size = Some(tex.resolution());
            }
            Err(e) if !e.is_empty() => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Err(_) => {}
        }
    }

    ui.add(
        Slider::new(&mut app.designer.zoom, 1..=8)
            .text("Zoom")
            .suffix("×"),
    );
    ui.horizontal(|ui| {
        ui.label("Background:");
        for b in Backdrop::ALL {
            ui.selectable_value(&mut app.designer.backdrop, b, b.label());
        }
    });
    if let Some([w, h]) = size {
        ui.weak(format!("{w} × {h} px at 100 % scale"));
    }
    if app.config.scale_with_dpi {
        ui.weak("On screen it grows with your display scaling (125 %, 150 %, ...).");
    }
}
