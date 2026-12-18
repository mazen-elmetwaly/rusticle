//! Crosshair rasterizer: `Profile` + scale → premultiplied BGRA bitmap.
//!
//! The bitmap is always a square with an even side. The crosshair's centre
//! is the bitmap's centre point `(size/2, size/2)`, so the overlay window is
//! placed at `monitor_centre - size/2 + offset`.

use tiny_skia::{
    FillRule, FilterQuality, IntSize, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    Transform,
};

use crate::config::{Arms, Color, Outline, Profile};
use crate::layers::{Layer, Shape};

/// Allowed render scale (DPI scale factor).
pub const SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.5..=4.0;
/// Largest bitmap side we will allocate.
pub const MAX_BITMAP_SIDE: u32 = 2048;

/// A rendered crosshair: premultiplied BGRA, top-down rows, 4 bytes per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl Rendered {
    /// Premultiplied RGBA (what GPU textures, e.g. egui's, expect).
    pub fn to_premultiplied_rgba(&self) -> Vec<u8> {
        let mut rgba = self.bgra.clone();
        for p in rgba.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        rgba
    }

    /// Straight (un-premultiplied) RGBA, for window and tray icons.
    pub fn to_straight_rgba(&self) -> Vec<u8> {
        let mut rgba = self.to_premultiplied_rgba();
        for p in rgba.as_chunks_mut::<4>().0 {
            let a = u16::from(p[3]);
            for c in &mut p[..3] {
                *c = (u16::from(*c) * 255 + a / 2)
                    .checked_div(a)
                    .map_or(0, |v| v.min(255) as u8);
            }
        }
        rgba
    }
}

/// A decoded image with straight (not premultiplied) RGBA pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum RenderError {
    #[error("render scale {0} is outside {min}..={max}", min = SCALE_RANGE.start(), max = SCALE_RANGE.end())]
    InvalidScale(f32),
    #[error("crosshair would be {0} px wide, larger than {MAX_BITMAP_SIDE} px")]
    TooLarge(u32),
    #[error("could not allocate a {0}x{0} bitmap")]
    Alloc(u32),
    #[error("invalid PNG: {0}")]
    Png(String),
}

/// Largest custom image side we accept.
pub const MAX_IMAGE_SIDE: u32 = 4096;

/// Decodes PNG bytes into straight RGBA8.
pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage, RenderError> {
    let png_err = |e: png::DecodingError| RenderError::Png(e.to_string());
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(png_err)?;
    let len = reader
        .output_buffer_size()
        .ok_or_else(|| RenderError::Png("image is too large".into()))?;
    let mut buf = vec![0u8; len];
    let info = reader.next_frame(&mut buf).map_err(png_err)?;
    let (width, height) = (info.width, info.height);
    if width == 0 || height == 0 || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
        return Err(RenderError::Png(format!(
            "{width}x{height} is outside 1..={MAX_IMAGE_SIDE} px"
        )));
    }

    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => {
            return Err(RenderError::Png("palette was not expanded".into()));
        }
    };
    let row_len = width as usize * channels;
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for row in buf.chunks(info.line_size).take(height as usize) {
        for p in row[..row_len.min(row.len())].chunks_exact(channels) {
            rgba.extend_from_slice(&match *p {
                [r, g, b, a] => [r, g, b, a],
                [r, g, b] => [r, g, b, 255],
                [l, a] => [l, l, l, a],
                [l] => [l, l, l, 255],
                _ => [0, 0, 0, 0],
            });
        }
    }
    if rgba.len() != width as usize * height as usize * 4 {
        return Err(RenderError::Png("truncated image data".into()));
    }
    Ok(RgbaImage {
        width,
        height,
        rgba,
    })
}

/// Renders `profile` at `scale` (1.0 = 100 %). `image` is the decoded PNG of
/// the profile's first image layer; without it image layers are skipped.
///
/// Draw order: image layers, then every layer's outline in layer order, then
/// every layer's fill in layer order, so no outline is drawn over a shape.
pub fn render(
    profile: &Profile,
    scale: f32,
    image: Option<&RgbaImage>,
) -> Result<Rendered, RenderError> {
    if !(scale.is_finite() && SCALE_RANGE.contains(&scale)) {
        return Err(RenderError::InvalidScale(scale));
    }
    let first_image = profile
        .layers
        .iter()
        .position(|l| matches!(l.shape, Shape::Image { .. }));
    let geos: Vec<Geo> = profile
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| Geo::new(l, scale, image.filter(|_| Some(i) == first_image)))
        .collect();

    // Even side, centre on a pixel corner, 2 px margin for anti-aliasing.
    let extent = geos.iter().fold(0.0_f32, |acc, g| acc.max(g.extent()));
    let half = extent.ceil() as u32 + 2;
    let size = half * 2;
    if size > MAX_BITMAP_SIDE {
        return Err(RenderError::TooLarge(size));
    }
    let mut pixmap = Pixmap::new(size, size).ok_or(RenderError::Alloc(size))?;

    // A cross with odd line thickness can only be crisp when centred on a
    // pixel centre, so everything shifts by half a pixel when the first
    // cross layer has an odd thickness.
    let odd_cross = geos
        .iter()
        .find_map(|g| match g.kind {
            Kind::Cross { t, .. } => Some(t as u32 % 2 == 1),
            _ => None,
        })
        .unwrap_or(false);
    let a = half as f32 + if odd_cross { 0.5 } else { 0.0 };
    let mut canvas = Canvas {
        pixmap: &mut pixmap,
        aa: profile.antialias,
    };

    for g in &geos {
        if let Kind::Image { img, k, .. } = g.kind {
            canvas.image(img, a, k);
        }
    }
    for (g, l) in geos.iter().zip(&profile.layers) {
        canvas.shape(g, l, a, true);
    }
    for (g, l) in geos.iter().zip(&profile.layers) {
        canvas.shape(g, l, a, false);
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

/// One layer's pixel sizes after scaling, rounded to whole pixels.
struct Geo<'i> {
    kind: Kind<'i>,
    /// Outline width in pixels (0 = no outline).
    o: f32,
}

enum Kind<'i> {
    Cross {
        t: f32,
        g: f32,
        l: f32,
        arms: Arms,
    },
    Dot {
        r: f32,
    },
    Ring {
        r: f32,
        t: f32,
    },
    Square {
        s: f32,
        t: f32,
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
    fn new(l: &Layer, s: f32, image: Option<&'i RgbaImage>) -> Self {
        let kind = match &l.shape {
            Shape::Cross(c) => Kind::Cross {
                t: px_min1(c.thickness, s),
                g: px(c.gap, s),
                l: px(c.length, s),
                arms: c.arms,
            },
            Shape::Dot { radius } => Kind::Dot {
                r: px_min1(*radius, s),
            },
            Shape::Ring(r) => Kind::Ring {
                r: px_min1(r.radius, s),
                t: px_min1(r.thickness, s),
            },
            Shape::Square { size, thickness } => Kind::Square {
                s: px_min1(*size, s),
                t: px_min1(*thickness, s),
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
            // Drawn from Task 3 on.
            Shape::Brackets { .. } | Shape::Chevrons { .. } | Shape::Arrows { .. } => Kind::Skip,
        };
        Self {
            kind,
            o: outline_px(&l.outline, s),
        }
    }

    /// Largest distance from the centre this layer reaches (0 = nothing).
    fn extent(&self) -> f32 {
        // +1 covers the half-pixel shift and floor() snapping.
        let o = self.o;
        match self.kind {
            Kind::Cross { t, g, l, .. } => (g + l).max(t / 2.0) + o + 1.0,
            Kind::Dot { r } => r + o + 1.0,
            Kind::Ring { r, t } => r + t / 2.0 + o + 1.0,
            Kind::Square { s, .. } => s / 2.0 + o + 1.0,
            Kind::Image { half, .. } if half > 0.0 => half + 1.0,
            Kind::Image { .. } | Kind::Skip => 0.0,
        }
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
    /// Draws one layer's outline (`outline = true`) or fill.
    fn shape(&mut self, g: &Geo, l: &Layer, a: f32, outline: bool) {
        let (grow, paint) = if outline {
            if g.o <= 0.0 {
                return;
            }
            (g.o, paint(l.outline.color, l.opacity, self.aa))
        } else {
            (0.0, paint(l.color, l.opacity, self.aa))
        };
        match g.kind {
            Kind::Cross { t, g, l, arms } => self.cross(a, t, g, l, arms, grow, &paint),
            Kind::Dot { r } => self.dot(a, r + grow, &paint),
            Kind::Ring { r, t } => self.ring(a, r, t + 2.0 * grow, &paint),
            Kind::Square { s, t } => self.square(a, s, t, grow, &paint),
            Kind::Image { .. } | Kind::Skip => {}
        }
    }

    fn rect(&mut self, l: f32, t: f32, r: f32, b: f32, paint: &Paint) {
        if let Some(rect) = Rect::from_ltrb(l, t, r, b) {
            self.pixmap
                .fill_rect(rect, paint, Transform::identity(), None);
        }
    }

    /// Cross arms are axis-aligned rects with whole-pixel edges, mirrored
    /// around the centre `a` (2a is always a whole number).
    #[allow(clippy::too_many_arguments)]
    fn cross(&mut self, a: f32, t: f32, gap: f32, len: f32, arms: Arms, grow: f32, paint: &Paint) {
        if len <= 0.0 {
            return;
        }
        let lo = a - t / 2.0 - grow;
        let hi = a + t / 2.0 + grow;
        let start = (a + gap).floor();
        let (near, far) = (start - grow, start + len + grow);
        let (m_near, m_far) = (2.0 * a - start - len - grow, 2.0 * a - start + grow);
        if arms.right {
            self.rect(near, lo, far, hi, paint);
        }
        if arms.left {
            self.rect(m_near, lo, m_far, hi, paint);
        }
        if arms.bottom {
            self.rect(lo, near, hi, far, paint);
        }
        if arms.top {
            self.rect(lo, m_near, hi, m_far, paint);
        }
    }

    fn dot(&mut self, a: f32, r: f32, paint: &Paint) {
        if let Some(path) = PathBuilder::from_circle(a, a, r) {
            self.pixmap
                .fill_path(&path, paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    fn ring(&mut self, a: f32, r: f32, width: f32, paint: &Paint) {
        if let Some(path) = PathBuilder::from_circle(a, a, r) {
            let stroke = Stroke {
                width,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(&path, paint, &stroke, Transform::identity(), None);
        }
    }

    /// Square outline of side `size`, `thickness` drawn inwards.
    fn square(&mut self, a: f32, size: f32, t: f32, grow: f32, paint: &Paint) {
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
                .fill_path(&path, paint, FillRule::EvenOdd, Transform::identity(), None);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Color, Profile};
    use crate::presets;

    #[test]
    fn straight_rgba_swaps_channels_and_unpremultiplies() {
        let r = Rendered {
            width: 3,
            height: 1,
            // premultiplied BGRA: opaque red, half-transparent green, empty
            bgra: vec![0, 0, 255, 255, 0, 128, 0, 128, 0, 0, 0, 0],
        };
        assert_eq!(
            r.to_straight_rgba(),
            [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 0, 0]
        );
    }

    #[test]
    fn premultiplied_rgba_only_swaps_channels() {
        let r = Rendered {
            width: 1,
            height: 1,
            bgra: vec![1, 2, 3, 4],
        };
        assert_eq!(r.to_premultiplied_rgba(), [3, 2, 1, 4]);
    }

    fn preset(id: &str) -> Profile {
        presets::by_id(id)
            .unwrap_or_else(|| panic!("missing preset {id}"))
            .profile
    }

    fn draw(p: &Profile, scale: f32) -> Rendered {
        render(p, scale, None).unwrap_or_else(|e| panic!("render failed: {e}"))
    }

    /// (b, g, r, a) of a pixel.
    fn px(r: &Rendered, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * r.width + x) * 4) as usize;
        [r.bgra[i], r.bgra[i + 1], r.bgra[i + 2], r.bgra[i + 3]]
    }

    /// Half-open bounding box (x0, y0, x1, y1) of non-transparent pixels.
    fn bbox(r: &Rendered) -> Option<(u32, u32, u32, u32)> {
        let mut b: Option<(u32, u32, u32, u32)> = None;
        for y in 0..r.height {
            for x in 0..r.width {
                if px(r, x, y)[3] > 0 {
                    b = Some(match b {
                        None => (x, y, x + 1, y + 1),
                        Some((x0, y0, x1, y1)) => {
                            (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1))
                        }
                    });
                }
            }
        }
        b
    }

    fn opaque(c: Color) -> [u8; 4] {
        [c.b, c.g, c.r, 255]
    }

    #[test]
    fn bitmap_is_even_square() {
        for p in presets::all() {
            let r = draw(&p.profile, 1.0);
            assert_eq!(r.width, r.height, "{}", p.id);
            assert_eq!(r.width % 2, 0, "{}", p.id);
            assert_eq!(r.bgra.len(), (r.width * r.height * 4) as usize);
        }
    }

    #[test]
    fn bitmap_only_covers_enabled_shapes() {
        // Classic Dot: r 2 + outline 1 + 1 snap = 4, +2 margin = 6 -> 12 px.
        // Disabled shapes (e.g. the default 10 px circle) must not count.
        let r = draw(&preset("dot_classic"), 1.0);
        assert_eq!(r.width, 12);
    }

    #[test]
    fn empty_profile_renders_transparent() {
        let r = draw(&Profile::default(), 1.0);
        assert!(r.bgra.iter().all(|&b| b == 0));
    }

    #[test]
    fn static_cross_bounding_box_is_exact() {
        // len 6 + gap 3 + outline 1 = 10 px from the centre on every side.
        let r = draw(&preset("cross_static"), 1.0);
        let c = r.width / 2;
        assert_eq!(bbox(&r), Some((c - 10, c - 10, c + 10, c + 10)));
    }

    #[test]
    fn centre_pixel_is_dot_colour_or_gap() {
        let dot = draw(&preset("dot_classic"), 1.0);
        let c = dot.width / 2;
        assert_eq!(px(&dot, c, c), opaque(Color::rgb(0, 255, 0)));
        assert_eq!(px(&dot, c - 1, c - 1), opaque(Color::rgb(0, 255, 0)));

        let cross = draw(&preset("cross_static"), 1.0);
        let c = cross.width / 2;
        assert_eq!(px(&cross, c, c), [0, 0, 0, 0], "gap at the centre");
    }

    #[test]
    fn even_thickness_cross_is_symmetric() {
        let r = draw(&preset("cross_static"), 1.0);
        let n = r.width;
        for y in 0..n {
            for x in 0..n {
                assert_eq!(px(&r, x, y), px(&r, n - 1 - x, y), "mirror x at {x},{y}");
                assert_eq!(px(&r, x, y), px(&r, x, n - 1 - y), "mirror y at {x},{y}");
                assert_eq!(px(&r, x, y), px(&r, y, x), "transpose at {x},{y}");
            }
        }
    }

    #[test]
    fn odd_thickness_cross_is_symmetric_about_a_pixel_centre() {
        // A 1 px line can't be centred on a pixel corner, so the whole cross
        // is centred on pixel (c, c) instead: mirror x -> 2c - x.
        let r = draw(&preset("cross_thin"), 1.0);
        let c = r.width / 2;
        for y in 1..r.height {
            for x in 1..r.width {
                assert_eq!(px(&r, x, y), px(&r, 2 * c - x, y), "mirror x at {x},{y}");
                assert_eq!(px(&r, x, y), px(&r, y, x), "transpose at {x},{y}");
            }
        }
        assert_eq!(px(&r, c, c), [0, 0, 0, 0]);
        assert_eq!(
            px(&r, c + 3, c),
            opaque(Color::rgb(0, 255, 255)),
            "arm starts at gap 3"
        );
    }

    #[test]
    fn t_shape_has_no_top_arm() {
        let r = draw(&preset("t_shape"), 1.0);
        let c = r.width / 2;
        let yellow = opaque(Color::rgb(255, 255, 0));
        assert_eq!(px(&r, c, c + 4), yellow, "bottom arm");
        assert_eq!(px(&r, c, c - 5), [0, 0, 0, 0], "no top arm");
    }

    #[test]
    fn outline_surrounds_arms_and_can_be_disabled() {
        let p = preset("cross_static");
        let r = draw(&p, 1.0);
        let c = r.width / 2;
        // Right arm rows are c-1..c+1; the row above is outline.
        assert_eq!(px(&r, c + 5, c), opaque(Color::rgb(0, 255, 0)));
        assert_eq!(px(&r, c + 5, c - 2), opaque(Color::BLACK));
        assert_eq!(
            px(&r, c + 2, c),
            opaque(Color::BLACK),
            "outline before the arm starts"
        );

        let mut no_outline = p;
        no_outline.layers[0].outline.enabled = false;
        let r = draw(&no_outline, 1.0);
        let c = r.width / 2;
        assert_eq!(px(&r, c + 5, c - 2), [0, 0, 0, 0]);
    }

    #[test]
    fn antialias_off_gives_only_hard_pixels() {
        let mut p = preset("locked_on");
        p.antialias = false;
        let r = draw(&p, 1.0);
        assert!(r.bgra.chunks(4).all(|px| px[3] == 0 || px[3] == 255));

        p.antialias = true;
        let r = draw(&p, 1.0);
        assert!(
            r.bgra.chunks(4).any(|px| px[3] > 0 && px[3] < 255),
            "AA circle has soft edges"
        );
    }

    #[test]
    fn opacity_is_premultiplied() {
        // Pink at 90 %. Outline and AA off so the pixel is the dot alone.
        let mut p = preset("dot_micro");
        p.layers[0].outline.enabled = false;
        p.antialias = false;
        let r = draw(&p, 1.0);
        let c = r.width / 2;
        let [b, g, red, a] = px(&r, c, c);
        assert_eq!(a, 230);
        assert_eq!((b, g, red), (230, 0, 230));
    }

    #[test]
    fn scaling_grows_the_crosshair() {
        let p = preset("cross_static");
        for (scale, expected) in [(1.0_f32, 20), (1.25, 25), (1.5, 30), (2.0, 40)] {
            let r = draw(&p, scale);
            let (x0, y0, x1, y1) = bbox(&r).expect("not empty");
            let (w, h) = (x1 - x0, y1 - y0);
            assert!(
                w.abs_diff(expected) <= 2,
                "scale {scale}: width {w}, expected ~{expected}"
            );
            assert_eq!(w, h, "scale {scale}: square bbox");
        }
    }

    #[test]
    fn every_preset_fits_in_64_by_64() {
        for p in presets::all() {
            let r = draw(&p.profile, 1.0);
            let (x0, y0, x1, y1) = bbox(&r).unwrap_or_else(|| panic!("{} is empty", p.id));
            assert!(
                x1 - x0 <= 64 && y1 - y0 <= 64,
                "{} is {}x{}",
                p.id,
                x1 - x0,
                y1 - y0
            );
        }
    }

    #[test]
    fn invalid_scale_is_rejected() {
        let p = preset("dot_classic");
        for s in [0.0, -1.0, f32::NAN, 9.0] {
            assert!(
                matches!(render(&p, s, None), Err(RenderError::InvalidScale(_))),
                "{s}"
            );
        }
    }

    fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("header");
        writer.write_image_data(rgba).expect("data");
        writer.finish().expect("finish");
        out
    }

    #[test]
    fn png_round_trip() {
        let pixels: Vec<u8> = [255, 0, 0, 255, 0, 0, 255, 128].repeat(2);
        let img = decode_png(&encode_png(2, 2, &pixels)).expect("decode");
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(img.rgba, pixels);
    }

    #[test]
    fn garbage_png_is_an_error() {
        assert!(matches!(decode_png(b"not a png"), Err(RenderError::Png(_))));
    }

    #[test]
    fn image_layer_is_centred() {
        let img = RgbaImage {
            width: 4,
            height: 4,
            rgba: [255, 0, 0, 255].repeat(16),
        };
        let mut p = Profile::default();
        p.layers.push(Layer {
            shape: Shape::Image {
                path: "red.png".into(),
                scale: 1.0,
            },
            ..Layer::default()
        });
        p.antialias = false;
        let r = render(&p, 1.0, Some(&img)).expect("render");
        let c = r.width / 2;
        assert_eq!(bbox(&r), Some((c - 2, c - 2, c + 2, c + 2)));
        assert_eq!(px(&r, c, c), [0, 0, 255, 255]);
    }
}
