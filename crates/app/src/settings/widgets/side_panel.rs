//! The right-hand panel that slides in when a tile is clicked.

use eframe::egui::{self, Margin, Rect, Ui, UiBuilder};

use super::super::motion::{self, Motion};
use super::super::theme::color;

/// Full width of the panel when open.
pub const WIDTH: f32 = 340.0;

/// Shows the panel sliding in from the right edge of `ui` while `open`, and
/// out again when it turns false (220 ms). Returns whether any of it is shown.
pub fn show(ui: &mut Ui, motion: Motion, open: bool, add: impl FnOnce(&mut Ui)) -> bool {
    let id = egui::Id::unique("volt_side_panel");
    let t = motion::ease_out(motion.t(ui.ctx(), id, open, 0.22));
    if t <= 0.0 {
        return false;
    }
    let frame = egui::Frame::NONE
        .fill(color::PANEL)
        .inner_margin(Margin::ZERO);
    egui::Panel::right(id)
        .resizable(false)
        .show_separator_line(false)
        .exact_size(WIDTH * t)
        .frame(frame)
        .show(ui, |ui| {
            let visible = ui.max_rect();
            // Lay the content out at full width from the panel's moving left
            // edge, so it slides in instead of squeezing.
            let full = Rect::from_min_size(visible.min, egui::vec2(WIDTH, visible.height()));
            ui.painter().line_segment(
                [visible.left_top(), visible.left_bottom()],
                egui::Stroke::new(1.0, color::LINE),
            );
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(full.shrink2(egui::vec2(20.0, 20.0)))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(visible);
            add(&mut child);
        });
    true
}
