//! Category chips: pills in Lilita One; the picked one is lime.

use eframe::egui::{self, Response, Sense, Ui, vec2};

use super::super::motion::Motion;
use super::super::theme::{self, color};
use super::switch::lerp;

pub fn chip(ui: &mut Ui, motion: Motion, label: &str, selected: bool) -> Response {
    let font = theme::heading(15.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, color::TEXT);
    let size = vec2(galley.size().x + 28.0, 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let id = response.id;
    let t = motion.t(ui.ctx(), id.with("sel"), selected, 0.18);
    let h = motion.t(ui.ctx(), id.with("hover"), response.hovered(), 0.18);
    let painter = ui.painter();
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, color::ACCENT.gamma_multiply(t));
    if t < 1.0 {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(
                1.0,
                lerp(color::LINE, color::MUTED, h).gamma_multiply(1.0 - t),
            ),
            egui::StrokeKind::Inside,
        );
    }
    let idle = lerp(color::MUTED, color::TEXT, h);
    let text = lerp(idle, color::ON_ACCENT, t);
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley_with_override_text_color(pos, galley, text);
    response
}
