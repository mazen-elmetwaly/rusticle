//! Per-layer geometry (scaled, whole-pixel sizes) and drawing.
//!
//! The v1 shapes (flat cross, dot, full ring, square) keep the v1 pixel
//! rules exactly, so migrated crosshairs draw the same bitmap.

use std::f32::consts::{SQRT_2, TAU};

use tiny_skia::{
    FillRule, FilterQuality, IntSize, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap,
    PixmapPaint, Rect, Stroke, Transform,
};

use super::RgbaImage;
use crate::config::{Arms, Color, Outline};
use crate::layers::{Layer, Rotation, Shape, Tip};

/// One layer's pixel sizes after scaling.
pub(super) struct Geo<'i> {
    pub kind: Kind<'i>,
    /// Outline width in pixels (0 = no outline).
    pub o: f32,
    /// Turned by 45°.
    pub diagonal: bool,
    /// Box-blur radius of one glow pass (0 = no glow). Three passes are run,
    /// so the glow reaches `3 * glow_pass` pixels past the shape.
    pub glow_pass: u32,
}

pub(super) enum Kind<'i> {
    Cross {
        t: f32,
        g: f32,
        l: f32,
        arms: Arms,
        tip: Tip,
    },
    Dot {
        r: f32,
    },
    Ring {
        r: f32,
        t: f32,
        segments: u8,
        gap: f32,
    },
    Square {
        s: f32,
        t: f32,
    },
    Brackets {
        s: f32,
        l: f32,
        t: f32,
    },
    Chevrons {
        d: f32,
        s: f32,
        t: f32,
    },
    Arrows {
        d: f32,
        l: f32,
        w: f32,
    },
    Image {
        img: &'i RgbaImage,
        k: f32,
        half: f32,
    },
    /// Nothing to draw (an image layer without a decoded image).
    Skip,
}

fn px(v: u32, scale: f32) -> f32 {
    (v as f32 * scale).round()
}

fn px_min1(v: u32, scale: f32) -> f32 {
    px(v, scale).max(1.0)
}

fn outline_px(o: &Outline, scale: f32) -> f32 {
    if o.enabled && o.thickness > 0 {
        px_min1(o.thickness, scale)
    } else {
        0.0
    }
}

impl<'i> Geo<'i> {
    pub fn new(l: &Layer, s: f32, image: Option<&'i RgbaImage>) -> Self {
        let kind = match &l.shape {
            Shape::Cross(c) => Kind::Cross {
                t: px_min1(c.thickness, s),
                g: px(c.gap, s),
                l: px(c.length, s),
                arms: c.arms,
                tip: c.tip,
            },
            Shape::Dot { radius } => Kind::Dot {
                r: px_min1(*radius, s),
            },
            Shape::Ring(r) => Kind::Ring {
                r: px_min1(r.radius, s),
                t: px_min1(r.thickness, s),
                segments: r.segments,
                gap: px(r.segment_gap, s),
            },
            Shape::Square { size, thickness } => Kind::Square {
                s: px_min1(*size, s),
                t: px_min1(*thickness, s),
            },
            Shape::Brackets {
                size,
                length,
                thickness,
            } => Kind::Brackets {
                s: px_min1(*size, s),
                l: px_min1(*length, s),
                t: px_min1(*thickness, s),
            },
            Shape::Chevrons {
                distance,
                size,
                thickness,
            } => Kind::Chevrons {
                d: px(*distance, s),
                s: px_min1(*size, s),
                t: px_min1(*thickness, s),
            },
            Shape::Arrows {
                distance,
                length,
                width,
            } => Kind::Arrows {
                d: px(*distance, s),
                l: px_min1(*length, s),
                w: px_min1(*width, s),
            },
            Shape::Image { scale, .. } => match image {
                Some(img) => {
                    let k = scale * s;
                    Kind::Image {
                        img,
                        k,
                        half: img.width.max(img.height) as f32 * k / 2.0,
                    }
                }
                None => Kind::Skip,
            },
        };
        let is_image = matches!(kind, Kind::Image { .. } | Kind::Skip);
        let glow_r = if l.glow.enabled && !is_image {
            px(l.glow.radius, s) as u32
        } else {
            0
        };
        Self {
            kind,
            o: if is_image {
                0.0
            } else {
                outline_px(&l.outline, s)
            },
            diagonal: l.rotation == Rotation::Diagonal,
            glow_pass: glow_r.div_ceil(3),
        }
    }

    /// Largest distance from the centre the shape and its outline reach
    /// (0 = nothing), without glow.
    pub fn shape_extent(&self) -> f32 {
        // +1 covers the half-pixel shift and floor() snapping.
        let o = self.o;
        let rot = self.diagonal;
        match self.kind {
            Kind::Cross { t, g, l, .. } if rot => (g + l).hypot(t / 2.0) + o + 1.0,
            Kind::Cross { t, g, l, .. } => (g + l).max(t / 2.0) + o + 1.0,
            Kind::Dot { r } => r + o + 1.0,
            Kind::Ring { r, t, .. } => r + t / 2.0 + o + 1.0,
            Kind::Square { s, .. } | Kind::Brackets { s, .. } if rot => {
                (s / 2.0 + o) * SQRT_2 + 1.0
            }
            Kind::Square { s, .. } | Kind::Brackets { s, .. } => s / 2.0 + o + 1.0,
            Kind::Chevrons { d, s, t } => (d + s).hypot(s) + t + o + 1.0,
            Kind::Arrows { d, l, w } => (d + l).hypot(w / 2.0) + o + 1.0,
            Kind::Image { half, .. } if half > 0.0 => half + 1.0,
            Kind::Image { .. } | Kind::Skip => 0.0,
        }
    }

    /// `shape_extent` plus the glow's reach.
    pub fn extent(&self) -> f32 {
        let e = self.shape_extent();
        if e > 0.0 && self.glow_pass > 0 {
            e + (3 * self.glow_pass) as f32
        } else {
            e
        }
    }
}

pub(super) struct Canvas<'a> {
    pub pixmap: &'a mut Pixmap,
    pub aa: bool,
    /// Applied before everything (identity, or a downscale for glow masks).
    pub base: Transform,
}

pub(super) fn paint(color: Color, opacity: f32, aa: bool) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: aa,
        ..Paint::default()
    };
    let alpha = (f32::from(color.a) * opacity).round().clamp(0.0, 255.0) as u8;
    paint.set_color_rgba8(color.r, color.g, color.b, alpha);
    paint
}

impl<'a> Canvas<'a> {
    pub fn new(pixmap: &'a mut Pixmap, aa: bool) -> Self {
        Self {
            pixmap,
            aa,
            base: Transform::identity(),
        }
    }

    /// Draws one layer's outline (`outline = true`) or fill.
    pub fn layer(&mut self, g: &Geo, l: &Layer, a: f32, outline: bool) {
        if outline {
            if g.o > 0.0 {
                let p = paint(l.outline.color, l.opacity, self.aa);
                self.shape(g, a, g.o, &p);
            }
        } else {
            let p = paint(l.color, l.opacity, self.aa);
            self.shape(g, a, 0.0, &p);
        }
    }

    /// Draws the shape grown by `grow` pixels on every side.
    pub fn shape(&mut self, g: &Geo, a: f32, grow: f32, paint: &Paint) {
        let t = if g.diagonal {
            self.base.pre_concat(Transform::from_rotate_at(45.0, a, a))
        } else {
            self.base
        };
        match g.kind {
            Kind::Cross {
                t: th,
                g: gap,
                l,
                arms,
                tip: Tip::Flat,
            } => self.cross(a, th, gap, l, arms, grow, paint, t),
            Kind::Cross {
                t: th,
                g: gap,
                l,
                arms,
                tip,
            } => {
                if let Some(path) = arrow_cross(a, th, gap, l, arms, tip) {
                    self.grown(&path, grow, paint, t);
                }
            }
            Kind::Dot { r } => self.dot(a, r + grow, paint, t),
            Kind::Ring {
                r,
                t: th,
                segments,
                gap,
            } if segments > 0 => {
                self.segments(a, r, th, segments, gap, grow, paint, t);
            }
            Kind::Ring { r, t: th, .. } => self.ring(a, r, th + 2.0 * grow, paint, t),
            Kind::Square { s, t: th } => self.square(a, s, th, grow, paint, t),
            Kind::Brackets { s, l, t: th } => self.brackets(a, s, l, th, grow, paint, t),
            Kind::Chevrons { d, s, t: th } => {
                if let Some(path) = chevrons(a, d, s, th) {
                    self.grown(&path, grow, paint, t);
                }
            }
            Kind::Arrows { d, l, w } => {
                if let Some(path) = arrows(a, d, l, w) {
                    self.grown(&path, grow, paint, t);
                }
            }
            Kind::Image { .. } | Kind::Skip => {}
        }
    }

    /// Fills `path`; with `grow > 0` also strokes its edge `2 * grow` wide
    /// (round joins), which grows the shape by `grow` on every side.
    fn grown(&mut self, path: &Path, grow: f32, paint: &Paint, t: Transform) {
        self.pixmap
            .fill_path(path, paint, FillRule::Winding, t, None);
        if grow > 0.0 {
            let stroke = Stroke {
                width: 2.0 * grow,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pixmap.stroke_path(path, paint, &stroke, t, None);
        }
    }

    fn rect(&mut self, l: f32, t: f32, r: f32, b: f32, paint: &Paint, tr: Transform) {
        if let Some(rect) = Rect::from_ltrb(l, t, r, b) {
            self.pixmap.fill_rect(rect, paint, tr, None);
        }
    }

    /// Cross arms are axis-aligned rects with whole-pixel edges, mirrored
    /// around the centre `a` (2a is always a whole number).
    #[allow(clippy::too_many_arguments)]
    fn cross(
        &mut self,
        a: f32,
        t: f32,
        gap: f32,
        len: f32,
        arms: Arms,
        grow: f32,
        paint: &Paint,
        tr: Transform,
    ) {
        if len <= 0.0 {
            return;
        }
        let lo = a - t / 2.0 - grow;
        let hi = a + t / 2.0 + grow;
        let start = (a + gap).floor();
        let (near, far) = (start - grow, start + len + grow);
        let (m_near, m_far) = (2.0 * a - start - len - grow, 2.0 * a - start + grow);
        if arms.right {
            self.rect(near, lo, far, hi, paint, tr);
        }
        if arms.left {
            self.rect(m_near, lo, m_far, hi, paint, tr);
        }
        if arms.bottom {
            self.rect(lo, near, hi, far, paint, tr);
        }
        if arms.top {
            self.rect(lo, m_near, hi, m_far, paint, tr);
        }
    }

    fn dot(&mut self, a: f32, r: f32, paint: &Paint, tr: Transform) {
        if let Some(path) = PathBuilder::from_circle(a, a, r) {
            self.pixmap
                .fill_path(&path, paint, FillRule::Winding, tr, None);
        }
    }

    fn ring(&mut self, a: f32, r: f32, width: f32, paint: &Paint, tr: Transform) {
        if let Some(path) = PathBuilder::from_circle(a, a, r) {
            let stroke = Stroke {
                width,
                ..Stroke::default()
            };
            self.pixmap.stroke_path(&path, paint, &stroke, tr, None);
        }
    }

    /// A ring cut into `n` arcs. The gaps are centred on 0°, 360/n°, ...
    /// (with 4 segments the arcs sit on the diagonals). Each gap is `gap`
    /// pixels along the ring. Grown, the arcs get square caps so the
    /// outline also closes over their ends.
    #[allow(clippy::too_many_arguments)]
    fn segments(
        &mut self,
        a: f32,
        r: f32,
        t: f32,
        n: u8,
        gap: f32,
        grow: f32,
        paint: &Paint,
        tr: Transform,
    ) {
        let step = TAU / f32::from(n);
        let span = step - gap / r;
        if span <= 0.0 {
            return;
        }
        // A square cap reaches half the stroke width past the arc's end, so
        // the grown arc is shortened by t/2 at each end: its outline then
        // reaches exactly `grow` past the fill.
        let (cap, trim) = if grow > 0.0 {
            (LineCap::Square, t / 2.0 / r)
        } else {
            (LineCap::Butt, 0.0)
        };
        let Some(path) = arcs(a, r, n, step, span, trim) else {
            return;
        };
        let stroke = Stroke {
            width: t + 2.0 * grow,
            line_cap: cap,
            ..Stroke::default()
        };
        self.pixmap.stroke_path(&path, paint, &stroke, tr, None);
    }

    /// Square outline of side `size`, `thickness` drawn inwards.
    fn square(&mut self, a: f32, size: f32, t: f32, grow: f32, paint: &Paint, tr: Transform) {
        let left = (a - size / 2.0).floor();
        let right = 2.0 * a - left;
        let (ol, or) = (left - grow, right + grow);
        let (il, ir) = (left + t + grow, right - t - grow);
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
            self.pixmap
                .fill_path(&path, paint, FillRule::EvenOdd, tr, None);
        }
    }

    /// The four corners of a square of side `size`: each an L of two
    /// `len`-long pieces, `t` thick, drawn inwards. One path, so the pieces
    /// overlap without darkening at partial opacity.
    #[allow(clippy::too_many_arguments)]
    fn brackets(
        &mut self,
        a: f32,
        size: f32,
        len: f32,
        t: f32,
        grow: f32,
        paint: &Paint,
        tr: Transform,
    ) {
        let lo = (a - size / 2.0).floor();
        let hi = 2.0 * a - lo;
        let len = len.min(size / 2.0);
        let t = t.min(size / 2.0);
        let mut pb = PathBuilder::new();
        for (x0, sx) in [(lo, 1.0), (hi, -1.0)] {
            for (y0, sy) in [(lo, 1.0), (hi, -1.0)] {
                // Horizontal piece, then vertical piece, from the corner in.
                for (w, h) in [(len, t), (t, len)] {
                    let (xa, xb) = (x0, x0 + sx * w);
                    let (ya, yb) = (y0, y0 + sy * h);
                    if let Some(r) = Rect::from_ltrb(
                        xa.min(xb) - grow,
                        ya.min(yb) - grow,
                        xa.max(xb) + grow,
                        ya.max(yb) + grow,
                    ) {
                        pb.push_rect(r);
                    }
                }
            }
        }
        if let Some(path) = pb.finish() {
            self.pixmap
                .fill_path(&path, paint, FillRule::Winding, tr, None);
        }
    }

    pub fn image(&mut self, img: &RgbaImage, a: f32, k: f32) {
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
        let transform = self.base.pre_concat(
            Transform::from_translate((a - w / 2.0).round(), (a - h / 2.0).round()).pre_scale(k, k),
        );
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

/// `n` arcs of `span` radians on a circle of radius `r`, one centred
/// between each pair of gaps, each shortened by `trim` radians at both ends
/// (an arc trimmed to nothing becomes a dot-sized stub).
fn arcs(a: f32, r: f32, n: u8, step: f32, span: f32, trim: f32) -> Option<Path> {
    let span = (span - 2.0 * trim).max(0.001);
    // About one point per 2 px of arc, at least 4 per arc.
    let points = ((span * r / 2.0).ceil() as usize).clamp(4, 512);
    let mut pb = PathBuilder::new();
    for k in 0..n {
        let from = (f32::from(k) + 0.5) * step - span / 2.0;
        for i in 0..=points {
            let ang = from + span * i as f32 / points as f32;
            let (x, y) = (a + r * ang.cos(), a + r * ang.sin());
            if i == 0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
    }
    pb.finish()
}

/// The four directions as (x, y) unit vectors: right, left, down, up.
const DIRS: [(f32, f32); 4] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];

/// Maps a point in arm-local coordinates (`u` along the arm from the
/// centre, `v` across it) to the bitmap.
fn local(a: f32, (dx, dy): (f32, f32), u: f32, v: f32) -> (f32, f32) {
    (a + dx * u - dy * v, a + dy * u + dx * v)
}

/// Cross arms with a pointed inner (`ArrowIn`) or outer (`ArrowOut`) end.
fn arrow_cross(a: f32, t: f32, gap: f32, len: f32, arms: Arms, tip: Tip) -> Option<Path> {
    if len <= 0.0 {
        return None;
    }
    let (s, e, h) = (gap, gap + len, t.max(2.0).min(len));
    let w = t / 2.0;
    let pts: [(f32, f32); 5] = match tip {
        Tip::ArrowIn => [(s, 0.0), (s + h, -w), (e, -w), (e, w), (s + h, w)],
        Tip::ArrowOut | Tip::Flat => [(s, -w), (e - h, -w), (e, 0.0), (e - h, w), (s, w)],
    };
    let on = [arms.right, arms.left, arms.bottom, arms.top];
    let mut pb = PathBuilder::new();
    for (dir, _) in DIRS.iter().zip(on).filter(|(_, on)| *on) {
        polygon(&mut pb, pts.iter().map(|&(u, v)| local(a, *dir, u, v)));
    }
    pb.finish()
}

/// Four filled triangles pointing at the centre, tips `d` from it.
fn arrows(a: f32, d: f32, l: f32, w: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for dir in DIRS {
        let pts = [(d, 0.0), (d + l, -w / 2.0), (d + l, w / 2.0)];
        polygon(&mut pb, pts.iter().map(|&(u, v)| local(a, dir, u, v)));
    }
    pb.finish()
}

/// Four open chevrons pointing at the centre: apex `d` from it, arms going
/// out at 45° for `s` pixels, lines `t` thick. Returned as a filled path.
fn chevrons(a: f32, d: f32, s: f32, t: f32) -> Option<Path> {
    // The apex sits where the stroke's inner miter tip is, so the visible
    // point of the chevron is `d` from the centre.
    let apex = d + t / 2.0 * SQRT_2;
    let mut pb = PathBuilder::new();
    for dir in DIRS {
        let (x0, y0) = local(a, dir, apex + s, -s);
        let (x1, y1) = local(a, dir, apex, 0.0);
        let (x2, y2) = local(a, dir, apex + s, s);
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        pb.line_to(x2, y2);
    }
    let lines = pb.finish()?;
    let stroke = Stroke {
        width: t,
        line_join: LineJoin::Miter,
        miter_limit: 4.0,
        line_cap: LineCap::Butt,
        ..Stroke::default()
    };
    lines.stroke(&stroke, 1.0)
}

fn polygon(pb: &mut PathBuilder, mut pts: impl Iterator<Item = (f32, f32)>) {
    if let Some((x, y)) = pts.next() {
        pb.move_to(x, y);
        for (x, y) in pts {
            pb.line_to(x, y);
        }
        pb.close();
    }
}
