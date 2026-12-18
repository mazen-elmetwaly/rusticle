//! The Volt look: near-black panels, one lime accent, Lilita One for
//! headings and Segoe UI for body text.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Mesh, Painter,
    Rect, Shadow, Stroke, Theme, ThemePreference,
};

/// The Volt palette (spec "Visual language"). One rule per colour: ACCENT
/// means "picked" or "on"; everything else is greys.
pub mod color {
    use eframe::egui::Color32;

    pub const BG: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0E);
    pub const PANEL: Color32 = Color32::from_rgb(0x11, 0x11, 0x14);
    pub const TILE: Color32 = Color32::from_rgb(0x17, 0x17, 0x1C);
    pub const HOVER: Color32 = Color32::from_rgb(0x1F, 0x1F, 0x26);
    pub const LINE: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x33);
    pub const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF5);
    pub const MUTED: Color32 = Color32::from_rgb(0x9C, 0x9C, 0xA8);
    pub const ACCENT: Color32 = Color32::from_rgb(0xC8, 0xFF, 0x3D);
    /// Text on an ACCENT background.
    pub const ON_ACCENT: Color32 = Color32::from_rgb(0x1A, 0x24, 0x00);
    /// Refusals and errors.
    pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x6B);
}

/// Lilita One, embedded unmodified (SIL OFL 1.1, see THIRD-PARTY-NOTICES.txt).
const LILITA: &[u8] = include_bytes!("../../assets/fonts/LilitaOne-Regular.ttf");

fn heading_family() -> FontFamily {
    FontFamily::Name("heading".into())
}

/// Lilita One, for headings, buttons and chips.
pub fn heading(size: f32) -> FontId {
    FontId::new(size, heading_family())
}

/// Segoe UI, for body text.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the Volt pages use it from Task 8")
)]
pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Installs the fonts and the Volt visuals, in dark mode whatever Windows uses.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(ThemePreference::Dark);
    ctx.set_visuals_of(Theme::Dark, visuals());
    ctx.all_styles_mut(|style| {
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.interact_size.y = 28.0;
    });
}

/// Lilita One from the exe; Segoe UI, Consolas and Segoe UI Symbol from
/// `%WINDIR%\Fonts` (every Windows 10/11 has them). A missing system font
/// falls back to Lilita One so text never disappears.
fn fonts() -> FontDefinitions {
    let mut defs = FontDefinitions::empty();
    defs.font_data
        .insert("lilita".to_owned(), Arc::new(FontData::from_static(LILITA)));
    let dir = std::env::var_os("WINDIR").map(|w| PathBuf::from(w).join("Fonts"));
    let mut loaded = |key: &str, file: &str| {
        let Some(dir) = &dir else {
            return false;
        };
        match std::fs::read(dir.join(file)) {
            Ok(bytes) => {
                defs.font_data
                    .insert(key.to_owned(), Arc::new(FontData::from_owned(bytes)));
                true
            }
            Err(e) => {
                log::warn!("font {file} not loaded: {e}");
                false
            }
        }
    };
    let ui = loaded("ui", "segoeui.ttf");
    let mono = loaded("mono", "consola.ttf");
    let symbols = loaded("symbols", "seguisym.ttf");
    let chain = |first: Option<&str>| {
        let mut keys: Vec<String> = Vec::new();
        for key in [first, ui.then_some("ui"), symbols.then_some("symbols")]
            .into_iter()
            .flatten()
        {
            if !keys.iter().any(|k| k == key) {
                keys.push(key.to_owned());
            }
        }
        keys.push("lilita".to_owned());
        keys.dedup();
        keys
    };
    defs.families.insert(FontFamily::Proportional, chain(None));
    defs.families
        .insert(FontFamily::Monospace, chain(mono.then_some("mono")));
    defs.families
        .insert(heading_family(), chain(Some("lilita")));
    defs
}

fn visuals() -> egui::Visuals {
    use color::*;
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0, LINE);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.faint_bg_color = PANEL;
    v.extreme_bg_color = Color32::from_rgb(0x08, 0x08, 0x0A);
    v.override_text_color = None;
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = ACCENT;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
    v.slider_trailing_fill = true;

    let w = &mut v.widgets;
    let radius = CornerRadius::same(10);
    w.noninteractive.bg_fill = PANEL;
    w.noninteractive.weak_bg_fill = PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = radius;
    for (state, fill, border) in [
        (&mut w.inactive, TILE, LINE),
        (&mut w.hovered, HOVER, MUTED),
        (&mut w.active, HOVER, ACCENT),
        (&mut w.open, HOVER, LINE),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.5, TEXT);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    v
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
    painter.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0, color::LINE),
        egui::StrokeKind::Outside,
    );
}

// ---- Stage C transition: the old pages still use these names. They go
// away with those pages at the end of Task 9.
pub const NIGHT: Color32 = color::BG;
pub const LOBBY: Color32 = color::TILE;
pub const LOBBY_HI: Color32 = color::HOVER;
pub const LINE: Color32 = color::LINE;
pub const SUN: Color32 = color::ACCENT;
pub const GO: Color32 = color::ACCENT;
pub const INK: Color32 = color::TEXT;
pub const MIST: Color32 = color::MUTED;
pub const ON_SUN: Color32 = color::ON_ACCENT;

pub fn display_font(size: f32) -> FontId {
    heading(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2 contrast ratio between two opaque colours (1.0..=21.0).
    fn contrast(a: Color32, b: Color32) -> f32 {
        fn lum(c: Color32) -> f32 {
            let ch = |v: u8| {
                let s = f32::from(v) / 255.0;
                if s <= 0.039_28 {
                    s / 12.92
                } else {
                    ((s + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
        }
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn muted_text_contrast_at_least_4_5_on_panel() {
        for bg in [color::BG, color::PANEL, color::TILE, color::HOVER] {
            let c = contrast(color::MUTED, bg);
            assert!(c >= 4.5, "muted on {bg:?}: {c:.2}");
        }
        assert!(contrast(color::TEXT, color::TILE) >= 7.0);
        assert!(contrast(color::ON_ACCENT, color::ACCENT) >= 7.0);
        assert!(contrast(color::ACCENT, color::BG) >= 7.0);
    }

    #[test]
    fn contrast_formula_matches_known_values() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn lilita_subset_is_truetype_and_small() {
        assert_eq!(&LILITA[..4], &[0x00, 0x01, 0x00, 0x00], "TrueType outlines");
        assert!(LILITA.len() < 60 * 1024, "{} bytes", LILITA.len());
    }

    #[test]
    fn heading_and_body_use_different_families() {
        assert_ne!(heading(14.0).family, body(14.0).family);
    }
}
