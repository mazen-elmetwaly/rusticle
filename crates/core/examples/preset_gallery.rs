//! Draws every built-in preset with the real renderer, for the README.
//!
//! `cargo run -p rusticle-core --example preset_gallery -- docs/presets`
//! writes `<id>.png` per preset: the crosshair at 300 % display scale over a
//! small sky-and-grass scene, like the settings preview.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use rusticle_core::{presets, render};

const SIDE: u32 = 120;
const SCALE: f32 = 3.0;

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "docs/presets".into()),
    );
    std::fs::create_dir_all(&dir)?;
    for preset in presets::all() {
        let r = render::render(&preset.profile, SCALE, None)?;
        let mut img = scene();
        // `r.bgra` is premultiplied: out = src + dst * (1 - src_alpha).
        let ox = (SIDE.saturating_sub(r.width)) / 2;
        let oy = (SIDE.saturating_sub(r.height)) / 2;
        for y in 0..r.height.min(SIDE) {
            for x in 0..r.width.min(SIDE) {
                let s = ((y * r.width + x) * 4) as usize;
                let d = (((oy + y) * SIDE + ox + x) * 3) as usize;
                let (Some(src), Some(dst)) = (r.bgra.get(s..s + 4), img.get_mut(d..d + 3)) else {
                    continue;
                };
                let inv = 255 - u32::from(src[3]);
                for (c, &v) in dst.iter_mut().zip([src[2], src[1], src[0]].iter()) {
                    *c = (u32::from(v) + u32::from(*c) * inv / 255).min(255) as u8;
                }
            }
        }
        let path = dir.join(format!("{}.png", preset.id));
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(&path)?), SIDE, SIDE);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&img)?;
        println!("{}  {}", path.display(), preset.profile.name);
    }
    Ok(())
}

/// Sky gradient over grass, as RGB.
fn scene() -> Vec<u8> {
    let horizon = SIDE * 58 / 100;
    let lerp = |a: u8, b: u8, t: f32| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
    let mut img = Vec::with_capacity((SIDE * SIDE * 3) as usize);
    for y in 0..SIDE {
        let (top, bottom, t) = if y < horizon {
            (
                [0x5E, 0xB4, 0xF2],
                [0xC9, 0xEA, 0xFF],
                y as f32 / horizon as f32,
            )
        } else {
            (
                [0x5C, 0xA6, 0x4A],
                [0x34, 0x6E, 0x2E],
                (y - horizon) as f32 / (SIDE - horizon) as f32,
            )
        };
        let px = [
            lerp(top[0], bottom[0], t),
            lerp(top[1], bottom[1], t),
            lerp(top[2], bottom[2], t),
        ];
        for _ in 0..SIDE {
            img.extend_from_slice(&px);
        }
    }
    img
}
