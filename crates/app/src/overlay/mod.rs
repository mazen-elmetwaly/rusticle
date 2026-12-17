//! Overlay mode: a tiny layered window that shows the crosshair.
//!
//! All `unsafe` Win32 code of the app lives under this module (CLAUDE.md).
//! There is no render loop: the crosshair is drawn once, then the thread
//! sleeps in `GetMessageW`.

mod monitor;
mod window;

use anyhow::Context as _;

/// A premultiplied BGRA image, top-down rows, 4 bytes per pixel.
pub struct Pixmap {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Runs overlay mode until the window is closed.
pub fn run() -> anyhow::Result<()> {
    window::enable_per_monitor_dpi();

    let pixmap = hardcoded_cross();
    let screen = monitor::primary_monitor_rect().context("find primary monitor")?;
    let (x, y) = monitor::centered_origin(&screen, pixmap.width, pixmap.height);

    let overlay = window::OverlayWindow::create().context("create overlay window")?;
    overlay
        .show_pixmap(&pixmap, x, y)
        .context("draw crosshair")?;

    window::run_message_loop().context("message loop")?;
    drop(overlay);
    Ok(())
}

pub use window::show_error;

/// Phase 1 placeholder: a green cross with a 1 px black outline.
/// Replaced by `rusticle_core::render` in Phase 2.
fn hardcoded_cross() -> Pixmap {
    const SIZE: u32 = 24;
    const GAP: u32 = 3;
    const LEN: u32 = 6;
    const GREEN: [u8; 4] = [0x00, 0xFF, 0x00, 0xFF]; // B, G, R, A
    const BLACK: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];

    // Distance from the 2 px wide centre band (columns/rows 11 and 12).
    let dist = |v: u32| {
        if v >= SIZE / 2 {
            v - SIZE / 2
        } else {
            SIZE / 2 - 1 - v
        }
    };
    let in_band = |v: u32| dist(v) == 0;
    let in_arm = |v: u32| (GAP..GAP + LEN).contains(&dist(v));
    let fill = |x: i64, y: i64| -> bool {
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            return false;
        };
        x < SIZE && y < SIZE && ((in_band(y) && in_arm(x)) || (in_band(x) && in_arm(y)))
    };

    let mut bgra = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..i64::from(SIZE) {
        for x in 0..i64::from(SIZE) {
            let color = if fill(x, y) {
                GREEN
            } else if (-1..=1).any(|dy| (-1..=1).any(|dx| fill(x + dx, y + dy))) {
                BLACK
            } else {
                continue;
            };
            let i = ((y * i64::from(SIZE) + x) * 4) as usize;
            bgra[i..i + 4].copy_from_slice(&color);
        }
    }
    Pixmap {
        width: SIZE,
        height: SIZE,
        bgra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(p: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * p.width + x) * 4) as usize;
        [p.bgra[i], p.bgra[i + 1], p.bgra[i + 2], p.bgra[i + 3]]
    }

    #[test]
    fn cross_has_expected_size() {
        let p = hardcoded_cross();
        assert_eq!((p.width, p.height), (24, 24));
        assert_eq!(p.bgra.len(), 24 * 24 * 4);
    }

    #[test]
    fn centre_is_transparent_gap() {
        let p = hardcoded_cross();
        assert_eq!(px(&p, 11, 11), [0, 0, 0, 0]);
        assert_eq!(px(&p, 12, 12), [0, 0, 0, 0]);
    }

    #[test]
    fn arms_are_green_with_black_outline() {
        let p = hardcoded_cross();
        // Right arm starts at gap 3 from the centre band.
        assert_eq!(px(&p, 15, 11), [0, 255, 0, 255]);
        // Pixel just above the right arm is outline.
        assert_eq!(px(&p, 15, 10), [0, 0, 0, 255]);
        // Corner stays transparent.
        assert_eq!(px(&p, 0, 0), [0, 0, 0, 0]);
    }

    #[test]
    fn cross_is_symmetric() {
        let p = hardcoded_cross();
        for y in 0..p.height {
            for x in 0..p.width {
                assert_eq!(
                    px(&p, x, y),
                    px(&p, p.width - 1 - x, y),
                    "mirror x at {x},{y}"
                );
                assert_eq!(px(&p, x, y), px(&p, y, x), "transpose at {x},{y}");
            }
        }
    }
}
