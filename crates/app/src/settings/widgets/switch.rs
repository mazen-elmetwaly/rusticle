//! The ON/OFF switch: a pill whose knob slides with a small overshoot.

use eframe::egui::{self, Color32, Response, Sense, Ui, vec2};

use super::super::motion::{self, Motion};
use super::super::theme::color;

const SIZE: egui::Vec2 = vec2(52.0, 28.0);

/// Flips `on` when clicked; returns the click response.
pub fn switch(ui: &mut Ui, motion: Motion, on: &mut bool, id: egui::Id) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(SIZE, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, ""));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let t = motion.t(ui.ctx(), id, *on, 0.25);
    // Overshoot on the way in either direction.
    let x = if *on {
        motion::overshoot(t)
    } else {
        1.0 - motion::overshoot(1.0 - t)
    };
    let fill = lerp(color::LINE, color::ACCENT, t.clamp(0.0, 1.0));
    let painter = ui.painter();
    painter.rect_filled(rect, rect.height() / 2.0, fill);
    if response.hovered() {
        painter.rect_stroke(
            rect,
            rect.height() / 2.0,
            egui::Stroke::new(1.0, color::MUTED),
            egui::StrokeKind::Inside,
        );
    }
    let r = rect.height() / 2.0 - 3.0;
    let left = rect.left() + 3.0 + r;
    let right = rect.right() - 3.0 - r;
    let centre = egui::pos2(left + (right - left) * x, rect.center().y);
    painter.circle_filled(centre, r, Color32::WHITE);
    response
}

/// Linear blend of two colours (`t` in 0..=1).
pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| {
        let v = f32::from(x) + (f32::from(y) - f32::from(x)) * t;
        v.round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}
