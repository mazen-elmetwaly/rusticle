//! Crosshair pictures for the settings window, drawn with the same
//! `core::render` as the overlay so what you see is what appears on screen:
//! tile thumbnails (2×, cached, so scrolling never re-renders) and the big
//! live preview.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use rusticle_core::config::Profile;
use rusticle_core::look::{self, Look};
use rusticle_core::render::{self, Rendered, RgbaImage};

use crate::config_file;

/// How many profile thumbnails (Saved crosshairs, weapon slots) to keep
/// before starting over; presets are keyed by look and stay.
const MAX_PROFILES: usize = 64;

#[derive(Default)]
pub struct Thumbs {
    looks: HashMap<Look, Option<TextureHandle>>,
    profiles: Vec<(Profile, Option<TextureHandle>)>,
}

impl Thumbs {
    /// The thumbnail of a preset in a look (colour, size, glow, outline).
    pub fn look(&mut self, ctx: &egui::Context, look: &Look) -> Option<TextureHandle> {
        self.looks
            .entry(*look)
            .or_insert_with(|| {
                let profile = look::build(look)?;
                upload(ctx, &format!("thumb-{look:?}"), &profile)
            })
            .clone()
    }

    /// The thumbnail of any profile. Image layers are left out (thumbnails
    /// never read files).
    pub fn profile(&mut self, ctx: &egui::Context, profile: &Profile) -> Option<TextureHandle> {
        if let Some((_, tex)) = self.profiles.iter().find(|(p, _)| p == profile) {
            return tex.clone();
        }
        if self.profiles.len() >= MAX_PROFILES {
            self.profiles.clear();
        }
        let tex = upload(ctx, &format!("thumb-profile-{}", profile.name), profile);
        self.profiles.push((profile.clone(), tex.clone()));
        tex
    }

    /// Drops the profile thumbnails (after the config changed on disk).
    pub fn evict_profiles(&mut self) {
        self.profiles.clear();
    }
}

fn upload(ctx: &egui::Context, name: &str, profile: &Profile) -> Option<TextureHandle> {
    let r = render::render(profile, 2.0, None)
        .map_err(|e| log::debug!("thumbnail {name} not rendered: {e}"))
        .ok()?;
    let size = [r.width as usize, r.height as usize];
    let image = ColorImage::from_rgba_premultiplied(size, &r.to_premultiplied_rgba());
    Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
}

/// Uploads a rendered crosshair as a pixel-exact (nearest-filtered) texture.
pub fn texture(ctx: &egui::Context, name: &str, r: &Rendered) -> TextureHandle {
    let size = [r.width as usize, r.height as usize];
    let image = ColorImage::from_rgba_premultiplied(size, &r.to_premultiplied_rgba());
    ctx.load_texture(name, image, TextureOptions::NEAREST)
}

/// Backgrounds to judge contrast against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    Dark,
    Light,
    Grass,
    Sky,
}

impl Backdrop {
    pub const ALL: [Self; 4] = [Self::Dark, Self::Light, Self::Grass, Self::Sky];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Grass => "Grass",
            Self::Sky => "Sky",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::Dark => Color32::from_rgb(0x20, 0x22, 0x26),
            Self::Light => Color32::from_rgb(0xE8, 0xE8, 0xE8),
            Self::Grass => Color32::from_rgb(0x4F, 0x8A, 0x3C),
            Self::Sky => Color32::from_rgb(0x8C, 0xC8, 0xF0),
        }
    }
}

/// Caches the big preview (Designer, side panel) and decoded PNGs.
pub struct Previews {
    data_dir: PathBuf,
    designer: Option<(Profile, Result<TextureHandle, String>)>,
    images: HashMap<PathBuf, Result<RgbaImage, String>>,
}

impl Previews {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            designer: None,
            images: HashMap::new(),
        }
    }

    /// The live preview of `profile` at 100 % scale. Re-rendered only when
    /// the profile changed.
    pub fn designer(
        &mut self,
        ctx: &egui::Context,
        profile: &Profile,
    ) -> Result<&TextureHandle, &str> {
        let stale = self.designer.as_ref().is_none_or(|(p, _)| p != profile);
        if stale {
            let image = self.image_for(profile);
            let result = match image {
                Some(Err(e)) => Err(e),
                image => {
                    let img = image.and_then(Result::ok);
                    render::render(profile, 1.0, img.as_ref())
                        .map(|r| texture(ctx, "designer", &r))
                        .map_err(|e| e.to_string())
                }
            };
            self.designer = Some((profile.clone(), result));
        }
        match &self.designer {
            Some((_, Ok(tex))) => Ok(tex),
            Some((_, Err(e))) => Err(e),
            None => Err(""),
        }
    }

    /// Forgets a decoded PNG so a re-imported file is read again.
    pub fn forget_image(&mut self, name: &str) {
        self.images
            .remove(&config_file::image_path(&self.data_dir, name));
        self.designer = None;
    }

    fn image_for(&mut self, profile: &Profile) -> Option<Result<RgbaImage, String>> {
        let (name, _) = profile.image_layer()?;
        let path = config_file::image_path(&self.data_dir, name);
        Some(
            self.images
                .entry(path)
                .or_insert_with_key(|path| load_png(path))
                .clone(),
        )
    }
}

fn load_png(path: &Path) -> Result<RgbaImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    render::decode_png(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Draws `tex` centred in `rect`, each crosshair pixel as `zoom` x `zoom`
/// physical pixels.
pub fn paint_centered(ui: &egui::Ui, rect: egui::Rect, tex: &TextureHandle, zoom: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let size = tex.resolution_vec2() * zoom / ppp;
    let target = egui::Rect::from_center_size(rect.center(), size);
    // Snap to physical pixels so 1x stays pixel-exact.
    let min = (target.min.to_vec2() * ppp).round() / ppp;
    let target = egui::Rect::from_min_size(min.to_pos2(), size);
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(tex.id(), target, uv, Color32::WHITE);
}
