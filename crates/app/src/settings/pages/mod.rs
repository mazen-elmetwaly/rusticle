//! The six pages. Each one draws with the Volt widgets and changes
//! `app.config` through `core`; saving happens in `settings/mod.rs`.

pub mod crosshairs;
pub mod designer;
pub mod keybinds;
pub mod position;
pub mod settings;
pub mod weapon_slots;

use eframe::egui::{self, RichText, Ui};

use super::theme::{self, color};

/// The page title, with an optional muted note after it.
pub fn title(ui: &mut Ui, text: &str, note: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(text)
                .font(theme::heading(30.0))
                .color(color::TEXT),
        );
        if let Some(note) = note {
            ui.add_space(6.0);
            ui.label(RichText::new(note).color(color::MUTED));
        }
    });
    ui.add_space(10.0);
}

/// A section card: a heading and its controls on a tile-coloured panel.
pub fn card<R>(ui: &mut Ui, heading: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let inner = egui::Frame::NONE
        .fill(color::PANEL)
        .stroke(egui::Stroke::new(1.0, color::LINE))
        .corner_radius(14.0)
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(heading)
                    .font(theme::heading(19.0))
                    .color(color::TEXT),
            );
            ui.add_space(6.0);
            add(ui)
        })
        .inner;
    ui.add_space(12.0);
    inner
}

/// Muted help text.
pub fn hint(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::body(13.0))
            .color(color::MUTED),
    );
}

/// A label + description on the left and a switch on the right. Returns
/// whether it was flipped.
pub fn switch_row(
    ui: &mut Ui,
    motion: super::motion::Motion,
    on: &mut bool,
    label: &str,
    description: &str,
) -> bool {
    let mut flipped = false;
    ui.horizontal(|ui| {
        flipped = super::widgets::switch(ui, motion, on, egui::Id::unique(("switch_row", label)))
            .clicked();
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(label)
                    .font(theme::body(15.0))
                    .strong()
                    .color(color::TEXT),
            );
            hint(ui, description);
        });
    });
    flipped
}
