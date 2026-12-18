//! The colour picker row: "Original" (the crosshair's own colours), the 8
//! palette colours, and "Custom" (egui's colour picker).

use eframe::egui::{self, Color32, Sense, Ui, vec2};
use rusticle_core::config::Color;
use rusticle_core::look::PALETTE;

use super::super::theme::color;

const SWATCH: f32 = 26.0;

fn to_egui(c: Color) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

/// Returns `Some(new)` when the user picks another colour; `None` inside
/// means "Original".
pub fn color_row(ui: &mut Ui, current: Option<Color>) -> Option<Option<Color>> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        if swatch(ui, None, current.is_none(), "Original colours").clicked() {
            picked = Some(None);
        }
        for (name, c) in PALETTE {
            if swatch(ui, Some(c), current == Some(c), name).clicked() {
                picked = Some(Some(c));
            }
        }
        let custom = current.filter(|c| !PALETTE.iter().any(|(_, p)| p == c));
        let mut value = custom.map_or(Color32::WHITE, to_egui);
        let response = egui::color_picker::color_edit_button_srgba(
            ui,
            &mut value,
            egui::color_picker::Alpha::Opaque,
        )
        .on_hover_text("Custom colour");
        if custom.is_some() {
            ui.painter().rect_stroke(
                response.rect.expand(2.0),
                6.0,
                egui::Stroke::new(2.0, color::ACCENT),
                egui::StrokeKind::Outside,
            );
        }
        if response.changed() {
            picked = Some(Some(Color::rgb(value.r(), value.g(), value.b())));
        }
    });
    picked
}

fn swatch(ui: &mut Ui, c: Option<Color>, selected: bool, name: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(SWATCH, SWATCH), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, name)
    });
    let painter = ui.painter();
    let centre = rect.center();
    let r = SWATCH / 2.0 - 2.0;
    match c {
        Some(c) => {
            painter.circle_filled(centre, r, to_egui(c));
        }
        None => {
            // "Original": a split circle, so it reads as "the preset's colours".
            painter.circle_filled(centre, r, color::TILE);
            painter.circle_stroke(centre, r - 1.0, egui::Stroke::new(1.5, color::MUTED));
            painter.line_segment(
                [
                    centre + vec2(-r * 0.6, r * 0.6),
                    centre + vec2(r * 0.6, -r * 0.6),
                ],
                egui::Stroke::new(1.5, color::MUTED),
            );
        }
    }
    if selected {
        painter.circle_stroke(centre, r + 2.5, egui::Stroke::new(2.0, color::ACCENT));
    } else if response.hovered() {
        painter.circle_stroke(centre, r + 2.0, egui::Stroke::new(1.0, color::MUTED));
    }
    response.on_hover_text(name)
}
