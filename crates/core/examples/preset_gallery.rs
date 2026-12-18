//! Draws every built-in preset with the real renderer, for the README.
//!
//! `cargo run -p rusticle-core --example preset_gallery -- docs/presets`
//! writes one `<category>.png` per category: a grid of dark tiles (the
//! crosshair library's look), each preset at 200 % display scale.

use std::error::Error;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use rusticle_core::presets::{self, Category};
use rusticle_core::render;

const CELL: u32 = 96;
const GAP: u32 = 8;
const COLS: u32 = 6;
const SCALE: f32 = 2.0;
const BG: [u8; 3] = [0x0B, 0x0B, 0x0E];
const TILE: [u8; 3] = [0x17, 0x17, 0x1C];

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "docs/presets".into()),
    );
    std::fs::create_dir_all(&dir)?;
    for category in Category::ALL {
        let list = presets::search("", Some(category));
        let rows = (list.len() as u32).div_ceil(COLS);
        let (w, h) = (GAP + COLS * (CELL + GAP), GAP + rows * (CELL + GAP));
        let mut img: Vec<u8> = BG.repeat((w * h) as usize);
        for (i, preset) in list.iter().enumerate() {
            let (cx, cy) = (
                GAP + (i as u32 % COLS) * (CELL + GAP),
                GAP + (i as u32 / COLS) * (CELL + GAP),
            );
            for y in cy..cy + CELL {
                for x in cx..cx + CELL {
                    let d = ((y * w + x) * 3) as usize;
                    img[d..d + 3].copy_from_slice(&TILE);
                }
            }
            let r = render::render(&preset.profile, SCALE, None)?;
            let (ox, oy) = (
                cx as i64 + i64::from(CELL / 2) - i64::from(r.width / 2),
                cy as i64 + i64::from(CELL / 2) - i64::from(r.height / 2),
            );
            for y in 0..r.height {
                for x in 0..r.width {
                    let (dx, dy) = (ox + i64::from(x), oy + i64::from(y));
                    let inside = |v: i64, lo: u32| v >= i64::from(lo) && v < i64::from(lo + CELL);
                    if !inside(dx, cx) || !inside(dy, cy) {
                        continue;
                    }
                    let s = ((y * r.width + x) * 4) as usize;
                    let d = ((dy as u32 * w + dx as u32) * 3) as usize;
                    let src = &r.bgra[s..s + 4];
                    // Premultiplied: out = src + dst * (1 - src_alpha).
                    let inv = 255 - u32::from(src[3]);
                    for (c, &v) in img[d..d + 3].iter_mut().zip(&[src[2], src[1], src[0]]) {
                        *c = (u32::from(v) + u32::from(*c) * inv / 255).min(255) as u8;
                    }
                }
            }
        }
        let name = category.label().to_lowercase().replace('-', "");
        let path = dir.join(format!("{name}.png"));
        let mut encoder = png::Encoder::new(BufWriter::new(File::create(&path)?), w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(&img)?;
        let names: Vec<_> = list.iter().map(|p| p.name).collect();
        println!("{}  ({}): {}", path.display(), list.len(), names.join(", "));
    }
    Ok(())
}
