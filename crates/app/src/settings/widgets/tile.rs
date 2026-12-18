//! A crosshair tile: the crosshair on a soft spot, its name, and a heart.
//! On hover it lifts 3 px, gets a lime border and glow, and the crosshair
//! grows to 1.1×. A picked tile keeps a 2 px lime border.

use eframe::egui::{self, Color32, Rect, Sense, Shadow, TextureHandle, Ui, vec2};

use super::super::motion::{self, Motion};
use super::super::theme::{self, color};
use super::icons;
use super::switch::lerp;

/// Tile height; the width comes from the grid column.
pub const HEIGHT: f32 = 158.0;
/// The square the crosshair is drawn in (before the hover zoom).
const ART: f32 = 84.0;

pub struct TileResponse {
    pub clicked: bool,
    pub heart_toggled: bool,
    pub response: egui::Response,
}

/// Draws one tile across the available width. `saved` flips when the heart
/// is clicked (the caller saves or unsaves).
pub fn tile(
    ui: &mut Ui,
    motion: Motion,
    thumb: Option<&TextureHandle>,
    name: &str,
    selected: bool,
    saved: &mut bool,
) -> TileResponse {
    let size = vec2(ui.available_width(), HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let id = response.id;
    let heart_rect = Rect::from_min_size(rect.right_top() + vec2(-32.0, 8.0), vec2(24.0, 24.0));
    let heart = ui.interact(heart_rect, id.with("heart"), Sense::click());
    let hovered = response.hovered() || heart.hovered();
    let heart_toggled = heart.clicked();
    if heart_toggled {
        *saved = !*saved;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, name)
    });
    if !ui.is_rect_visible(rect) {
        return TileResponse {
            clicked: response.clicked() && !heart_toggled,
            heart_toggled,
            response,
        };
    }

    let h = motion::ease_out(motion.t(ui.ctx(), id.with("hover"), hovered, 0.18));
    let s = motion.t(ui.ctx(), id.with("sel"), selected, 0.18);
    let body = rect.translate(vec2(0.0, -3.0 * h));
    let painter = ui.painter();

    let glow = (h * 0.5).max(s * 0.6);
    if glow > 0.0 {
        let shadow = Shadow {
            offset: [0, 6],
            blur: 24,
            spread: 0,
            color: color::ACCENT.gamma_multiply(0.35 * glow),
        };
        painter.add(shadow.as_shape(body, 14));
    }
    painter.rect_filled(body, 14.0, lerp(color::TILE, color::HOVER, h));
    let border = lerp(color::LINE, color::ACCENT, h.max(s));
    let width = 1.0 + s;
    painter.rect_stroke(
        body,
        14.0,
        egui::Stroke::new(width, border),
        egui::StrokeKind::Inside,
    );

    // The soft spot behind the crosshair.
    let art_area = Rect::from_min_max(
        body.min + vec2(10.0, 12.0),
        egui::pos2(body.max.x - 10.0, body.max.y - 36.0),
    );
    painter.circle_filled(
        art_area.center(),
        art_area.height().min(art_area.width()) * 0.42,
        Color32::from_white_alpha(6),
    );
    if let Some(tex) = thumb {
        // Thumbs are rendered at 2×; shrink big ones to fit the art square.
        let natural = tex.resolution_vec2() / 2.0;
        let fit = (ART / natural.x.max(natural.y)).min(1.0);
        let zoom = 1.0 + 0.1 * h;
        let art = Rect::from_center_size(art_area.center(), natural * fit * zoom);
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(tex.id(), art, uv, Color32::WHITE);
    }

    let name_color = lerp(color::MUTED, color::TEXT, h.max(s));
    painter.text(
        egui::pos2(body.center().x, body.bottom() - 18.0),
        egui::Align2::CENTER_CENTER,
        name,
        theme::body(13.0),
        name_color,
    );

    // The heart shows on hover, and always once saved.
    let heart_rect = heart_rect.translate(vec2(0.0, -3.0 * h));
    if *saved {
        icons::heart_filled(painter, heart_rect.shrink(3.0), color::ACCENT);
    } else if h > 0.0 {
        let c = if heart.hovered() {
            color::TEXT
        } else {
            color::MUTED
        };
        icons::heart(painter, heart_rect.shrink(3.0), c.gamma_multiply(h));
    }

    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    TileResponse {
        clicked: response.clicked() && !heart_toggled,
        heart_toggled,
        response,
    }
}
