//! Crosshair rasterizer: `Profile` + scale → premultiplied BGRA bitmap.
//!
//! The bitmap is always a square with an even side. The crosshair's centre
//! is the bitmap's centre point `(size/2, size/2)`, so the overlay window is
//! placed at `monitor_centre - size/2 + offset`.

mod glow;
mod shapes;

use tiny_skia::Pixmap;

use crate::config::Profile;
use crate::layers::Shape;
use shapes::{Canvas, Geo, Kind};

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
/// Draw order: image layers, then glows, then every layer's outline in layer
/// order, then every layer's fill in layer order, so no outline is ever
/// drawn over a shape.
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
    // cross layer has an odd thickness (the v1 rule).
    let odd_cross = geos
        .iter()
        .find_map(|g| match g.kind {
            Kind::Cross { t, .. } => Some(t as u32 % 2 == 1),
            _ => None,
        })
        .unwrap_or(false);
    let a = half as f32 + if odd_cross { 0.5 } else { 0.0 };
    let aa = profile.antialias;

    for g in &geos {
        if let Kind::Image { img, k, .. } = g.kind {
            Canvas::new(&mut pixmap, aa).image(img, a, k);
        }
    }

    glow::draw(&mut pixmap, &geos, &profile.layers, a, aa)?;

    let mut canvas = Canvas::new(&mut pixmap, aa);
    for (g, l) in geos.iter().zip(&profile.layers) {
        canvas.layer(g, l, a, true);
    }
    for (g, l) in geos.iter().zip(&profile.layers) {
        canvas.layer(g, l, a, false);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Color, Outline, Profile};
    use crate::layers::{Layer, Shape};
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
            .clone()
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

    // ---- layers, new shapes and glow ----

    use crate::layers::{CrossShape, Glow, RingShape, Rotation, Tip};

    /// A profile with one layer of `shape`: white, no outline, AA off.
    fn one(shape: Shape) -> Profile {
        Profile {
            name: "t".into(),
            antialias: false,
            layers: vec![Layer {
                shape,
                outline: Outline {
                    enabled: false,
                    ..Outline::default()
                },
                ..Layer::default()
            }],
            ..Profile::default()
        }
    }

    /// Alpha at (dx, dy) from the centre pixel corner (+0.5 = pixel centre).
    fn alpha_at(r: &Rendered, dx: f32, dy: f32) -> u8 {
        let c = r.width as f32 / 2.0;
        px(r, (c + dx).floor() as u32, (c + dy).floor() as u32)[3]
    }

    #[test]
    fn empty_profile_renders_blank() {
        let r = draw(&Profile::default(), 1.0);
        assert_eq!((r.width, r.height), (4, 4));
        assert!(r.bgra.iter().all(|&b| b == 0));
    }

    #[test]
    fn ring_segments_leave_gaps() {
        let p = one(Shape::Ring(RingShape {
            radius: 20,
            thickness: 3,
            segments: 4,
            segment_gap: 8,
        }));
        let r = draw(&p, 1.0);
        let d = 20.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(alpha_at(&r, 20.5, 0.5), 0, "gap at 0°");
        assert_eq!(alpha_at(&r, 0.5, -19.5), 0, "gap at 90°");
        assert_eq!(alpha_at(&r, d, d), 255, "segment at 45°");
        assert_eq!(alpha_at(&r, -d, -d), 255, "segment at 225°");

        let mut full = p.clone();
        if let Shape::Ring(ring) = &mut full.layers[0].shape {
            ring.segments = 0;
        }
        assert_eq!(alpha_at(&draw(&full, 1.0), 20.5, 0.5), 255, "full ring");
    }

    #[test]
    fn diagonal_rotation_moves_arms() {
        let mut p = one(Shape::Cross(CrossShape {
            length: 8,
            thickness: 2,
            gap: 4,
            ..CrossShape::default()
        }));
        let plain = draw(&p, 1.0);
        assert_eq!(alpha_at(&plain, 8.5, 0.0), 255);
        p.layers[0].rotation = Rotation::Diagonal;
        let r = draw(&p, 1.0);
        let d = 8.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(alpha_at(&r, 8.5, 0.0), 0, "no arm on the axis");
        assert_eq!(alpha_at(&r, d, d), 255, "arm on the diagonal");
        assert_eq!(alpha_at(&r, -d, d), 255);
    }

    #[test]
    fn arrow_tip_points_inward() {
        let arm = |tip| {
            one(Shape::Cross(CrossShape {
                length: 10,
                thickness: 6,
                gap: 6,
                tip,
                ..CrossShape::default()
            }))
        };
        let flat = draw(&arm(Tip::Flat), 1.0);
        let inward = draw(&arm(Tip::ArrowIn), 1.0);
        let outward = draw(&arm(Tip::ArrowOut), 1.0);
        // Inner end of the right arm: x = 6.
        assert_eq!(alpha_at(&flat, 6.5, -2.5), 255, "flat corner");
        assert_eq!(alpha_at(&inward, 6.5, -2.5), 0, "inner corner cut");
        // The tip is a sharp point at x = 6; 2 px in it covers the centre rows.
        assert_eq!(alpha_at(&inward, 8.5, 0.0), 255, "point on the centre line");
        assert_eq!(
            alpha_at(&inward, 8.5, -2.5),
            0,
            "still narrower than the arm"
        );
        assert_eq!(alpha_at(&inward, 15.5, -2.5), 255, "outer end stays flat");
        // Outer end: x = 16.
        assert_eq!(alpha_at(&outward, 15.5, -2.5), 0, "outer corner cut");
        assert_eq!(alpha_at(&outward, 6.5, -2.5), 255, "inner end stays flat");
    }

    #[test]
    fn brackets_sit_in_corners() {
        let r = draw(
            &one(Shape::Brackets {
                size: 30,
                length: 6,
                thickness: 2,
            }),
            1.0,
        );
        // Corner at (±15, ±15); edges run inward 6 px, 2 px thick.
        for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            assert_eq!(alpha_at(&r, sx * 14.0, sy * 14.0), 255, "corner {sx},{sy}");
            assert_eq!(alpha_at(&r, sx * 10.5, sy * 14.0), 255, "edge {sx},{sy}");
        }
        assert_eq!(alpha_at(&r, 0.5, 14.0), 0, "middle of the side is open");
        assert_eq!(alpha_at(&r, 10.0, 10.0), 0, "inside is open");
    }

    #[test]
    fn chevrons_point_in() {
        let r = draw(
            &one(Shape::Chevrons {
                distance: 10,
                size: 6,
                thickness: 2,
            }),
            1.0,
        );
        // Right chevron: apex at (10, 0), arms to (16, ±6).
        // The apex is a sharp point at x = 10; 1.5 px in it covers the centre.
        assert_eq!(alpha_at(&r, 11.5, 0.0), 255, "apex");
        // Arms are 2 px lines at 45° whose outer edge starts at the apex.
        assert_eq!(alpha_at(&r, 13.0, 2.0), 255, "lower arm");
        assert_eq!(alpha_at(&r, 13.0, -2.0), 255, "upper arm");
        assert_eq!(alpha_at(&r, 15.5, 0.0), 0, "open side faces out");
        assert_eq!(alpha_at(&r, 7.5, 0.0), 0, "nothing inside the distance");
        // The other three exist too.
        assert_eq!(alpha_at(&r, -11.5, 0.0), 255);
        assert_eq!(alpha_at(&r, 0.0, 11.5), 255);
        assert_eq!(alpha_at(&r, 0.0, -11.5), 255);
    }

    #[test]
    fn arrows_are_filled_triangles() {
        let r = draw(
            &one(Shape::Arrows {
                distance: 8,
                length: 10,
                width: 8,
            }),
            1.0,
        );
        // Right arrow: tip (8, 0), base x = 18 from y -4..4.
        assert_eq!(alpha_at(&r, 14.0, 0.5), 255, "filled inside");
        assert_eq!(alpha_at(&r, 17.0, 3.0), 255, "near the base corner");
        assert_eq!(alpha_at(&r, 9.5, 3.0), 0, "outside the slanted side");
        assert_eq!(alpha_at(&r, 6.5, 0.0), 0, "before the tip");
        assert_eq!(alpha_at(&r, 0.5, 14.0), 255, "bottom arrow");
    }

    #[test]
    fn glow_off_adds_nothing() {
        let p = one(Shape::Dot { radius: 3 });
        let mut q = p.clone();
        q.layers[0].glow = Glow {
            enabled: false,
            radius: 20,
            strength: 1.0,
        };
        assert_eq!(draw(&p, 1.0), draw(&q, 1.0));
    }

    #[test]
    fn glow_tints_outside_shape() {
        let mut p = one(Shape::Dot { radius: 3 });
        p.layers[0].color = Color::rgb(0, 0xFF, 0xFF);
        assert_eq!(alpha_at(&draw(&p, 1.0), 5.5, 0.5), 0);
        p.layers[0].glow = Glow {
            enabled: true,
            radius: 6,
            strength: 1.0,
        };
        let r = draw(&p, 1.0);
        let c = r.width as f32 / 2.0;
        let [b, g, red, a] = px(&r, (c + 5.5) as u32, (c + 0.5) as u32);
        assert!(a > 0, "glow reaches 2 px outside the dot");
        assert!(a < 255, "glow is soft");
        assert_eq!(red, 0, "glow has the dot's hue");
        assert!(g > 0 && b > 0);
        assert!(r.width > draw(&one(Shape::Dot { radius: 3 }), 1.0).width);
    }

    #[test]
    fn big_glow_is_soft_round_and_tinted() {
        // Radius 24 at 100 %: blur pass 8 > 7, so the low-res path is used.
        let mut p = one(Shape::Dot { radius: 3 });
        p.layers[0].color = Color::rgb(0xFF, 0x40, 0x00);
        p.layers[0].glow = Glow {
            enabled: true,
            radius: 24,
            strength: 1.0,
        };
        let r = draw(&p, 1.0);
        let near = alpha_at(&r, 8.5, 0.5);
        let far = alpha_at(&r, 18.5, 0.5);
        assert!(near > far && far > 0, "fades out: {near} > {far} > 0");
        for (dx, dy) in [(-8.5, 0.5), (0.5, 8.5), (0.5, -7.5)] {
            assert!(
                alpha_at(&r, dx, dy).abs_diff(near) <= 8,
                "round: {dx},{dy} = {} vs {near}",
                alpha_at(&r, dx, dy)
            );
        }
        let c = r.width as f32 / 2.0;
        let [b, g, red, _] = px(&r, (c + 8.5) as u32, (c + 0.5) as u32);
        assert!(red > g && g >= b, "orange hue: r{red} g{g} b{b}");
        assert_eq!(alpha_at(&r, 0.5, 0.5), 255, "the dot itself is on top");
    }

    #[test]
    #[cfg_attr(debug_assertions, ignore = "timing is only meaningful in release")]
    fn worst_case_glow_is_bounded() {
        let ring = Layer {
            shape: Shape::Ring(RingShape {
                radius: crate::config::MAX_SIZE,
                thickness: crate::config::MAX_THICKNESS,
                segments: 0,
                segment_gap: 0,
            }),
            outline: Outline {
                thickness: crate::config::MAX_OUTLINE,
                ..Outline::default()
            },
            glow: Glow {
                enabled: true,
                radius: crate::layers::MAX_GLOW_RADIUS,
                strength: 1.0,
            },
            ..Layer::default()
        };
        let p = Profile {
            name: "worst".into(),
            layers: vec![ring; crate::layers::MAX_LAYERS],
            ..Profile::default()
        };
        p.validate().unwrap_or_else(|e| panic!("{e}"));
        let mut no_glow = p.clone();
        for l in &mut no_glow.layers {
            l.glow.enabled = false;
        }
        // Fastest of three runs, to keep scheduler noise out.
        let time = |p: &Profile| {
            (0..3)
                .map(|_| {
                    let start = std::time::Instant::now();
                    let r = draw(p, 4.0);
                    assert!(r.width <= MAX_BITMAP_SIDE, "{}", r.width);
                    start.elapsed()
                })
                .min()
                .unwrap_or_default()
        };
        let (with, without) = (time(&p), time(&no_glow));
        let glow = with.saturating_sub(without);
        assert!(
            glow.as_millis() < 30,
            "glow took {glow:?} (render {with:?}, without glow {without:?})"
        );
    }
}
