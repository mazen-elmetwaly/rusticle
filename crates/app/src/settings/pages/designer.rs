//! Designer page: pick a crosshair, edit its layers (every shape, colour,
//! opacity, outline, glow, rotation), a custom PNG, share codes, and the
//! crosshair list (new, duplicate, rename, delete, reorder).

use eframe::egui::{self, RichText, Slider, Ui};
use rusticle_core::config::{
    Color, IMAGE_SCALE_RANGE, MAX_OUTLINE, MAX_SIZE, MAX_THICKNESS, Outline, Profile,
};
use rusticle_core::layers::{
    CrossShape, Glow, Layer, MAX_GLOW_RADIUS, MAX_LAYERS, MAX_RING_SEGMENTS, RingShape, Rotation,
    Shape, Tip,
};
use rusticle_core::sharecode;

use super::super::SettingsApp;
use super::super::theme::{self, color};
use super::super::thumbs::{self, Backdrop};
use super::super::widgets::button;
use super::{card, hint};

/// What the Designer remembers between frames.
pub struct State {
    zoom: u32,
    backdrop: Backdrop,
    /// Rename text box and the profile name it was filled from.
    rename: String,
    rename_source: Option<String>,
    import: String,
    export: Option<sharecode::Encoded>,
    /// Profile waiting for delete confirmation.
    confirm_delete: Option<usize>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            zoom: 4,
            backdrop: Backdrop::Dark,
            rename: String::new(),
            rename_source: None,
            import: String::new(),
            export: None,
            confirm_delete: None,
        }
    }
}

const PREVIEW_WIDTH: f32 = 280.0;

pub fn show(ui: &mut Ui, app: &mut SettingsApp) {
    super::title(ui, "Designer", Some("exact sizes, layers, your own image"));
    header(ui, app);
    ui.add_space(10.0);

    egui::Panel::right("designer_preview")
        .resizable(false)
        .show_separator_line(false)
        .exact_size(PREVIEW_WIDTH + 16.0)
        .frame(egui::Frame::NONE.inner_margin(egui::Margin {
            left: 16,
            ..Default::default()
        }))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("designer_side")
                .show(ui, |ui| {
                    card(ui, "Preview", |ui| preview(ui, app));
                    card(ui, "Share code", |ui| share(ui, app));
                });
        });

    egui::ScrollArea::vertical()
        .id_salt("designer_controls")
        .show(ui, |ui| {
            card(ui, "Crosshair", |ui| crosshair_settings(ui, app));
            layers(ui, app);
            card(ui, "Custom image (PNG)", |ui| image(ui, app));
            card(ui, "Name", |ui| rename(ui, app));
        });
    confirm_delete(app, ui.ctx());
}

/// Which crosshair is edited, and the list actions.
fn header(ui: &mut Ui, app: &mut SettingsApp) {
    let n = app.config.profiles.len();
    ui.horizontal_wrapped(|ui| {
        let current = app
            .config
            .profiles
            .get(app.selected)
            .map_or(String::new(), |p| p.name.clone());
        egui::ComboBox::from_id_salt("designer_profile")
            .selected_text(RichText::new(current).font(theme::body(15.0)))
            .width(260.0)
            .show_ui(ui, |ui| {
                for (i, p) in app.config.profiles.iter().enumerate() {
                    let mut label = p.name.clone();
                    if p.name == app.config.default_profile {
                        label.push_str("  · main");
                    } else if p.saved {
                        label.push_str("  · saved");
                    }
                    ui.selectable_value(&mut app.selected, i, label);
                }
            });
        if ui.button("New").clicked() {
            let blank = Profile {
                layers: vec![Layer::default()],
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
            app.designer.confirm_delete = Some(app.selected);
        }
        if ui
            .add_enabled(app.selected > 0, egui::Button::new("▲"))
            .on_hover_text("Move up in the list")
            .clicked()
        {
            app.config.move_profile(app.selected, app.selected - 1);
            app.selected -= 1;
        }
        if ui
            .add_enabled(app.selected + 1 < n, egui::Button::new("▼"))
            .on_hover_text("Move down in the list")
            .clicked()
        {
            app.config.move_profile(app.selected, app.selected + 1);
            app.selected += 1;
        }
        let is_main = app
            .config
            .profiles
            .get(app.selected)
            .is_some_and(|p| p.name == app.config.default_profile);
        if ui
            .add_enabled(!is_main, egui::Button::new("Make main"))
            .on_hover_text("Use it as your main crosshair (shown when no game rule applies).")
            .clicked()
            && let Some(p) = app.config.profiles.get(app.selected)
        {
            app.config.default_profile = p.name.clone();
        }
    });
}

fn crosshair_settings(ui: &mut Ui, app: &mut SettingsApp) {
    let Some(p) = app.config.profiles.get_mut(app.selected) else {
        return;
    };
    ui.checkbox(&mut p.antialias, "Smooth edges (anti-aliasing)")
        .on_hover_text("Off gives a pixel-sharp crosshair.");
    hint(ui, "Move it off centre on the Position & Size page.");
}

/// One card per layer, then "Add layer".
fn layers(ui: &mut Ui, app: &mut SettingsApp) {
    let Some(p) = app.config.profiles.get_mut(app.selected) else {
        return;
    };
    let mut remove = None;
    let mut swap = None;
    let n = p.layers.len();
    // The image layer (always first) has its own card, so numbering and
    // "Move up" skip it.
    let first = p
        .layers
        .iter()
        .position(|l| !matches!(l.shape, Shape::Image { .. }))
        .unwrap_or(n);
    let mut number = 0;
    for (i, layer) in p.layers.iter_mut().enumerate() {
        if matches!(layer.shape, Shape::Image { .. }) {
            continue;
        }
        number += 1;
        ui.push_id(i, |ui| {
            card(
                ui,
                &format!("Layer {number} · {}", shape_label(&layer.shape)),
                |ui| {
                    layer_controls(ui, layer);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(i > first, egui::Button::new("Move up"))
                            .clicked()
                        {
                            swap = Some((i - 1, i));
                        }
                        if ui
                            .add_enabled(i + 1 < n, egui::Button::new("Move down"))
                            .clicked()
                        {
                            swap = Some((i, i + 1));
                        }
                        if ui.button("Remove layer").clicked() {
                            remove = Some(i);
                        }
                    });
                },
            );
        });
    }
    if let Some(i) = remove {
        p.layers.remove(i);
    }
    if let Some((a, b)) = swap {
        p.layers.swap(a, b);
    }
    if p.layers
        .iter()
        .all(|l| matches!(l.shape, Shape::Image { .. }))
    {
        hint(ui, "No layers: nothing is drawn. Add one below.");
        ui.add_space(6.0);
    }
    card(ui, "Add layer", |ui| {
        ui.add_enabled_ui(n < MAX_LAYERS, |ui| {
            ui.horizontal_wrapped(|ui| {
                for shape in new_shapes() {
                    if ui.button(shape_label(&shape)).clicked() {
                        p.layers.push(Layer {
                            shape,
                            ..Layer::default()
                        });
                    }
                }
            });
        });
        if n >= MAX_LAYERS {
            hint(
                ui,
                &format!("A crosshair can have up to {MAX_LAYERS} layers."),
            );
        }
    });
}

fn image(ui: &mut Ui, app: &mut SettingsApp) {
    let picking = app.picker.is_some();
    let ctx = ui.ctx().clone();
    let Some(p) = app.config.profiles.get_mut(app.selected) else {
        return;
    };
    let image = p
        .image_layer()
        .map(|(path, scale)| (path.to_owned(), scale));
    // A new image adds a layer; replacing one doesn't.
    let room = image.is_some() || p.layers.len() < MAX_LAYERS;
    let mut choose = false;
    ui.horizontal(|ui| {
        let label = if picking {
            "Choosing…"
        } else {
            "Choose PNG…"
        };
        choose = ui
            .add_enabled(!picking && room, egui::Button::new(label))
            .on_disabled_hover_text(format!(
                "A crosshair can have up to {MAX_LAYERS} layers. Remove one to add an image."
            ))
            .clicked();
        match &image {
            Some((path, _)) => {
                ui.monospace(path);
                if ui.small_button("Remove").clicked() {
                    p.layers.retain(|l| !matches!(l.shape, Shape::Image { .. }));
                }
            }
            None => {
                hint(ui, "No image chosen");
            }
        }
    });
    for l in &mut p.layers {
        if let Shape::Image { scale, .. } = &mut l.shape {
            ui.add(
                Slider::new(scale, IMAGE_SCALE_RANGE)
                    .logarithmic(true)
                    .text("Scale"),
            );
            break;
        }
    }
    hint(ui, "The file is copied into %APPDATA%\\Rusticle\\images.");
    if choose {
        app.choose_image(&ctx);
    }
}

fn rename(ui: &mut Ui, app: &mut SettingsApp) {
    let Some(current) = app
        .config
        .profiles
        .get(app.selected)
        .map(|p| p.name.clone())
    else {
        return;
    };
    let st = &mut app.designer;
    if st.rename_source.as_deref() != Some(current.as_str()) {
        st.rename.clone_from(&current);
        st.rename_source = Some(current.clone());
    }
    let mut submit = false;
    ui.horizontal(|ui| {
        let edit = ui.add(egui::TextEdit::singleline(&mut st.rename).desired_width(240.0));
        submit |= edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        submit |= ui
            .add_enabled(st.rename.trim() != current, egui::Button::new("Rename"))
            .clicked();
    });
    hint(
        ui,
        "Renaming also updates the main crosshair, weapon slots, the aim dot and key bindings.",
    );
    if submit {
        let new_name = st.rename.clone();
        match app.config.rename_profile(app.selected, &new_name) {
            Ok(()) => app.designer.rename_source = None,
            Err(e) => app.error(e.to_string()),
        }
    }
}

fn share(ui: &mut Ui, app: &mut SettingsApp) {
    if button::secondary(ui, "Copy share code").clicked()
        && let Some(p) = app.config.profiles.get(app.selected)
    {
        let encoded = sharecode::encode(p);
        ui.ctx().copy_text(encoded.code.clone());
        let msg = format!("Share code for {:?} copied.", p.name);
        app.designer.export = Some(encoded);
        app.info(msg);
    }
    if let Some(export) = &app.designer.export {
        let mut code = export.code.as_str();
        ui.add(
            egui::TextEdit::multiline(&mut code)
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .code_editor(),
        );
        if export.image_omitted {
            ui.colored_label(
                color::ACCENT,
                "This crosshair uses a custom PNG. The code only has the shapes, not the image.",
            );
        }
    }
    ui.add_space(8.0);
    hint(ui, "Import a code (RUS2- or RUS1-):");
    ui.add(
        egui::TextEdit::singleline(&mut app.designer.import)
            .hint_text("RUS2-…")
            .desired_width(f32::INFINITY),
    );
    let can = !app.designer.import.trim().is_empty();
    if ui.add_enabled(can, egui::Button::new("Import")).clicked() {
        match sharecode::decode(&app.designer.import) {
            Ok(profile) => {
                app.selected = app.config.add_profile(profile);
                let name = app.config.profiles[app.selected].name.clone();
                app.designer.import.clear();
                app.info(format!("Imported as {name:?}."));
            }
            Err(e) => app.error(format!("Can't import: {e}.")),
        }
    }
}

fn confirm_delete(app: &mut SettingsApp, ctx: &egui::Context) {
    let Some(index) = app.designer.confirm_delete else {
        return;
    };
    let Some(name) = app.config.profiles.get(index).map(|p| p.name.clone()) else {
        app.designer.confirm_delete = None;
        return;
    };
    let uses = app.config.profile_uses(&name);
    let mut decision = None;
    let modal = egui::Modal::new(egui::Id::unique("confirm_delete")).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.label(RichText::new(format!("Delete {name:?}?")).font(theme::heading(20.0)));
        if uses.is_empty() {
            ui.label("Nothing else uses this crosshair.");
        } else {
            ui.label("It is used by:");
            for u in &uses {
                ui.label(format!("• {u}"));
            }
            ui.label("Those will switch to the main crosshair.");
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if button::primary(ui, "Delete").clicked() {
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
            app.designer.confirm_delete = None;
            match app.config.delete_profile(index) {
                Ok(()) => app.info(format!("Deleted {name:?}.")),
                Err(e) => app.error(e.to_string()),
            }
        }
        Some(false) => app.designer.confirm_delete = None,
        None => {}
    }
}

/// Points the profile's image layer at `name`, adding one (drawn first) if
/// it has none.
pub fn set_image(p: &mut Profile, name: &str) {
    for l in &mut p.layers {
        if let Shape::Image { path, .. } = &mut l.shape {
            name.clone_into(path);
            return;
        }
    }
    p.layers.insert(
        0,
        Layer {
            shape: Shape::Image {
                path: name.to_owned(),
                scale: 1.0,
            },
            ..Layer::default()
        },
    );
}

fn shape_label(shape: &Shape) -> &'static str {
    match shape {
        Shape::Cross(_) => "Cross",
        Shape::Dot { .. } => "Dot",
        Shape::Ring(_) => "Circle",
        Shape::Square { .. } => "Square",
        Shape::Brackets { .. } => "Brackets",
        Shape::Chevrons { .. } => "Chevrons",
        Shape::Arrows { .. } => "Arrows",
        Shape::Image { .. } => "Image",
    }
}

fn new_shapes() -> [Shape; 7] {
    [
        Shape::Cross(CrossShape::default()),
        Shape::Dot { radius: 2 },
        Shape::Ring(RingShape::default()),
        Shape::Square {
            size: 16,
            thickness: 1,
        },
        Shape::Brackets {
            size: 24,
            length: 6,
            thickness: 2,
        },
        Shape::Chevrons {
            distance: 8,
            size: 5,
            thickness: 2,
        },
        Shape::Arrows {
            distance: 6,
            length: 8,
            width: 8,
        },
    ]
}

/// Size controls for the layer's shape, then its look.
fn layer_controls(ui: &mut Ui, l: &mut Layer) {
    ui.spacing_mut().slider_width = 100.0;
    match &mut l.shape {
        Shape::Cross(c) => {
            ui.add(Slider::new(&mut c.length, 0..=MAX_SIZE).text("Arm length"));
            ui.add(Slider::new(&mut c.thickness, 1..=MAX_THICKNESS).text("Thickness"));
            ui.add(Slider::new(&mut c.gap, 0..=MAX_SIZE).text("Gap"));
            ui.horizontal_wrapped(|ui| {
                ui.label("Arms:");
                ui.checkbox(&mut c.arms.top, "Top");
                ui.checkbox(&mut c.arms.bottom, "Bottom");
                ui.checkbox(&mut c.arms.left, "Left");
                ui.checkbox(&mut c.arms.right, "Right");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Arm ends:");
                ui.selectable_value(&mut c.tip, Tip::Flat, "Flat");
                ui.selectable_value(&mut c.tip, Tip::ArrowIn, "Point in");
                ui.selectable_value(&mut c.tip, Tip::ArrowOut, "Point out");
            });
        }
        Shape::Dot { radius } => {
            ui.add(Slider::new(radius, 1..=MAX_SIZE).text("Radius"));
        }
        Shape::Ring(r) => {
            ui.add(Slider::new(&mut r.radius, 1..=MAX_SIZE).text("Radius"));
            ui.add(Slider::new(&mut r.thickness, 1..=MAX_THICKNESS).text("Thickness"));
            ui.add(
                Slider::new(&mut r.segments, 0..=MAX_RING_SEGMENTS)
                    .text("Segments (0 = full ring)"),
            );
            ui.add_enabled(
                r.segments > 0,
                Slider::new(&mut r.segment_gap, 0..=MAX_SIZE).text("Segment gap"),
            );
        }
        Shape::Square { size, thickness } => {
            ui.add(Slider::new(size, 2..=MAX_SIZE * 2).text("Size"));
            ui.add(Slider::new(thickness, 1..=MAX_THICKNESS).text("Thickness"));
        }
        Shape::Brackets {
            size,
            length,
            thickness,
        } => {
            ui.add(Slider::new(size, 2..=MAX_SIZE * 2).text("Size"));
            ui.add(Slider::new(length, 1..=MAX_SIZE).text("Corner length"));
            ui.add(Slider::new(thickness, 1..=MAX_THICKNESS).text("Thickness"));
        }
        Shape::Chevrons {
            distance,
            size,
            thickness,
        } => {
            ui.add(Slider::new(distance, 0..=MAX_SIZE).text("Distance"));
            ui.add(Slider::new(size, 1..=MAX_SIZE).text("Size"));
            ui.add(Slider::new(thickness, 1..=MAX_THICKNESS).text("Thickness"));
        }
        Shape::Arrows {
            distance,
            length,
            width,
        } => {
            ui.add(Slider::new(distance, 0..=MAX_SIZE).text("Distance"));
            ui.add(Slider::new(length, 1..=MAX_SIZE).text("Length"));
            ui.add(Slider::new(width, 1..=MAX_SIZE).text("Width"));
        }
        Shape::Image { .. } => {}
    }
    ui.horizontal(|ui| {
        ui.label("Turn:");
        ui.selectable_value(&mut l.rotation, Rotation::None, "Straight");
        ui.selectable_value(&mut l.rotation, Rotation::Diagonal, "45°");
    });
    style(
        ui,
        &mut l.color,
        &mut l.opacity,
        &mut l.outline,
        &mut l.glow,
    );
}

/// Colour, opacity, outline and glow.
fn style(
    ui: &mut Ui,
    color: &mut Color,
    opacity: &mut f32,
    outline: &mut Outline,
    glow: &mut Glow,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Colour");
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
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut outline.enabled, "Outline");
        ui.add_enabled_ui(outline.enabled, |ui| {
            ui.add(Slider::new(&mut outline.thickness, 0..=MAX_OUTLINE).text("px"));
            color_button(ui, &mut outline.color);
        });
    });
    ui.checkbox(&mut glow.enabled, "Glow");
    ui.add_enabled_ui(glow.enabled, |ui| {
        ui.indent("glow", |ui| {
            ui.add(Slider::new(&mut glow.radius, 0..=MAX_GLOW_RADIUS).text("Glow radius"));
            ui.add(
                Slider::new(&mut glow.strength, 0.0..=1.0)
                    .text("Glow strength")
                    .fixed_decimals(2),
            );
        });
    });
}

fn color_button(ui: &mut Ui, color: &mut Color) {
    let mut rgba = [color.r, color.g, color.b, color.a];
    if ui.color_edit_button_srgba_unmultiplied(&mut rgba).changed() {
        let [r, g, b, a] = rgba;
        *color = Color { r, g, b, a };
    }
}

fn preview(ui: &mut Ui, app: &mut SettingsApp) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, width * 0.85), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 10.0, app.designer.backdrop.color());
    let ctx = ui.ctx().clone();
    let zoom = app.designer.zoom as f32;
    let mut size = None;
    if let Some(profile) = app.config.profiles.get(app.selected) {
        match app.previews.designer(&ctx, profile) {
            Ok(tex) => {
                thumbs::paint_centered(ui, rect, tex, zoom);
                size = Some(tex.resolution());
            }
            Err(e) if !e.is_empty() => {
                ui.colored_label(color::DANGER, e);
            }
            Err(_) => {}
        }
    }
    ui.add(
        Slider::new(&mut app.designer.zoom, 1..=8)
            .text("Zoom")
            .suffix("×"),
    );
    ui.horizontal_wrapped(|ui| {
        for b in Backdrop::ALL {
            ui.selectable_value(&mut app.designer.backdrop, b, b.label());
        }
    });
    if let Some([w, h]) = size {
        hint(ui, &format!("{w} × {h} px at 100 % scale"));
    }
}
