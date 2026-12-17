//! Crosshair previews drawn with the same `core::render` as the overlay, so
//! what you see in settings is what appears on screen.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use rusticle_core::config::Profile;
use rusticle_core::presets::{self, Preset};
use rusticle_core::render::{self, Rendered, RgbaImage};
use rusticle_core::simple::{self, Look};

use crate::config_file;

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

/// Caches the designer preview, preset thumbnails and decoded PNGs.
pub struct Previews {
    data_dir: PathBuf,
    designer: Option<(Profile, Result<TextureHandle, String>)>,
    thumbnails: Option<Vec<(Preset, TextureHandle)>>,
    /// Simple-page tiles, one per look shown so far (at most 12 x 8 x 3).
    looks: HashMap<Look, TextureHandle>,
    images: HashMap<PathBuf, Result<RgbaImage, String>>,
}

impl Previews {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            designer: None,
            thumbnails: None,
            looks: HashMap::new(),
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
        let profile = Profile {
            image: rusticle_core::config::Image {
                path: name.to_owned(),
                ..Default::default()
            },
            ..Profile::default()
        };
        self.images
            .remove(&config_file::image_path(&self.data_dir, &profile));
        self.designer = None;
    }

    /// Thumbnails of every built-in preset, rendered at 200 % on first use.
    pub fn thumbnails(&mut self, ctx: &egui::Context) -> &[(Preset, TextureHandle)] {
        self.thumbnails.get_or_insert_with(|| {
            presets::all()
                .into_iter()
                .filter_map(|p| {
                    let r = render::render(&p.profile, 2.0, None).ok()?;
                    let tex = texture(ctx, p.id, &r);
                    Some((p, tex))
                })
                .collect()
        })
    }

    /// A simple-page tile for `look`, rendered at 300 % on first use so
    /// the small dots are easy to see (big looks are shrunk to fit).
    pub fn look_thumbnail(&mut self, ctx: &egui::Context, look: &Look) -> Option<TextureHandle> {
        if let Some(tex) = self.looks.get(look) {
            return Some(tex.clone());
        }
        let profile = simple::build(look)?;
        let r = render::render(&profile, 3.0, None).ok()?;
        let name = format!("look-{}-{}-{:?}", look.preset, look.color, look.size);
        let tex = texture(ctx, &name, &r);
        self.looks.insert(*look, tex.clone());
        Some(tex)
    }

    fn image_for(&mut self, profile: &Profile) -> Option<Result<RgbaImage, String>> {
        if !profile.image.enabled {
            return None;
        }
        let path = config_file::image_path(&self.data_dir, profile);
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
