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

/// The small button in the tile's top-right corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// A heart: filled when the crosshair is in Saved.
    Heart { saved: bool },
    /// A trash can, on Saved tiles.
    Delete,
    /// Nothing in the corner.
    None,
}

pub struct TileResponse {
    pub clicked: bool,
    /// The heart or trash can was clicked.
    pub corner_clicked: bool,
}

/// Draws one tile across the available width.
pub fn tile(
    ui: &mut Ui,
    motion: Motion,
    thumb: Option<&TextureHandle>,
    name: &str,
    selected: bool,
    corner: Corner,
) -> TileResponse {
    let size = vec2(ui.available_width(), HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let id = response.id;
    let heart_rect = Rect::from_min_size(rect.right_top() + vec2(-32.0, 8.0), vec2(24.0, 24.0));
    let heart = ui.interact(heart_rect, id.with("corner"), Sense::click());
    let hovered = response.hovered() || heart.hovered();
    let heart_toggled = heart.clicked() && corner != Corner::None;
    let heart = match corner {
        Corner::None => heart,
        Corner::Heart { saved: true } => heart.on_hover_text("Remove from Saved"),
        Corner::Heart { saved: false } => heart.on_hover_text("Add to Saved"),
        Corner::Delete => heart.on_hover_text("Delete this saved crosshair"),
    };
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, name)
    });
    if !ui.is_rect_visible(rect) {
        return TileResponse {
            clicked: response.clicked() && !heart_toggled,
            corner_clicked: heart_toggled,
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
        // Thumbs are rendered at 2×: grow small crosshairs (up to 3×) and
        // shrink big ones so each fills most of the art square.
        let natural = tex.resolution_vec2() / 2.0;
        let fit = (ART * 0.8 / natural.x.max(natural.y)).min(3.0);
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

    // The heart shows on hover, and always once saved; the trash on hover.
    let icon_rect = heart_rect.translate(vec2(0.0, -3.0 * h)).shrink(3.0);
    let idle = if heart.hovered() {
        color::TEXT
    } else {
        color::MUTED
    };
    match corner {
        Corner::Heart { saved: true } => icons::heart_filled(painter, icon_rect, color::ACCENT),
        Corner::Heart { saved: false } if h > 0.0 => {
            icons::heart(painter, icon_rect, idle.gamma_multiply(h));
        }
        Corner::Delete if h > 0.0 => {
            let c = if heart.hovered() { color::DANGER } else { idle };
            icons::trash(painter, icon_rect, c.gamma_multiply(h));
        }
        Corner::Heart { .. } | Corner::Delete | Corner::None => {}
    }

    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    TileResponse {
        clicked: response.clicked() && !heart_toggled,
        corner_clicked: heart_toggled,
    }
}
