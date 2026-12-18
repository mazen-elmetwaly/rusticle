//! The Volt widgets. They only draw and report clicks; every decision is
//! made by the page that uses them (and `core`).

pub mod button;
pub mod chip;
pub mod color_row;
pub mod icons;
pub mod side_panel;
pub mod sidebar;
pub mod switch;
pub mod tile;

pub use switch::switch;
