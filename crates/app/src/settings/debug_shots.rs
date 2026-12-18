//! Debug builds only: `RUSTICLE_SHOT_DIR=<folder> rusticle --settings` shows
//! each page, saves egui's own rendering of it as `<Page>.bmp`, then closes.
//! Used to check the UI layout without a visible desktop. This reads back
//! the settings window's own frames only; it never captures the screen.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, ColorImage};

use super::Page;

/// Frames to stay on each page before the screenshot (lets layout settle).
const FRAMES_PER_PAGE: usize = 3;

pub struct Shots {
    dir: Option<PathBuf>,
    frame: usize,
    /// `RUSTICLE_SHOT_EDIT=<radius>`: set the selected profile's dot radius once,
    /// to exercise autosave + overlay reload without a mouse.
    edit: Option<u32>,
    /// `RUSTICLE_SHOT_CHECK`: run the Fullscreen Checker (read-only) once.
    check: bool,
    /// `RUSTICLE_SHOT_PICK=<preset id>`: open the picker on it once, to see
    /// the side panel.
    pick: Option<String>,
}

impl Shots {
    pub fn from_env() -> Self {
        Self {
            dir: std::env::var_os("RUSTICLE_SHOT_DIR").map(PathBuf::from),
            frame: 0,
            edit: std::env::var("RUSTICLE_SHOT_EDIT")
                .ok()
                .and_then(|v| v.parse().ok()),
            check: std::env::var_os("RUSTICLE_SHOT_CHECK").is_some(),
            pick: std::env::var("RUSTICLE_SHOT_PICK").ok(),
        }
    }

    /// Whether to run the checker, once.
    pub fn take_check(&mut self) -> bool {
        std::mem::take(&mut self.check)
    }

    /// The scripted pick, once.
    pub fn take_pick(&mut self) -> Option<String> {
        self.pick.take()
    }

    /// The scripted dot radius, once.
    pub fn take_edit(&mut self) -> Option<u32> {
        self.edit.take()
    }

    /// Returns the page to show this frame, if a shot run is active.
    pub fn step(&mut self, ctx: &egui::Context) -> Option<Page> {
        let dir = self.dir.as_ref()?;
        let frame = self.frame;
        self.frame += 1;
        ctx.request_repaint();
        let index = frame / FRAMES_PER_PAGE;
        let Some(&page) = Page::ALL.get(index) else {
            if frame > Page::ALL.len() * FRAMES_PER_PAGE + 10 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return None;
        };
        // The image arrives from the *next* frame, so ask one frame early.
        if frame % FRAMES_PER_PAGE == FRAMES_PER_PAGE - 2 {
            let path = dir.join(format!("{}.bmp", page.file_stem()));
            ctx.request_screenshot(move |image| {
                if let Err(e) = write_bmp(&path, &image) {
                    log::warn!("screenshot {} failed: {e}", path.display());
                }
            });
        }
        Some(page)
    }
}

/// Writes a 32-bit top-down BMP.
fn write_bmp(path: &Path, image: &Arc<ColorImage>) -> std::io::Result<()> {
    let [w, h] = image.resolution();
    let to_i32 = |v: usize| i32::try_from(v).unwrap_or(i32::MAX);
    let to_u32 = |v: usize| u32::try_from(v).unwrap_or(u32::MAX);
    let data_len = w * h * 4;
    let mut out = Vec::with_capacity(54 + data_len);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&to_u32(54 + data_len).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&to_i32(w).to_le_bytes());
    out.extend_from_slice(&(-to_i32(h)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    for px in image.pixels() {
        out.extend_from_slice(&[px.b(), px.g(), px.r(), 255]);
    }
    std::fs::write(path, out)
}
