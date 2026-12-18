//! The Volt widgets. They only draw and report clicks; every decision is
//! made by the page that uses them (and `core`).

#[expect(dead_code, reason = "the Volt pages use it in Task 9")]
pub mod button;
#[expect(dead_code, reason = "the Volt pages use it in Task 9")]
pub mod chip;
#[expect(dead_code, reason = "the Volt pages use it in Task 9")]
pub mod color_row;
pub mod icons;
#[expect(dead_code, reason = "the Volt pages use it in Task 9")]
pub mod side_panel;
pub mod sidebar;
pub mod switch;
#[expect(dead_code, reason = "the Volt pages use it in Task 9")]
pub mod tile;

pub use switch::switch;
