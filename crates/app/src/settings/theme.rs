//! The settings window's look: a dusk "game lobby" palette, Bahnschrift for
//! headings, and one rule per colour. Sun means "picked", Go means "on".

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Mesh, Painter, Rect, Shadow, Stroke, Theme,
    ThemePreference,
};

pub const NIGHT: Color32 = Color32::from_rgb(0x22, 0x1F, 0x4D);
pub const LOBBY: Color32 = Color32::from_rgb(0x2F, 0x2B, 0x68);
pub const LOBBY_HI: Color32 = Color32::from_rgb(0x3A, 0x35, 0x7C);
pub const LINE: Color32 = Color32::from_rgb(0x4B, 0x46, 0x92);
pub const SUN: Color32 = Color32::from_rgb(0xFF, 0xC8, 0x3A);
pub const GO: Color32 = Color32::from_rgb(0x3B, 0xD4, 0x7E);
pub const INK: Color32 = Color32::from_rgb(0xF3, 0xF1, 0xFF);
pub const MIST: Color32 = Color32::from_rgb(0xB4, 0xB0, 0xDE);
/// Text on a Sun background.
pub const ON_SUN: Color32 = Color32::from_rgb(0x2A, 0x1E, 0x00);

/// Font family for headings and big labels (Bahnschrift, or Segoe UI).
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

pub fn display_font(size: f32) -> FontId {
    FontId::new(size, display())
}

/// Applies the palette to every widget, in dark mode whatever Windows uses.
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(ThemePreference::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = NIGHT;
    v.window_fill = LOBBY;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.faint_bg_color = LOBBY;
    v.extreme_bg_color = Color32::from_rgb(0x19, 0x17, 0x3A);
    v.override_text_color = None;
    v.hyperlink_color = SUN;
    v.warn_fg_color = SUN;
    v.error_fg_color = Color32::from_rgb(0xFF, 0x7A, 0x7A);
    v.selection.bg_fill = SUN;
    v.selection.stroke = Stroke::new(1.0, ON_SUN);

    let w = &mut v.widgets;
    let radius = CornerRadius::same(8);
    w.noninteractive.bg_fill = NIGHT;
    w.noninteractive.weak_bg_fill = NIGHT;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, INK);
    w.noninteractive.corner_radius = radius;
    for (state, fill, border) in [
        (&mut w.inactive, LOBBY, LINE),
        (&mut w.hovered, LOBBY_HI, MIST),
        (&mut w.active, LOBBY_HI, SUN),
        (&mut w.open, LOBBY_HI, LINE),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.5, INK);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    ctx.set_visuals_of(Theme::Dark, v);
    ctx.all_styles_mut(|style| {
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    });
}

/// Fills `rect` with a top-to-bottom gradient.
pub fn vertical_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(2, 1, 3);
    painter.add(mesh);
}

/// The preview's little game scene: sky, a hazy horizon and grass.
pub fn paint_scene(painter: &Painter, rect: Rect) {
    let horizon = rect.top() + rect.height() * 0.58;
    let sky = Rect::from_min_max(rect.min, egui::pos2(rect.right(), horizon));
    let ground = Rect::from_min_max(egui::pos2(rect.left(), horizon), rect.max);
    vertical_gradient(
        painter,
        sky,
        Color32::from_rgb(0x5E, 0xB4, 0xF2),
        Color32::from_rgb(0xC9, 0xEA, 0xFF),
    );
    // Far hills, so the crosshair sits over something like a game does.
    let hill = Rect::from_min_max(
        egui::pos2(rect.left(), horizon - rect.height() * 0.07),
        egui::pos2(rect.right(), horizon),
    );
    vertical_gradient(
        painter,
        hill,
        Color32::from_rgb(0x8F, 0xB9, 0xA6),
        Color32::from_rgb(0x6E, 0xA2, 0x7C),
    );
    vertical_gradient(
        painter,
        ground,
        Color32::from_rgb(0x5C, 0xA6, 0x4A),
        Color32::from_rgb(0x34, 0x6E, 0x2E),
    );
    painter.rect_stroke(rect, 0.0, Stroke::new(2.0, LINE), egui::StrokeKind::Outside);
}
