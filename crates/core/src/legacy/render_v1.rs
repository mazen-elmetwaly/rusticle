//! The v0.1.0 renderer, copied unchanged from `render.rs` (types renamed to
//! `ProfileV1` and friends). Test-only: it is the oracle that proves
//! migrated crosshairs draw exactly the same pixels. Do not change.

use tiny_skia::{
    FillRule, FilterQuality, IntSize, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    Transform,
};

use super::model::{OutlineV1, ProfileV1};
use crate::config::Color;
use crate::render::{MAX_BITMAP_SIDE, RenderError, Rendered, RgbaImage, SCALE_RANGE};

/// Renders `profile` at `scale` (1.0 = 100 %). `image` is the decoded custom
/// PNG, if the profile uses one; without it the image layer is skipped.
pub fn render_v1(
    profile: &ProfileV1,
    scale: f32,
    image: Option<&RgbaImage>,
) -> Result<Rendered, RenderError> {
    if !(scale.is_finite() && SCALE_RANGE.contains(&scale)) {
        return Err(RenderError::InvalidScale(scale));
    }
    let image = image.filter(|_| profile.image.enabled);
    let g = Geometry::new(profile, scale, image);

    // Even side, centre on a pixel corner, 2 px margin for anti-aliasing.
    let half = g.extent(profile).ceil() as u32 + 2;
    let size = half * 2;
    if size > MAX_BITMAP_SIDE {
        return Err(RenderError::TooLarge(size));
    }
    let mut pixmap = Pixmap::new(size, size).ok_or(RenderError::Alloc(size))?;

    // A cross with odd line thickness can only be crisp when centred on a
    // pixel centre, so everything shifts by half a pixel in that case.
    let odd_cross = profile.cross.enabled && g.cross_t as u32 % 2 == 1;
    let a = half as f32 + if odd_cross { 0.5 } else { 0.0 };
    let mut canvas = Canvas {
        pixmap: &mut pixmap,
        aa: profile.antialias,
    };

    if let Some(img) = image {
        canvas.image(img, a, g.image_k);
    }
    // All outlines first, so no outline is ever drawn over another shape.
    if profile.square.enabled {
        canvas.square(&g, a, true, profile);
    }
    if profile.circle.enabled {
        canvas.circle(&g, a, true, profile);
    }
    if profile.cross.enabled {
        canvas.cross(&g, a, true, profile);
    }
    if profile.dot.enabled {
        canvas.dot(&g, a, true, profile);
    }
    if profile.square.enabled {
        canvas.square(&g, a, false, profile);
    }
    if profile.circle.enabled {
        canvas.circle(&g, a, false, profile);
    }
    if profile.cross.enabled {
        canvas.cross(&g, a, false, profile);
    }
    if profile.dot.enabled {
        canvas.dot(&g, a, false, profile);
    }

    let mut bgra = pixmap.take();
    for p in bgra.as_chunks_mut::<4>().0 {
        p.swap(0, 2); // RGBA -> BGRA (both premultiplied)
    }
    Ok(Rendered {
        width: size,
        height: size,
        bgra,
    })
}

/// Pixel sizes after scaling, rounded to whole pixels.
struct Geometry {
    cross_t: f32,
    cross_g: f32,
    cross_l: f32,
    cross_o: f32,
    dot_r: f32,
    dot_o: f32,
    circle_r: f32,
    circle_t: f32,
    circle_o: f32,
    square_s: f32,
    square_t: f32,
    square_o: f32,
    image_k: f32,
    image_half: f32,
}

fn px(v: u32, scale: f32) -> f32 {
    (v as f32 * scale).round()
}

fn px_min1(v: u32, scale: f32) -> f32 {
    px(v, scale).max(1.0)
}

fn outline_px(o: &OutlineV1, scale: f32) -> f32 {
    if o.enabled && o.thickness > 0 {
        px_min1(o.thickness, scale)
    } else {
        0.0
    }
}

impl Geometry {
    fn new(p: &ProfileV1, s: f32, image: Option<&RgbaImage>) -> Self {
        let image_k = p.image.scale * s;
        let image_half = image.map_or(0.0, |i| i.width.max(i.height) as f32 * image_k / 2.0);
        Self {
            cross_t: px_min1(p.cross.thickness, s),
            cross_g: px(p.cross.gap, s),
            cross_l: px(p.cross.length, s),
            cross_o: outline_px(&p.cross.outline, s),
            dot_r: px_min1(p.dot.radius, s),
            dot_o: outline_px(&p.dot.outline, s),
            circle_r: px_min1(p.circle.radius, s),
            circle_t: px_min1(p.circle.thickness, s),
            circle_o: outline_px(&p.circle.outline, s),
            square_s: px_min1(p.square.size, s),
            square_t: px_min1(p.square.thickness, s),
            square_o: outline_px(&p.square.outline, s),
            image_k,
            image_half,
        }
    }

    /// Largest distance from the centre that any enabled shape reaches.
    /// Only enabled shapes count; an empty profile has extent 0.
    fn extent(&self, p: &ProfileV1) -> f32 {
        // +1 covers the half-pixel shift and floor() snapping.
        let cross = (self.cross_g + self.cross_l).max(self.cross_t / 2.0) + self.cross_o + 1.0;
        let dot = self.dot_r + self.dot_o + 1.0;
        let circle = self.circle_r + self.circle_t / 2.0 + self.circle_o + 1.0;
        let square = self.square_s / 2.0 + self.square_o + 1.0;
        let image = if self.image_half > 0.0 {
            self.image_half + 1.0
        } else {
            0.0
        };
        [
            (p.cross.enabled, cross),
            (p.dot.enabled, dot),
            (p.circle.enabled, circle),
            (p.square.enabled, square),
            (true, image),
        ]
        .into_iter()
        .filter(|&(enabled, _)| enabled)
        .fold(0.0, |acc, (_, e)| acc.max(e))
    }
}

struct Canvas<'a> {
    pixmap: &'a mut Pixmap,
    aa: bool,
}

fn paint(color: Color, opacity: f32, aa: bool) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: aa,
        ..Paint::default()
    };
    let alpha = (f32::from(color.a) * opacity).round().clamp(0.0, 255.0) as u8;
    paint.set_color_rgba8(color.r, color.g, color.b, alpha);
    paint
}

impl Canvas<'_> {
    fn rect(&mut self, l: f32, t: f32, r: f32, b: f32, paint: &Paint) {
        if let Some(rect) = Rect::from_ltrb(l, t, r, b) {
            self.pixmap
                .fill_rect(rect, paint, Transform::identity(), None);
        }
    }

    /// Cross arms are axis-aligned rects with whole-pixel edges, mirrored
    /// around the centre `a` (2a is always a whole number).
    fn cross(&mut self, g: &Geometry, a: f32, outline: bool, p: &ProfileV1) {
        let c = &p.cross;
        if g.cross_l <= 0.0 {
            return;
        }
        let (grow, paint) = if outline {
            if g.cross_o <= 0.0 {
                return;
            }
            (g.cross_o, paint(c.outline.color, c.opacity, self.aa))
        } else {
            (0.0, paint(c.color, c.opacity, self.aa))
        };
        let lo = a - g.cross_t / 2.0 - grow;
        let hi = a + g.cross_t / 2.0 + grow;
        let start = (a + g.cross_g).floor();
        let (near, far) = (start - grow, start + g.cross_l + grow);
        let (m_near, m_far) = (2.0 * a - start - g.cross_l - grow, 2.0 * a - start + grow);
        if c.arms.right {
            self.rect(near, lo, far, hi, &paint);
        }
        if c.arms.left {
            self.rect(m_near, lo, m_far, hi, &paint);
        }
        if c.arms.bottom {
            self.rect(lo, near, hi, far, &paint);
        }
        if c.arms.top {
            self.rect(lo, m_near, hi, m_far, &paint);
        }
    }

    fn dot(&mut self, g: &Geometry, a: f32, outline: bool, p: &ProfileV1) {
        let d = &p.dot;
        let (r, paint) = if outline {
            if g.dot_o <= 0.0 {
                return;
            }
            (
                g.dot_r + g.dot_o,
                paint(d.outline.color, d.opacity, self.aa),
            )
        } else {
            (g.dot_r, paint(d.color, d.opacity, self.aa))
        };
        if let Some(path) = PathBuilder::from_circle(a, a, r) {
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    fn circle(&mut self, g: &Geometry, a: f32, outline: bool, p: &ProfileV1) {
        let c = &p.circle;
        let (width, paint) = if outline {
            if g.circle_o <= 0.0 {
                return;
            }
            (
                g.circle_t + 2.0 * g.circle_o,
                paint(c.outline.color, c.opacity, self.aa),
            )
        } else {
            (g.circle_t, paint(c.color, c.opacity, self.aa))
        };
        if let Some(path) = PathBuilder::from_circle(a, a, g.circle_r) {
            let stroke = Stroke {
                width,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    /// Square outline of side `size`, `thickness` drawn inwards.
    fn square(&mut self, g: &Geometry, a: f32, outline: bool, p: &ProfileV1) {
        let s = &p.square;
        let left = (a - g.square_s / 2.0).floor();
        let right = 2.0 * a - left;
        let (grow, paint) = if outline {
            if g.square_o <= 0.0 {
                return;
            }
            (g.square_o, paint(s.outline.color, s.opacity, self.aa))
        } else {
            (0.0, paint(s.color, s.opacity, self.aa))
        };
        let (ol, or) = (left - grow, right + grow);
        let (il, ir) = (left + g.square_t + grow, right - g.square_t - grow);
        let mut pb = PathBuilder::new();
        if let Some(outer) = Rect::from_ltrb(ol, ol, or, or) {
            pb.push_rect(outer);
        }
        if il < ir
            && let Some(inner) = Rect::from_ltrb(il, il, ir, ir)
        {
            pb.push_rect(inner);
        }
        if let Some(path) = pb.finish() {
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::EvenOdd,
                Transform::identity(),
                None,
            );
        }
    }

    fn image(&mut self, img: &RgbaImage, a: f32, k: f32) {
        let mut data = img.rgba.clone();
        for p in data.as_chunks_mut::<4>().0 {
            let alpha = u16::from(p[3]);
            for ch in &mut p[..3] {
                *ch = ((u16::from(*ch) * alpha + 127) / 255) as u8;
            }
        }
        let Some(size) = IntSize::from_wh(img.width, img.height) else {
            return;
        };
        let Some(src) = Pixmap::from_vec(data, size) else {
            return;
        };
        let w = img.width as f32 * k;
        let h = img.height as f32 * k;
        let transform =
            Transform::from_translate((a - w / 2.0).round(), (a - h / 2.0).round()).pre_scale(k, k);
        let paint = PixmapPaint {
            quality: if self.aa {
                FilterQuality::Bilinear
            } else {
                FilterQuality::Nearest
            },
            ..PixmapPaint::default()
        };
        self.pixmap
            .draw_pixmap(0, 0, src.as_ref(), &paint, transform, None);
    }
}
