//! Tile thumbnails, rendered with the same `core::render` as the overlay at
//! 2× and cached, so scrolling the grid never re-renders.

use std::collections::HashMap;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use rusticle_core::config::Profile;
use rusticle_core::look::{self, Look};
use rusticle_core::render;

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
