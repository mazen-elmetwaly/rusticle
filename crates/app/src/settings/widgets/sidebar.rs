//! Sidebar pieces: navigation items and the status card at the bottom.

use eframe::egui::{self, Painter, Rect, Response, Sense, Ui, vec2};

use super::super::motion::Motion;
use super::super::theme::{self, color};
use super::switch::lerp;

/// Draws an icon into a rect in a colour.
pub type Icon = fn(&Painter, Rect, egui::Color32);

/// One page link: icon and label; the current page is highlighted and its
/// icon turns lime.
pub fn nav_item(ui: &mut Ui, motion: Motion, icon: Icon, label: &str, selected: bool) -> Response {
    let size = vec2(ui.available_width(), 40.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let id = response.id;
    let h = motion.t(ui.ctx(), id.with("hover"), response.hovered(), 0.18);
    let s = motion.t(ui.ctx(), id.with("sel"), selected, 0.18);
    let painter = ui.painter();
    let fill = color::HOVER.gamma_multiply(h.max(s));
    painter.rect_filled(rect, 10.0, fill);
    if s > 0.0 {
        painter.rect_stroke(
            rect,
            10.0,
            egui::Stroke::new(1.0, color::LINE.gamma_multiply(s)),
            egui::StrokeKind::Inside,
        );
    }
    let text = lerp(color::MUTED, color::TEXT, h.max(s));
    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        vec2(18.0, 18.0),
    );
    icon(painter, icon_rect, lerp(text, color::ACCENT, s));
    painter.text(
        egui::pos2(rect.left() + 42.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        theme::body(14.5),
        text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The card at the bottom of the sidebar: which games have rules, and whether
/// weapon crosshairs are on. It reads the config only (no process lookups).
pub fn status_card(ui: &mut Ui, games: &str, slots_on: bool) {
    egui::Frame::NONE
        .fill(color::TILE)
        .stroke(egui::Stroke::new(1.0, color::LINE))
        .corner_radius(12.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Top to bottom even when the sidebar stacks it from the bottom.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(
                    egui::RichText::new(games)
                        .font(theme::body(12.5))
                        .color(color::MUTED),
                );
                let (text, c) = if slots_on {
                    ("Weapon crosshairs on", color::ACCENT)
                } else {
                    ("Weapon crosshairs off", color::TEXT)
                };
                ui.label(
                    egui::RichText::new(text)
                        .font(theme::body(13.0))
                        .strong()
                        .color(c),
                );
            });
        });
}
