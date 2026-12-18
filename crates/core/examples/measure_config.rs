//! Prints a config for resource measurements (`cargo run -p rusticle-core
//! --example measure_config > config.toml`): the main crosshair is a glowing
//! preset, plus 30 Saved crosshairs so the overlay caches many bitmaps.

use rusticle_core::look::Look;
use rusticle_core::presets;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut c = presets::default_config();
    let main = presets::by_id("neon_cross_lime").ok_or("neon_cross_lime preset missing")?;
    let mut p = main.profile.clone();
    p.name = c.default_profile.clone();
    if let Some(m) = c.profiles.iter_mut().find(|x| x.name == p.name) {
        *m = p;
    }
    c.show_crosshair = true;
    for preset in presets::all().iter().rev().take(30) {
        c.save_look(&Look::of(preset.id));
    }
    c.validate()?;
    print!("{}", c.to_toml()?);
    Ok(())
}
