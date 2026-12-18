//! Platform-independent core of Rusticle.
//!
//! No Win32 here: everything in this crate is pure logic that can be unit
//! tested on any OS.

#![forbid(unsafe_code)]

pub mod config;
pub mod display;
pub mod edit;
pub mod fullscreen;
pub mod hotkeys;
pub mod keys;
pub mod layers;
pub mod legacy;
pub mod look;
pub mod picker;
pub mod presets;
pub mod render;
pub mod sharecode;
pub mod slots;
pub mod switcher;
