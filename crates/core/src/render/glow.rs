//! Glow: each glowing layer's fill as an alpha mask, softened by three
//! box-blur passes (close to a Gaussian), tinted with the layer's colour and
//! drawn under every outline and fill. Pure Rust, done once per render.
//!
//! Big glows are computed at reduced resolution (a 96 px blur looks the same
//! from a 1/8-size mask) and scaled back up with bilinear filtering; glows
//! with a blur pass of up to `EXACT_PASS` pixels are computed at full size.

use tiny_skia::{Pixmap, Transform};

use super::RenderError;
use super::shapes::{Canvas, Geo, paint};
use crate::config::Color;
use crate::layers::Layer;

/// Brightness boost of the blurred mask (see `blur_into`).
const GAIN: f32 = 2.5;

/// Largest per-pass blur radius computed at full resolution.
const EXACT_PASS: u32 = 7;

/// Draws the glow of every glowing layer onto `dst`.
pub(super) fn draw(
    dst: &mut Pixmap,
    geos: &[Geo],
    layers: &[Layer],
    a: f32,
    aa: bool,
) -> Result<(), RenderError> {
    let glowing = || {
        geos.iter()
            .zip(layers)
            .filter(|(g, _)| g.glow_pass > 0 && g.shape_extent() > 0.0)
    };
    let Some(min_pass) = glowing().map(|(g, _)| g.glow_pass).min() else {
        return Ok(());
    };
    // Downscale factor shared by all glows, a power of two: keeps the
    // smallest one's pass radius at 4..8 low-res pixels.
    let f = if min_pass > EXACT_PASS {
        1 << (min_pass / 4).ilog2()
    } else {
        1
    };
    let size = dst.width();
    let low = size.div_ceil(f);
    let mut mask = Pixmap::new(low, low).ok_or(RenderError::Alloc(low))?;
    // Premultiplied RGBA of all glows together, at low resolution.
    let mut acc = vec![0u8; (low * low * 4) as usize];
    let white = paint(Color::WHITE, 1.0, true);
    for (g, l) in glowing() {
        mask.fill(tiny_skia::Color::TRANSPARENT);
        let mut canvas = Canvas::new(&mut mask, aa || f > 1);
        canvas.base = Transform::from_scale(1.0 / f as f32, 1.0 / f as f32);
        canvas.shape(g, a, 0.0, &white);
        let pass = ((g.glow_pass as f32 / f as f32).round() as usize).max(1);
        let strength = (l.glow.strength * l.opacity).clamp(0.0, 1.0);
        blur_into(&mut acc, &mask, pass, l.color, strength);
    }
    upsample_over(dst, &acc, low as usize, f as usize);
    Ok(())
}

/// Blurs `mask`'s alpha with three passes of radius `pass` and draws it,
/// tinted, over `acc` (same size, premultiplied RGBA).
fn blur_into(acc: &mut [u8], mask: &Pixmap, pass: usize, color: Color, strength: f32) {
    let size = mask.width() as usize;
    let Some((x0, y0, x1, y1)) = bbox(mask.data(), size) else {
        return;
    };
    let reach = 3 * pass;
    let (x0, y0) = (x0.saturating_sub(reach), y0.saturating_sub(reach));
    let (x1, y1) = ((x1 + reach).min(size), (y1 + reach).min(size));
    let (w, h) = (x1 - x0, y1 - y0);

    let mut a = vec![0u8; w * h];
    for y in 0..h {
        let row = &mask.data()[((y0 + y) * size + x0) * 4..((y0 + y) * size + x1) * 4];
        for (out, px) in a[y * w..(y + 1) * w].iter_mut().zip(row.as_chunks::<4>().0) {
            *out = px[3];
        }
    }
    let mut tmp = vec![0u8; w.max(h)];
    for _ in 0..3 {
        blur_rows(&mut a, w, h, pass, &mut tmp);
    }
    let mut t = transpose(&a, w, h);
    for _ in 0..3 {
        blur_rows(&mut t, h, w, pass, &mut tmp);
    }
    let a = transpose(&t, h, w);

    // A blur spreads a thin line's coverage thin; GAIN brings the halo next
    // to the shape back up to a visible neon (clamped, so it stays soft
    // further out).
    let k = GAIN * strength * f32::from(color.a) / 255.0;
    let k = (k * 256.0).round() as u32; // fixed point, 256 = 1.0
    for y in 0..h {
        for x in 0..w {
            let g = ((u32::from(a[y * w + x]) * k) >> 8).min(255);
            if g > 0 {
                let i = ((y0 + y) * size + x0 + x) * 4;
                let src = [
                    div255(u32::from(color.r) * g),
                    div255(u32::from(color.g) * g),
                    div255(u32::from(color.b) * g),
                    g,
                ];
                over(&mut acc[i..i + 4], src);
            }
        }
    }
}

/// Draws `acc` (low-res side `low`, premultiplied RGBA) over `dst`, scaled
/// up `f` times with bilinear filtering. With `f == 1` it is a plain
/// copy-over.
fn upsample_over(dst: &mut Pixmap, acc: &[u8], low: usize, f: usize) {
    let Some((x0, y0, x1, y1)) = bbox(acc, low) else {
        return;
    };
    let size = dst.width() as usize;
    let data = dst.data_mut();
    if f == 1 {
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * size + x) * 4;
                if acc[i + 3] > 0 {
                    let s = [acc[i], acc[i + 1], acc[i + 2], acc[i + 3]].map(u32::from);
                    over(&mut data[i..i + 4], s);
                }
            }
        }
        return;
    }
    // Low-res pixel k covers full-res [k*f, (k+1)*f) and is sampled at its
    // centre. Each cell between samples k and k+1 (per axis) fills an f x f
    // block of full-res pixels; weights run over 0..2f in steps of 2.
    let lowi = low as isize;
    let sample = |kx: isize, ky: isize| -> [i32; 4] {
        let (x, y) = (
            kx.clamp(0, lowi - 1) as usize,
            ky.clamp(0, lowi - 1) as usize,
        );
        let i = (y * low + x) * 4;
        [acc[i], acc[i + 1], acc[i + 2], acc[i + 3]].map(i32::from)
    };
    debug_assert!(f.is_power_of_two() && f <= 64);
    let f2 = 2 * f as i32;
    let odd = (f % 2) as i32;
    // Weights multiply to at most f2² = 2^shift, so a shift divides.
    let shift = 2 * f2.ilog2();
    let half = 1 << (shift - 1);
    let fi = f as isize;
    for ky in (y0 as isize - 1)..(y1 as isize) {
        for kx in (x0 as isize - 1)..(x1 as isize) {
            let (c00, c10) = (sample(kx, ky), sample(kx + 1, ky));
            let (c01, c11) = (sample(kx, ky + 1), sample(kx + 1, ky + 1));
            if c00[3] | c10[3] | c01[3] | c11[3] == 0 {
                continue;
            }
            let (sx, sy) = (kx * fi + fi / 2, ky * fi + fi / 2);
            let (xs, xe) = (sx.max(0), (sx + fi).min(size as isize));
            if xs >= xe {
                continue;
            }
            for y in sy.max(0)..(sy + fi).min(size as isize) {
                let wy = 2 * (y - sy) as i32 + 1 - odd;
                let wx0 = 2 * (xs - sx) as i32 + 1 - odd;
                let mut val = [0i32; 4];
                let mut step = [0i32; 4];
                for c in 0..4 {
                    let left = c00[c] * (f2 - wy) + c01[c] * wy;
                    let right = c10[c] * (f2 - wy) + c11[c] * wy;
                    val[c] = left * (f2 - wx0) + right * wx0 + half;
                    step[c] = 2 * (right - left);
                }
                let row = y as usize * size;
                let px = &mut data[(row + xs as usize) * 4..(row + xe as usize) * 4];
                for d in px.as_chunks_mut::<4>().0 {
                    let a = (val[3] >> shift) as u32;
                    if a > 0 {
                        let inv = 255 - a.min(255);
                        for c in 0..4 {
                            let s = (val[c] >> shift) as u32;
                            d[c] = (s + div255(u32::from(d[c]) * inv)).min(255) as u8;
                        }
                    }
                    for c in 0..4 {
                        val[c] += step[c];
                    }
                }
            }
        }
    }
}

/// Premultiplied source-over of `src` onto one RGBA pixel.
fn over(dst: &mut [u8], src: [u32; 4]) {
    let inv = 255 - src[3].min(255);
    for (d, s) in dst.iter_mut().zip(src) {
        *d = (s + div255(u32::from(*d) * inv)).min(255) as u8;
    }
}

fn div255(v: u32) -> u32 {
    (v + 128 + ((v + 128) >> 8)) >> 8
}

/// Half-open bounding box of pixels with alpha > 0 in a square RGBA buffer.
fn bbox(rgba: &[u8], size: usize) -> Option<(usize, usize, usize, usize)> {
    let mut b: Option<(usize, usize, usize, usize)> = None;
    for (y, row) in rgba.chunks_exact(size * 4).enumerate() {
        let px = row.as_chunks::<4>().0;
        let Some(first) = px.iter().position(|p| p[3] > 0) else {
            continue;
        };
        let last = px.iter().rposition(|p| p[3] > 0).unwrap_or(first);
        b = Some(match b {
            None => (first, y, last + 1, y + 1),
            Some((x0, y0, x1, _)) => (x0.min(first), y0, x1.max(last + 1), y + 1),
        });
    }
    b
}

/// One box-blur pass of radius `r` along every row (outside counts as 0).
fn blur_rows(buf: &mut [u8], w: usize, h: usize, r: usize, tmp: &mut [u8]) {
    let n = (2 * r + 1) as u32;
    for row in buf.chunks_exact_mut(w).take(h) {
        let mut sum: u32 = row.iter().take(r).map(|&v| u32::from(v)).sum();
        for x in 0..w {
            if x + r < w {
                sum += u32::from(row[x + r]);
            }
            tmp[x] = ((sum + n / 2) / n) as u8;
            if x >= r {
                sum -= u32::from(row[x - r]);
            }
        }
        row.copy_from_slice(&tmp[..w]);
    }
}

fn transpose(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    const B: usize = 32;
    for by in (0..h).step_by(B) {
        for bx in (0..w).step_by(B) {
            for y in by..(by + B).min(h) {
                for x in bx..(bx + B).min(w) {
                    out[x * h + y] = src[y * w + x];
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_spreads_evenly_inside_the_window() {
        let mut row = vec![0u8; 21];
        row[10] = 210;
        let mut tmp = vec![0u8; 21];
        blur_rows(&mut row, 21, 1, 3, &mut tmp);
        assert_eq!(&row[7..14], &[30; 7]);
        assert_eq!(row[6], 0);
    }

    #[test]
    fn transpose_swaps_axes() {
        assert_eq!(transpose(&[1, 2, 3, 4, 5, 6], 3, 2), [1, 4, 2, 5, 3, 6]);
    }

    #[test]
    fn over_is_premultiplied_source_over() {
        let mut px = [0, 0, 200, 200];
        over(&mut px, [100, 0, 0, 128]);
        assert_eq!(px, [100, 0, 100, 228]);
    }
}
