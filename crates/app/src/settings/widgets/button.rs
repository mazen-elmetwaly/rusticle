//! Buttons: primary (lime) and secondary (outlined). They brighten on hover
//! and shrink a little while pressed.

use eframe::egui::{self, Color32, Response, Sense, Ui, vec2};

use super::super::theme::{self, color};

/// The main action of a screen, such as "Use this crosshair".
pub fn primary(ui: &mut Ui, label: &str) -> Response {
    paint(ui, label, true)
}

/// Every other action, such as "Cancel".
pub fn secondary(ui: &mut Ui, label: &str) -> Response {
    paint(ui, label, false)
}

fn paint(ui: &mut Ui, label: &str, primary: bool) -> Response {
    let font = theme::heading(16.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, color::TEXT);
    let size = vec2(galley.size().x + 36.0, 40.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let enabled = ui.is_enabled();
    let pressed = enabled && response.is_pointer_button_down_on();
    let rect = if pressed {
        rect.shrink2(rect.size() * 0.015)
    } else {
        rect
    };
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    let (fill, stroke, text) = if primary {
        let fill = if hovered {
            Color32::from_rgb(0xD6, 0xFF, 0x6E)
        } else {
            color::ACCENT
        };
        (fill, None, color::ON_ACCENT)
    } else {
        let fill = if hovered {
            color::HOVER
        } else {
            Color32::TRANSPARENT
        };
        let text = if hovered { color::TEXT } else { color::MUTED };
        (fill, Some(color::LINE), text)
    };
    let (fill, text) = if enabled {
        (fill, text)
    } else {
        (fill.gamma_multiply(0.4), text.gamma_multiply(0.5))
    };
    painter.rect_filled(rect, 10.0, fill);
    if let Some(line) = stroke {
        painter.rect_stroke(
            rect,
            10.0,
            egui::Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
    }
    painter.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
